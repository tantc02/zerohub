import { Dialog, Toast } from "radix-ui";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { Backend } from "./lib/api";
import { rivals } from "./lib/clash";
import { host, status, time } from "./lib/format";
import { layout } from "./lib/layout";
import { hadNetworks, known, noNetworks, rememberNetworks } from "./lib/nodata";
import { device, NAMES, needsSetup, source } from "./lib/services";
import type { Network, Service, Snapshot } from "./lib/types";
import { Activity } from "./screens/activity";
import { AddNetwork, WaitForLogin } from "./screens/add";
import { KeptOffCard, Switching } from "./screens/clash";
import { Blank, Empty } from "./screens/empty";
import { NetworkPage } from "./screens/network";
import { Overview } from "./screens/overview";
import { RemoveNetwork } from "./screens/remove";
import { Routes } from "./screens/routes";
import { Settings } from "./screens/settings";
import { ServicePage, Services } from "./screens/services";
import { Setup } from "./screens/setup";
import { AppProvider, useWindowSize } from "./ui/app";
import { Button, Dot, NetworkControl, Tip } from "./ui/controls";
import { ActivityIcon, AlertIcon, BackIcon, Logo, OverviewIcon, PencilIcon, PlusIcon, RoutesIcon, ServicesIcon, SettingsIcon } from "./ui/icons";
import { Lens } from "./ui/lens";
import { NetworkMenu } from "./ui/menu";

type Page = "overview" | "routes" | "activity" | "services" | "settings";
type Screen = Page | { network: string } | { service: Service["provider"] };
type Overlay = { kind: "add" } | { kind: "wait"; id: string; added: boolean };

const NAV = [
  ["overview", "Overview", OverviewIcon],
  ["routes", "Routes", RoutesIcon],
  ["activity", "Activity", ActivityIcon],
  ["services", "Services", ServicesIcon],
] as const;

function Captions({ api }: { api: Backend }) {
  return (
    <div className="captions">
      <button type="button" aria-label="Minimize" onClick={() => void api.windowAction("minimize")}>
        <svg aria-hidden width="10" height="10" stroke="currentColor"><path d="M0 5.5h10" /></svg>
      </button>
      <button type="button" aria-label="Maximize" onClick={() => void api.windowAction("toggleMaximize")}>
        <svg aria-hidden width="10" height="10" fill="none" stroke="currentColor"><rect x=".5" y=".5" width="9" height="9" rx="1.5" /></svg>
      </button>
      <button type="button" className="close" aria-label="Close" onClick={() => void api.windowAction("close")}>
        <svg aria-hidden width="10" height="10" stroke="currentColor"><path d="M.5.5l9 9M9.5.5l-9 9" /></svg>
      </button>
    </div>
  );
}

/** The name of a network as a text field in place of the title. */
function NameField({ name, save, close }: { name: string; save: (name: string) => void; close: () => void }) {
  return (
    <input
      className="input name" aria-label="Network name" defaultValue={name} maxLength={64} autoFocus onFocus={(e) => e.target.select()}
      onKeyDown={(e) => {
        // Enter also ends a word in an input method, for example in Vietnamese or Japanese.
        if (e.nativeEvent.isComposing) return;
        const value = e.currentTarget.value.trim();
        if (e.key === "Escape") close();
        if (e.key === "Enter" && value) {
          if (value !== name) save(value);
          close();
        }
      }}
    />
  );
}

function HelperStopped({ api, mac, run }: { api: Backend; mac: boolean; run: (work: Promise<unknown>) => void }) {
  const [busy, setBusy] = useState(false);
  return (
    <div role="alert" className="card notice above">
      <AlertIcon />
      <div className="grow">
        <div style={{ fontWeight: 600 }}>ZeroHub’s helper has stopped</div>
        <div className="dim pretty">
          No network can connect until it’s running again. Your settings are safe.{" "}
          {mac ? "macOS will ask for an administrator password." : "Windows will ask for permission."}
        </div>
      </div>
      <Button kind="primary" disabled={busy} onClick={() => { setBusy(true); run(api.restartHelper().finally(() => setBusy(false))); }}>
        Restart helper
      </Button>
    </div>
  );
}

/** Networks whose login expired while the app was watching, with the time it happened. */
function useExpired(networks: Network[], waiting?: string) {
  const [expired, setExpired] = useState<Record<string, number>>({});
  const before = useRef(new Map<string, Network["state"]>());
  useEffect(() => {
    for (const n of networks) {
      const old = before.current.get(n.id);
      if (n.state === "needs_login" && old !== undefined && old !== "needs_login" && n.id !== waiting && !n.login_url) {
        setExpired((e) => ({ ...e, [n.id]: Date.now() }));
      }
      before.current.set(n.id, n.state);
    }
  }, [networks, waiting]);
  const dismiss = (id: string) => setExpired(({ [id]: _, ...rest }) => rest);
  return { expired, dismiss };
}

export function MainWindow({ api, snap }: { api: Backend; snap: Snapshot }) {
  const size = useWindowSize();
  const [screen, setScreen] = useState<Screen>("overview");
  const [overlay, setOverlay] = useState<Overlay>();
  const [editing, setEditing] = useState(false);
  const [asking, setAsking] = useState<string>();
  /** A network that others have to turn off for. */
  const [switching, setSwitching] = useState<string>();
  /** On their way out: leaving a network can take a few seconds. */
  const [removed, setRemoved] = useState<string[]>([]);
  const networks = useMemo(() => snap.overview.networks.filter((n) => n.managed && !removed.includes(n.id)), [snap, removed]);
  // Stays until Continue, also after everything is in place.
  const missing = needsSetup(snap);
  const [setup, setSetup] = useState(missing);
  const [cause, setCause] = useState(snap.helper);
  if (missing && !setup) {
    setSetup(true);
    setCause(snap.helper);
  }
  const halted = snap.helper === "stopped" && !setup;
  const mac = snap.platform === "macos";
  const l = layout(snap.platform, size.width, size.height, networks.length, snap.settings.density);
  const waiting = overlay?.kind === "wait" ? networks.find((n) => n.id === overlay.id) : undefined;
  const { expired, dismiss } = useExpired(networks, waiting?.id);

  // A network that was added but never connected does not count: giving up its login is no removal.
  const connected = networks.some((n) => n.state === "connected");
  useEffect(() => {
    if (connected) rememberNetworks();
  }, [connected]);

  const fromTray = useRef(() => {});
  useEffect(() => {
    fromTray.current = () => {
      if (!overlay) add();
    };
  });
  useEffect(() => {
    const stop = api.onAdd(() => fromTray.current());
    return () => void stop.then((off) => off());
  }, [api]);

  // Closes the dialog once the login ended in any way. The dialog can open before the snapshot
  // that shows the login, so it has to be seen first.
  const seenLogin = useRef(false);
  useEffect(() => {
    if (overlay?.kind !== "wait") seenLogin.current = false;
    else if (waiting?.state === "needs_login" && waiting.login_url) seenLogin.current = true;
    else if (seenLogin.current) setOverlay(undefined);
  }, [overlay, waiting]);

  // Failures show up in the state of the network and in its activity.
  const run = (work: Promise<unknown>) => void work.catch((e: unknown) => console.error(e));
  const signIn = (id: string) => {
    dismiss(id);
    const network = networks.find((n) => n.id === id);
    if (network && rivals(snap.overview, network).length > 0) return setSwitching(id);
    run(api.connect(id).then((opened) => opened && setOverlay({ kind: "wait", id, added: false })));
  };
  const cancelWait = () => {
    if (overlay?.kind === "wait") run(api.cancelLogin(overlay.id, overlay.added));
    setOverlay(undefined);
  };

  const go = (to: Screen, edit = false) => {
    setScreen(to);
    setEditing(edit);
  };
  const remove = (id: string) => {
    rememberNetworks();
    setRemoved((ids) => [...ids, id]);
    if (typeof screen === "object" && "network" in screen && screen.network === id) go("overview");
    // Comes back if it could not be removed.
    run(api.removeNetwork(id).catch((e: unknown) => {
      setRemoved((ids) => ids.filter((i) => i !== id));
      throw e;
    }));
  };

  const current = typeof screen === "object" && "network" in screen ? networks.find((n) => n.id === screen.network) : undefined;
  // Goes back to the list when the copy it was about is gone.
  const service = typeof screen === "object" && "service" in screen ? snap.services.find((s) => s.provider === screen.service && source(s)) : undefined;
  const page = typeof screen !== "object" ? screen : "network" in screen ? (current ? "network" : "overview") : service ? "service" : "services";
  const empty = networks.length === 0;
  const words = noNetworks(hadNetworks());
  // Without the helper there is nothing to add a network to.
  const add = () => (setup ? go("overview") : setOverlay({ kind: "add" }));
  // The NetBird app may still carry traffic of its own, and Routes shows it.
  const bare = empty && !snap.overview.networks.some((n) => n.state === "connected");
  // An older helper answers nothing this app understands, so these pages have nothing to say but that.
  const update = setup && cause === "outdated" && ["overview", "routes", "activity"].includes(page);
  const live = networks.filter((n) => n.state === "connected").length;
  const anyOn = networks.some((n) => n.wanted);

  const [title, subtitle]: [string, string] =
    update ? ["Setup", "\u00a0"]
    : page === "network" && current ? [current.name, `${status(current)}, ${host(current.management_url)}`]
    : page === "routes" ? ["Routes", `Where traffic from ${mac ? "this Mac" : "this PC"} goes`]
    : page === "activity" ? ["Activity", "Today"]
    : page === "services" ? ["Services", "The software that carries your networks"]
    : page === "service" && service ? [NAMES[service.provider], {
      official: `Official version, already on ${device(snap.platform)}`, own: `Installed by you, already on ${device(snap.platform)}`, managed: "Managed by ZeroHub",
    }[source(service)!]]
    : page === "settings" ? ["Settings", `ZeroHub ${snap.version}`]
    : setup ? ["Setup", cause === "missing" ? `First time on this ${mac ? "Mac" : "PC"}` : "\u00a0"]
    : snap.helper === "starting" || (halted && empty) ? ["Overview", "\u00a0"]
    : ["Overview", empty ? words.subtitle : `${live} of ${networks.length}${l.rail ? "" : " networks"} connected`];

  const body: ReactNode =
    update ? <Setup key="setup" done={() => setSetup(false)} />
    : page === "network" && current ? <NetworkPage key={current.id} network={current} wide={!l.rail} />
    : (page === "routes" && bare) || (page === "activity" && empty) ? known(snap) && <Blank page={page} add={add} />
    : page === "routes" ? <Routes overview={() => go("overview")} />
    : page === "activity" ? <Activity networks={networks} rail={l.rail} />
    : page === "services" ? <Services open={(s) => go({ service: s.provider })} />
    : page === "service" && service ? <ServicePage service={service} networks={networks} />
    : page === "settings" ? <Settings />
    : setup ? <Setup done={() => setSetup(false)} />
    : empty && snap.helper !== "ready" ? null
    : empty ? <Empty add={add} />
    : <Overview layout={l} networks={networks} open={(id) => go({ network: id })} />;

  const nav = (id: Page, label: string, Icon: () => ReactNode) => (
    <Tip key={id} text={l.rail ? label : undefined}>
      <button type="button" className="nav" aria-label={label} aria-current={page === id || (id === "services" && page === "service") ? "page" : undefined} onClick={() => go(id)}>
        <Icon />
        {!l.rail && <span className="grow">{label}</span>}
      </button>
    </Tip>
  );
  const refract = snap.settings.refraction && !mac ? "refract" : "";

  return (
    <AppProvider value={{ api, snap, run, signIn, halted, rename: (id) => go({ network: id }, true), remove: setAsking }}>
      {!mac && <Lens />}
      <div className="window">
        <div className="tint" />
        <div className="pane" style={mac ? undefined : { left: l.sideWidth }} />
        <div className="drag" data-tauri-drag-region />
        <nav className={`side ${l.rail ? "rail" : ""} ${l.dense ? "dense" : ""}`} aria-label="Main" style={{ width: l.sideWidth }}>
          <div className="row titlebar" data-tauri-drag-region>
            {!mac && <><Logo size={18} small />{!l.rail && <span>ZeroHub</span>}</>}
          </div>
          <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>{NAV.map(([id, label, icon]) => nav(id, label, icon))}</div>
          {!l.rail && (!empty || known(snap)) && <div className="side-title">Networks</div>}
          <div className="side-list">
            {!l.rail && networks.map((n) => (
              <NetworkMenu key={n.id} network={n}>
                <div className={`side-net ${current?.id === n.id ? "current" : ""}`}>
                  <button type="button" className="nav" onClick={() => go({ network: n.id })}>
                    <Dot hue={n.hue} state={n.state} />
                    <span className="grow" style={{ display: "flex", flexDirection: "column" }}>
                      <span className="strong clip">{n.name}</span>
                      {!l.dense && <span className={n.state === "error" ? "bad" : "faint"} style={{ fontSize: 11.5 }}>{status(n)}</span>}
                    </span>
                  </button>
                  <NetworkControl network={n} onConnect={() => signIn(n.id)} onDisconnect={() => run(api.change({ cmd: "disconnect", id: n.id }))} />
                </div>
              </NetworkMenu>
            ))}
            {!l.rail && empty && known(snap) && <div className="faint" style={{ padding: "4px 10px" }}>{words.side}</div>}
          </div>
          {nav("settings", "Settings", SettingsIcon)}
        </nav>
        <main className={`main ${l.rail ? "rail-page" : ""}`}>
          {!mac && <Captions api={api} />}
          <header className="head">
            <div className="grow">
              {page === "network" && current && editing && !halted ? (
                <NameField name={current.name} save={(name) => run(api.change({ cmd: "rename", id: current.id, name }))} close={() => setEditing(false)} />
              ) : (
                <div className="row" style={{ gap: 4 }}>
                  {page === "service" && <button type="button" className="pencil back" aria-label="Back to Services" onClick={() => go("services")}><BackIcon /></button>}
                  <h1 className="clip">{title}</h1>
                  {page === "network" && !halted && (
                    <button type="button" className="pencil" aria-label="Rename network" title="Rename" onClick={() => setEditing(true)}><PencilIcon /></button>
                  )}
                </div>
              )}
              <div className="dim clip">{subtitle}</div>
            </div>
            {page === "network" && current && ["off", "connecting", "connected"].includes(current.state) && (
              <NetworkControl network={current} onConnect={() => signIn(current.id)} onDisconnect={() => run(api.change({ cmd: "disconnect", id: current.id }))} />
            )}
            {page === "overview" && !empty && !setup && !halted && (
              <div className={`bar lens ${refract}`}>
                {l.showAll && (
                  <Button kind="plain" onClick={() => run(api.change({ cmd: anyOn ? "disconnect_all" : "connect_all" }))}>
                    {anyOn ? "Disconnect all" : "Connect all"}
                  </Button>
                )}
                <Button kind="primary" onClick={() => setOverlay({ kind: "add" })}><PlusIcon />Add network</Button>
              </div>
            )}
          </header>
          {halted && <HelperStopped api={api} mac={mac} run={run} />}
          {!halted && !setup && page !== "overview" && !empty && <KeptOffCard />}
          {body}
        </main>
      </div>
      <Dialog.Root open={overlay?.kind === "add" || waiting !== undefined} onOpenChange={(open) => !open && (overlay?.kind === "wait" ? cancelWait() : setOverlay(undefined))}>
        <Dialog.Portal>
          <Dialog.Overlay className="scrim">
            <Dialog.Content className="dialog sheet" aria-describedby={undefined} onInteractOutside={(e) => e.preventDefault()}>
              {overlay?.kind === "add" && (
                <AddNetwork networks={networks} close={() => setOverlay(undefined)} onAdded={(id, browser) => setOverlay(browser ? { kind: "wait", id, added: true } : undefined)} />
              )}
              {waiting && <WaitForLogin network={waiting} cancel={cancelWait} />}
            </Dialog.Content>
          </Dialog.Overlay>
        </Dialog.Portal>
      </Dialog.Root>
      <Switching network={networks.find((n) => n.id === switching)} close={() => setSwitching(undefined)} />
      <RemoveNetwork network={networks.find((n) => n.id === asking)} close={() => setAsking(undefined)} remove={remove} />
      {networks.filter((n) => expired[n.id] && n.state === "needs_login").map((n) => (
        <Toast.Root key={n.id} className="toast sheet" duration={Infinity} onOpenChange={(open) => !open && dismiss(n.id)}>
          <div>
            <Toast.Title style={{ fontWeight: 600 }}>{n.name} needs you to sign in</Toast.Title>
            <Toast.Description className="dim">
              Your session expired at {time(expired[n.id]!).slice(0, 5)}.{live > 0 && " Other networks are still connected."}
            </Toast.Description>
          </div>
          <div className="row" style={{ gap: 8 }}>
            <Toast.Action asChild altText="Sign in"><Button kind="primary" onClick={() => signIn(n.id)}>Sign in</Button></Toast.Action>
            <Toast.Close asChild><Button>Not now</Button></Toast.Close>
          </div>
        </Toast.Root>
      ))}
      <Toast.Viewport className="toasts" />
    </AppProvider>
  );
}
