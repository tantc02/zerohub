use std::ffi::{OsString, c_void};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use windows_service::service::{
    ServiceAccess, ServiceAction, ServiceActionType, ServiceControl, ServiceControlAccept, ServiceErrorControl,
    ServiceExitCode, ServiceFailureActions, ServiceFailureResetPeriod, ServiceInfo, ServiceStartType, ServiceState,
    ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;
use zerohub_core::ipc::validate_sid;
use zerohub_core::model::Choice;
use zerohub_core::provider::Paths;

const SERVICE: &str = "ZeroHubHelper";

pub fn paths() -> Paths {
    let data = std::env::var_os("ProgramData").map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from);
    let state = data.join("ZeroHub");
    Paths { run: state.join("run"), state }
}

/// Restricts the state directory and ties the daemons' lifetime to ours.
pub fn prepare() -> Result<()> {
    let state = paths().state;
    std::fs::create_dir_all(&state)?;
    // ProgramData lets every user read and create files. The directory holds private keys.
    let icacls = |args: &[&str]| -> Result<()> {
        let out = Command::new(r"C:\Windows\System32\icacls.exe").arg(&state).args(args).output()?;
        ensure!(out.status.success(), "restrict {}: {}", state.display(), String::from_utf8_lossy(&out.stdout).trim());
        Ok(())
    };
    // SYSTEM and Administrators, by SID because the names are translated.
    icacls(&["/setowner", "*S-1-5-32-544", "/T", "/C", "/Q"])?;
    icacls(&["/reset", "/T", "/C", "/Q"])?;
    icacls(&["/inheritance:r", "/grant:r", "*S-1-5-18:(OI)(CI)F", "*S-1-5-32-544:(OI)(CI)F", "/Q"])?;

    // SAFETY: plain calls with valid arguments. The handle is leaked on purpose: Windows closes
    // it when this process ends in any way, which ends the daemons too.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        ensure!(!job.is_null(), "create job object: {}", std::io::Error::last_os_error());
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let set = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast::<c_void>(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        ensure!(set != 0, "configure job object: {}", std::io::Error::last_os_error());
        ensure!(
            AssignProcessToJobObject(job, GetCurrentProcess()) != 0,
            "join job object: {}",
            std::io::Error::last_os_error()
        );
    }
    Ok(())
}

/// Our patched build, installed next to the helper with `wintun.dll`.
pub fn managed_client() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().context("the helper has no directory")?;
    for file in ["netbird.exe", "wintun.dll"] {
        ensure!(dir.join(file).is_file(), "{} is missing", dir.join(file).display());
    }
    Ok(dir.join("netbird.exe"))
}

pub fn client_file(choice: Choice) -> Option<PathBuf> {
    if choice == Choice::Managed { managed_client().ok() } else { None }
}

pub fn ready_client(choice: Choice) -> Option<PathBuf> {
    client_file(choice)
}

/// See `capacity` in the core: it could not run next to the user's own.
pub fn installed_client() -> Result<PathBuf> {
    bail!("On Windows, ZeroHub runs its own copy of NetBird only")
}

/// The files belong to the installer, which removes them together with the app.
pub fn remove_client(_: Choice) -> Result<()> {
    Ok(())
}

pub fn hostname() -> String {
    std::env::var("COMPUTERNAME").map(|n| n.to_lowercase()).unwrap_or_else(|_| "windows".into())
}

pub async fn stop_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

pub fn dev_addr(_: &Path) -> String {
    r"\\.\pipe\zerohub-helper-dev".into()
}

/// Dev mode needs no rights, but administrators are not kept from it: many Windows accounts are.
pub fn refuse_admin() -> Result<()> {
    Ok(())
}

/// Access rules of the helper's pipe: SYSTEM, Administrators and one user.
pub struct PipeSecurity {
    descriptor: PSECURITY_DESCRIPTOR,
    attributes: SECURITY_ATTRIBUTES,
}

// SAFETY: the descriptor is never changed after creation.
unsafe impl Send for PipeSecurity {}
unsafe impl Sync for PipeSecurity {}

impl PipeSecurity {
    pub fn for_owner(sid: &str) -> Result<Self> {
        validate_sid(sid)?;
        // The user may read and write but not create instances of the pipe (0x12019b).
        let sddl = format!("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x12019b;;;{sid})");
        let wide: Vec<u16> = sddl.encode_utf16().chain([0]).collect();
        let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        // SAFETY: `wide` is null-terminated and `descriptor` receives the allocation.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                wide.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                std::ptr::null_mut(),
            )
        };
        ensure!(ok != 0, "pipe access rules: {}", std::io::Error::last_os_error());
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        Ok(Self { descriptor, attributes })
    }

    pub fn attributes(&self) -> *mut c_void {
        (&raw const self.attributes).cast_mut().cast()
    }
}

impl Drop for PipeSecurity {
    fn drop(&mut self) {
        // SAFETY: allocated by the conversion above and freed once.
        unsafe { LocalFree(self.descriptor) };
    }
}

/// Registers this executable, so it must already be where only administrators can write.
pub fn install(owner: &str, _: Option<Choice>) -> Result<()> {
    validate_sid(owner)?;
    managed_client()?;
    let exe = std::env::current_exe()?;
    let programs = std::env::var_os("ProgramFiles").map_or_else(|| PathBuf::from(r"C:\Program Files"), PathBuf::from);
    ensure!(exe.starts_with(&programs), "the helper must be installed under {}", programs.display());
    let _ = uninstall();
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE)
        .context("this needs administrator rights")?;
    let service = manager.create_service(
        &ServiceInfo {
            name: SERVICE.into(),
            display_name: "ZeroHub Helper".into(),
            service_type: ServiceType::OWN_PROCESS,
            start_type: ServiceStartType::AutoStart,
            error_control: ServiceErrorControl::Normal,
            executable_path: exe,
            launch_arguments: vec!["service".into(), "--owner".into(), owner.into()],
            dependencies: vec![],
            account_name: None,
            account_password: None,
        },
        ServiceAccess::START | ServiceAccess::CHANGE_CONFIG,
    )?;
    let restart = ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(5) };
    service.update_failure_actions(ServiceFailureActions {
        reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(3600)),
        reboot_msg: None,
        command: None,
        actions: Some(vec![restart.clone(), restart.clone(), restart]),
    })?;
    service.start::<&str>(&[])?;
    println!("ZeroHub helper is running");
    Ok(())
}

/// The installer puts the client next to the helper, there is no other source for it.
pub fn install_client(_: Option<Choice>) -> Result<()> {
    managed_client().map(drop)
}

pub fn restart() -> Result<()> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
        .context("this needs administrator rights")?;
    let service = manager.open_service(SERVICE, ServiceAccess::START | ServiceAccess::STOP | ServiceAccess::QUERY_STATUS)?;
    stop(&service)?;
    service.start::<&str>(&[])?;
    Ok(())
}

fn stop(service: &windows_service::service::Service) -> Result<()> {
    if service.query_status()?.current_state == ServiceState::Stopped {
        return Ok(());
    }
    service.stop()?;
    for _ in 0..60 {
        if service.query_status()?.current_state == ServiceState::Stopped {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(())
}

pub fn uninstall() -> Result<()> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
        .context("this needs administrator rights")?;
    let service = manager.open_service(SERVICE, ServiceAccess::STOP | ServiceAccess::QUERY_STATUS | ServiceAccess::DELETE)?;
    stop(&service)?;
    service.delete()?;
    println!("removed; networks are kept in {}", paths().state.display());
    Ok(())
}

windows_service::define_windows_service!(ffi_service_main, service_main);

pub fn run_service() -> Result<()> {
    windows_service::service_dispatcher::start(SERVICE, ffi_service_main)?;
    Ok(())
}

fn service_main(_: Vec<OsString>) {
    if let Err(e) = service_body() {
        // A service has no console.
        let _ = std::fs::write(paths().state.join("helper-error.log"), format!("{e:#}\n"));
    }
}

fn service_body() -> Result<()> {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let handle = service_control_handler::register(SERVICE, move |control| match control {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = tx.send(());
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    })?;
    let report = |state, accepted, code, wait| {
        handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: state,
            controls_accepted: accepted,
            exit_code: ServiceExitCode::Win32(code),
            checkpoint: 0,
            wait_hint: wait,
            process_id: None,
        })
    };
    let accepted = ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN;
    report(ServiceState::Running, accepted, 0, Duration::ZERO)?;
    // The arguments of service_main are those given to StartService; ours are on the command line.
    let args: Vec<String> = std::env::args().collect();
    let result = crate::flag(&args, "--owner").and_then(|owner| {
        crate::run_privileged(&owner, async {
            rx.recv().await;
            let _ = report(ServiceState::StopPending, ServiceControlAccept::empty(), 0, Duration::from_secs(30));
        })
    });
    report(ServiceState::Stopped, ServiceControlAccept::empty(), result.is_err().into(), Duration::ZERO)?;
    result
}
