//! One task per network. It owns the client process and everything the network holds on the host.

use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, sleep, timeout};
use zerohub_core::arbiter::{Offer, Refusal};
use zerohub_core::dns::{DnsPlan, resolver_address};
use zerohub_core::model::{DnsRule, Fault, Network, NetworkView, Peer, Problem, State};
use zerohub_core::provider::{Binary, Endpoint, Engine, LaunchSpec, LoginOutcome, Mode, Session, Snapshot, engine};

use crate::hostdns;
use crate::manager::{SHOWN, Shared};

const TICK: Duration = Duration::from_secs(2);
/// While connecting, so that routes and DNS follow quickly.
const FAST_TICK: Duration = Duration::from_millis(400);
const START_TIMEOUT: Duration = Duration::from_secs(20);
/// Between attempts to reach a server that does not answer. The interface names this number.
const RETRY: Duration = Duration::from_secs(30);
/// The client looks for the server on its own; after this long the user should know.
const PATIENCE: Duration = Duration::from_secs(15);
/// A client that ends twice within this time is not started again without the user.
const CRASH_WINDOW: Duration = Duration::from_secs(60);

pub enum Order {
    Connect { setup_key: Option<String>, reply: oneshot::Sender<Result<()>> },
    /// Connect without anyone waiting.
    Start,
    Disconnect { reply: oneshot::Sender<Result<()>> },
    /// `forget` also takes this device out of the network.
    Stop { forget: bool, reply: oneshot::Sender<()> },
    /// The settings of the network changed.
    Update(Box<Network>),
    /// The choice between networks changed. `losing`: only give up routes.
    Routes { losing: bool, reply: oneshot::Sender<()> },
    LoginDone { attempt: u64, result: Result<()> },
}

/// A login that gave way to a newer order, which decides how things go on.
#[derive(Debug)]
struct Interrupted;

impl std::fmt::Display for Interrupted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("canceled")
    }
}

impl std::error::Error for Interrupted {}

type SharedSession = Arc<dyn Session>;

struct Task {
    shared: Arc<Shared>,
    engine: &'static dyn Engine,
    net: Network,
    spec: LaunchSpec,
    tx: mpsc::Sender<Order>,
    rx: mpsc::Receiver<Order>,
    /// Orders that came during a login.
    waiting: VecDeque<Order>,
    child: Option<Child>,
    session: Option<SharedSession>,
    /// The user wants this network connected.
    wanted: bool,
    /// Counts logins, so that the end of an abandoned one is ignored.
    attempt: u64,
    login: Option<tokio::task::JoinHandle<()>>,
    dns: Option<DnsPlan>,
    retry_at: Instant,
    /// When the client process last ended on its own.
    crashed: Option<Instant>,
    connecting_since: Instant,
    traffic: Option<(Instant, u64, u64)>,
    view: NetworkView,
}

pub fn spawn(shared: Arc<Shared>, net: Network, wanted: bool) -> mpsc::Sender<Order> {
    let (tx, rx) = mpsc::channel(16);
    let engine = engine(net.provider);
    let mut task = Task {
        spec: engine.launch_spec(&net, &Binary::default(), &shared.cfg.paths, shared.cfg.mode),
        engine,
        shared,
        net,
        tx: tx.clone(),
        rx,
        waiting: VecDeque::new(),
        child: None,
        session: None,
        wanted,
        attempt: 0,
        login: None,
        dns: None,
        retry_at: Instant::now(),
        crashed: None,
        connecting_since: Instant::now(),
        traffic: None,
        view: NetworkView::default(),
    };
    task.view = task.blank();
    task.publish();
    tokio::spawn(task.run());
    tx
}

impl Task {
    async fn run(mut self) {
        // A deadline instead of a pause per turn: frequent orders must not hold back the updates.
        let mut next = Instant::now();
        loop {
            tokio::select! {
                order = next_order(&mut self.waiting, &mut self.rx) => match order {
                    None => return,
                    Some(Order::Stop { forget, reply }) => {
                        self.stop(forget).await;
                        let _ = reply.send(());
                        return;
                    }
                    Some(order) => self.obey(order).await,
                },
                () = tokio::time::sleep_until(next) => {
                    self.tick().await;
                    next = Instant::now() + if self.view.state == State::Connecting { FAST_TICK } else { TICK };
                }
            }
            self.publish();
        }
    }

    async fn obey(&mut self, order: Order) {
        match order {
            Order::Connect { setup_key, reply } => {
                self.wanted = true;
                let result = self.connect(setup_key.as_deref(), false).await;
                if setup_key.is_some() && result.is_err() {
                    // The key is not kept, so trying again without it makes no sense.
                    self.wanted = false;
                }
                self.note(&result);
                self.publish();
                // Turning a network off while it connects is not an error.
                let _ = reply.send(result.or_else(|e| if e.is::<Interrupted>() { Ok(()) } else { Err(e) }));
            }
            Order::Start => {
                self.wanted = true;
                self.retry_at = Instant::now();
                self.begin();
                self.tick().await;
            }
            Order::Disconnect { reply } => {
                self.stop(false).await;
                self.publish();
                let _ = reply.send(Ok(()));
            }
            Order::Update(net) => self.update(*net).await,
            Order::Routes { losing, reply } => {
                if let Err(e) = self.apply_routes(losing).await {
                    eprintln!("{}: {e:#}", self.net.id);
                }
                let _ = reply.send(());
            }
            Order::LoginDone { attempt, result } if attempt == self.attempt => self.login_done(result).await,
            Order::LoginDone { .. } => {}
            Order::Stop { .. } => unreachable!("handled by run"),
        }
    }

    async fn update(&mut self, net: Network) {
        let reconnect = self.net.options.needs_reconnect(&net.options);
        self.net = net;
        self.view.options = self.net.options;
        self.view.name.clone_from(&self.net.name);
        if !self.wanted || self.login.is_some() {
            return;
        }
        if reconnect && self.running() {
            let result = self.connect(None, false).await;
            self.note(&result);
        } else if self.view.state == State::Connected {
            self.tick().await;
        }
    }

    async fn login_done(&mut self, result: Result<()>) {
        self.login = None;
        self.view.login_url = None;
        match (result, self.session.clone()) {
            (Ok(()), Some(session)) => {
                let result = self.up(&session).await;
                self.begin();
                self.note(&result);
            }
            (Ok(()), None) => self.note(&Err(anyhow!("the client stopped during the login"))),
            (Err(e), _) => {
                // Asks again only when the user does.
                self.wanted = false;
                self.view.state = State::NeedsLogin;
                self.view.error = Some(format!("{e:#}"));
            }
        }
    }

    fn note(&mut self, result: &Result<()>) {
        if let Err(e) = result
            && !e.is::<Interrupted>()
        {
            self.fail(Fault::problem_of(e), format!("{e:#}"));
            self.retry_at = Instant::now() + RETRY;
        }
    }

    fn fail(&mut self, problem: Problem, error: String) {
        self.view.state = State::Error;
        self.view.problem = Some(problem);
        self.view.error = Some(error);
    }

    /// Shows a new attempt to connect.
    fn begin(&mut self) {
        self.view.state = State::Connecting;
        self.view.problem = None;
        self.view.error = None;
        self.connecting_since = Instant::now();
    }

    fn publish(&self) {
        let mut board = self.shared.board();
        if !self.wanted || self.view.state == State::NeedsLogin {
            // Its addresses are free for others.
            board.arbiter.leave(&self.net.id);
        }
        board.publish(NetworkView { wanted: self.wanted, ..self.view.clone() });
    }

    /// The view of this network without anything that comes from a connection.
    fn blank(&self) -> NetworkView {
        NetworkView {
            id: self.net.id.clone(),
            provider: self.net.provider,
            name: self.net.name.clone(),
            management_url: self.net.management_url.clone(),
            hue: self.net.hue,
            managed: true,
            options: self.net.options,
            interface: Some(self.engine.interface_name(self.net.slot)),
            wg_port: Some(self.net.wg_port),
            ..Default::default()
        }
    }

    fn running(&mut self) -> bool {
        self.child.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)))
    }

    /// Starts the client unless it runs, and attaches to it.
    async fn ensure_client(&mut self) -> Result<SharedSession> {
        if self.running()
            && let Some(session) = &self.session
        {
            return Ok(session.clone());
        }
        self.kill().await;
        // Looked up for every start: the user may have updated their copy.
        let shared = self.shared.clone();
        let provider = self.net.provider;
        let binary = tokio::task::spawn_blocking(move || shared.binary(provider)).await??;
        self.spec = self.engine.launch_spec(&self.net, &binary, &self.shared.cfg.paths, self.shared.cfg.mode);
        self.engine.prepare(&self.net, &self.spec.state_dir)?;
        if let Endpoint::Socket(path) = &self.spec.endpoint {
            std::fs::create_dir_all(path.parent().expect("a socket has a directory"))?;
            match std::fs::remove_file(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
        let output = std::fs::File::create(self.spec.state_dir.join("daemon.out"))?;
        let program = &binary.path;
        let mut cmd = Command::new(program);
        cmd.args(&self.spec.args).env_clear();
        for name in ["PATH", "SystemRoot", "SystemDrive", "windir", "ProgramData", "TEMP", "TMP"] {
            if let Some(value) = std::env::var_os(name) {
                cmd.env(name, value);
            }
        }
        cmd.envs(self.spec.env.iter().map(|(k, v)| (k, v)))
            .stdin(std::process::Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(output)
            .kill_on_drop(true);
        self.child = Some(cmd.spawn().with_context(|| format!("start {}", program.display()))?);
        let deadline = Instant::now() + START_TIMEOUT;
        loop {
            if let Ok(session) = self.engine.attach(&self.spec.endpoint).await {
                let session: SharedSession = session.into();
                self.session = Some(session.clone());
                return Ok(session);
            }
            if !self.running() || Instant::now() > deadline {
                self.kill().await;
                let log = self.spec.state_dir.join("client.log");
                bail!(Fault::new(Problem::Stopped, format!("the client did not start; see {}", log.display())));
            }
            sleep(Duration::from_millis(200)).await;
        }
    }

    async fn up(&self, session: &SharedSession) -> Result<()> {
        self.engine.hold_routes(&self.spec.state_dir)?;
        session.up().await
    }

    /// `quiet`: an attempt nobody asked for. A problem stays visible until it is solved.
    async fn connect(&mut self, setup_key: Option<&str>, quiet: bool) -> Result<()> {
        self.abandon_login();
        self.release().await;
        if self.view.problem == Some(Problem::Stopped) {
            // It may still run without answering.
            self.kill().await;
        }
        if !quiet {
            self.begin();
            self.publish();
        }
        let session = self.ensure_client().await?;
        // Brings the client to a known state; a login waits while it is connecting.
        let _ = session.down().await;
        let hostname = self.shared.cfg.hostname.clone();
        let net = self.net.clone();
        // The client needs half a minute to give up on a server, and obeys nothing meanwhile.
        let outcome = tokio::select! {
            outcome = session.login(&net, setup_key, &hostname) => Some(outcome),
            () = self.newer_order() => None,
        };
        let Some(outcome) = outcome else {
            self.kill().await;
            bail!(Interrupted);
        };
        match outcome? {
            LoginOutcome::Ready => {
                self.up(&session).await?;
                self.begin();
                Ok(())
            }
            LoginOutcome::NeedsBrowser { url, code } => {
                zerohub_core::model::validate_login_url(&url)?;
                self.view.state = State::NeedsLogin;
                self.view.problem = None;
                self.view.error = None;
                self.view.login_url = Some(url);
                let (tx, attempt) = (self.tx.clone(), self.attempt);
                self.login = Some(tokio::spawn(async move {
                    let result = session.wait_login(&code, &hostname).await;
                    let _ = tx.send(Order::LoginDone { attempt, result }).await;
                }));
                Ok(())
            }
        }
    }

    /// Returns when an order arrives that makes the current login pointless.
    async fn newer_order(&mut self) {
        while let Some(order) = self.rx.recv().await {
            match order {
                // Without a connection there is nothing to give up, and other networks wait for this.
                Order::Routes { reply, .. } => drop(reply.send(())),
                Order::Update(_) | Order::LoginDone { .. } => self.waiting.push_back(order),
                Order::Connect { .. } | Order::Start | Order::Disconnect { .. } | Order::Stop { .. } => {
                    return self.waiting.push_back(order);
                }
            }
        }
    }

    fn abandon_login(&mut self) {
        self.attempt += 1;
        if let Some(task) = self.login.take() {
            task.abort();
        }
    }

    async fn tick(&mut self) {
        if !self.wanted || self.login.is_some() {
            return;
        }
        if self.view.problem == Some(Problem::Stopped) {
            return;
        }
        if !self.running() {
            if self.child.is_some() && !self.crash().await {
                return;
            }
            return self.retry().await;
        }
        let Some(session) = self.session.clone() else { return };
        match session.snapshot().await {
            Ok(snap) => self.absorb(&session, snap).await,
            Err(_) if !self.running() => {}
            Err(e) => {
                self.release().await;
                self.fail(Problem::Stopped, format!("{e:#}"));
            }
        }
    }

    /// The client ended on its own. Returns whether to start it again without asking.
    async fn crash(&mut self) -> bool {
        self.kill().await;
        self.release().await;
        let again = self.crashed.replace(Instant::now()).is_some_and(|last| last.elapsed() < CRASH_WINDOW);
        if again {
            let log = self.spec.state_dir.join("client.log");
            self.fail(Problem::Stopped, format!("the client ended twice within a minute; see {}", log.display()));
        } else {
            self.begin();
            self.retry_at = Instant::now();
        }
        !again
    }

    async fn retry(&mut self) {
        if Instant::now() >= self.retry_at {
            self.retry_at = Instant::now() + RETRY;
            let result = self.connect(None, self.view.state == State::Error).await;
            self.note(&result);
        }
    }

    async fn absorb(&mut self, session: &SharedSession, snap: Snapshot) {
        if snap.state != State::Connected {
            let was_on = self.view.state == State::Connected;
            self.release().await;
            if was_on {
                self.begin();
            }
            match snap.state {
                State::Connecting => {
                    if let Some(error) = snap.error.filter(|_| self.connecting_since.elapsed() > PATIENCE) {
                        self.fail(Problem::Unreachable, error);
                    }
                }
                State::NeedsLogin => {
                    self.view.state = State::NeedsLogin;
                    self.view.problem = None;
                    self.view.error = None;
                }
                // Idle or failed although the user wants it: try again, at a slow pace.
                _ => self.retry().await,
            }
            return;
        }
        let Some(overlay) = snap.address else { return };
        let offer = Offer {
            id: self.net.id.clone(),
            name: self.net.name.clone(),
            managed: true,
            overlay,
            routes: if self.net.options.accept_routes { snap.routes.clone() } else { vec![] },
            disabled_routes: self.net.disabled_routes.clone(),
            domains: snap.domains.clone(),
        };
        let joined = {
            let mut board = self.shared.board();
            let reach = offer.reach();
            if board.reaches.get(&offer.id) != Some(&reach) {
                board.reaches.insert(offer.id.clone(), reach);
                self.shared.changed.notify_one();
            }
            board.arbiter.join(offer)
        };
        match joined {
            Ok(()) => {}
            Err(Refusal::Clash { by, ranges }) => {
                self.stop(false).await;
                let ranges: Vec<_> = ranges.iter().take(SHOWN).map(ToString::to_string).collect();
                self.shared.board().keep_off(&self.net.id, by, &ranges, Some(self.view.clone()));
                self.shared.changed.notify_one();
                return;
            }
            Err(Refusal::Installed(conflict)) => {
                self.release().await;
                let _ = session.down().await;
                self.wanted = false;
                self.fail(Problem::Other, conflict);
                return;
            }
        }
        self.measure(&snap.peers);
        if self.view.state != State::Connected {
            let _ = std::fs::write(self.shared.cfg.paths.signed_in(&self.net.id), "");
        }
        self.view.state = State::Connected;
        self.view.problem = None;
        self.view.error = None;
        self.view.address = Some(overlay);
        self.view.fqdn = Some(snap.fqdn);
        self.view.interface = snap.interface.or(self.view.interface.take());
        self.view.peers = snap.peers;
        self.view.routes = snap.routes;
        for route in &mut self.view.routes {
            route.enabled = !self.net.disabled_routes.contains(&route.id);
        }
        if let Err(e) = self.apply_routes(false).await {
            self.view.warnings.push(format!("Routes were not updated: {e:#}"));
        }
    }

    /// Makes routes and DNS follow the verdict of the arbiter.
    async fn apply_routes(&mut self, losing: bool) -> Result<()> {
        let Some(session) = self.session.clone().filter(|_| self.view.state == State::Connected) else { return Ok(()) };
        let verdict = {
            let board = self.shared.board();
            board.arbiter.verdict(&self.net.id, &board.preferences)
        };
        let used: BTreeSet<_> = self.view.routes.iter().filter(|r| r.selected).map(|r| r.id.clone()).collect();
        let give_up: Vec<_> = used.difference(&verdict.routes).cloned().collect();
        if !give_up.is_empty() {
            session.select_routes(give_up, false).await?;
        }
        if !losing {
            let take: Vec<_> = verdict.routes.difference(&used).cloned().collect();
            if !take.is_empty() {
                session.select_routes(take, true).await?;
            }
        }
        for route in &mut self.view.routes {
            route.selected = verdict.routes.contains(&route.id) && (!losing || route.selected);
        }
        self.view.warnings = verdict.warnings;
        let domains = if self.net.options.use_dns { verdict.domains } else { vec![] };
        self.apply_dns(domains).await;
        Ok(())
    }

    async fn apply_dns(&mut self, domains: Vec<String>) {
        let server = self.view.address.and_then(resolver_address);
        let plan = server.filter(|_| !domains.is_empty()).map(|server| DnsPlan { server, domains });
        if self.dns != plan {
            match self.host_dns(plan.clone()).await {
                Ok(()) => self.dns = plan,
                Err(e) => self.view.warnings.push(format!("DNS was not configured: {e:#}")),
            }
        }
        self.view.dns = self.dns.iter().flat_map(rules).collect();
    }

    /// Sets the DNS rules of this network, or removes them.
    async fn host_dns(&self, plan: Option<DnsPlan>) -> Result<()> {
        if self.shared.cfg.mode != Mode::Tunnel {
            return Ok(());
        }
        let id = self.net.id.clone();
        tokio::task::spawn_blocking(move || match plan {
            Some(plan) => hostdns::apply(&id, &plan),
            None => hostdns::clear(&id),
        })
        .await?
    }

    fn measure(&mut self, peers: &[Peer]) {
        let now = Instant::now();
        let sum = |f: fn(&Peer) -> u64| peers.iter().map(f).fold(0, u64::saturating_add);
        let (rx, tx) = (sum(|p| p.rx_bytes), sum(|p| p.tx_bytes));
        if let Some((at, old_rx, old_tx)) = self.traffic {
            let ms = (now - at).as_millis() as u64;
            if ms < 500 {
                return;
            }
            // A peer that reconnects starts at zero again.
            let rate = |new: u64, old: u64| new.saturating_sub(old).saturating_mul(1000) / ms;
            (self.view.rx_rate, self.view.tx_rate) = (rate(rx, old_rx), rate(tx, old_tx));
        }
        self.traffic = Some((now, rx, tx));
    }

    /// Gives up what a connected network holds on the host. State and problem stay.
    async fn release(&mut self) {
        if self.dns.is_some() {
            match self.host_dns(None).await {
                Ok(()) => self.dns = None,
                Err(e) => eprintln!("{}: remove DNS rules: {e:#}", self.net.id),
            }
        }
        {
            let mut board = self.shared.board();
            if self.wanted { board.arbiter.hold(&self.net.id) } else { board.arbiter.leave(&self.net.id) }
        }
        self.traffic = None;
        self.view = NetworkView {
            state: self.view.state,
            problem: self.view.problem,
            error: self.view.error.take(),
            ..self.blank()
        };
    }

    async fn stop(&mut self, forget: bool) {
        self.wanted = false;
        self.abandon_login();
        self.release().await;
        if self.running()
            && let Some(session) = &self.session
        {
            if forget && let Err(e) = session.deregister().await {
                eprintln!("{}: {e:#}", self.net.id);
            }
            // Lets the client take down its interface, routes and firewall rules.
            let _ = session.down().await;
        }
        self.kill().await;
        self.view.state = State::Off;
        self.view.problem = None;
        self.view.error = None;
    }

    async fn kill(&mut self) {
        self.session = None;
        let Some(mut child) = self.child.take() else { return };
        #[cfg(unix)]
        if let Some(pid) = child.id() {
            // SAFETY: the child has not been waited for, so the pid is still ours.
            unsafe { libc::kill(pid as i32, libc::SIGTERM) };
            if timeout(Duration::from_secs(8), child.wait()).await.is_ok() {
                return;
            }
        }
        let _ = child.start_kill();
        let _ = timeout(Duration::from_secs(5), child.wait()).await;
    }
}

async fn next_order(waiting: &mut VecDeque<Order>, rx: &mut mpsc::Receiver<Order>) -> Option<Order> {
    match waiting.pop_front() {
        Some(order) => Some(order),
        None => rx.recv().await,
    }
}

pub fn rules(plan: &DnsPlan) -> impl Iterator<Item = DnsRule> + '_ {
    plan.domains.iter().map(|domain| DnsRule { domain: domain.clone(), server: plan.server })
}
