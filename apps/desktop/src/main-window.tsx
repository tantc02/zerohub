import { Dialog, Toast } from "radix-ui";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { Backend } from "./lib/api";
import { host, status, time } from "./lib/format";
import { layout } from "./lib/layout";
import type { Network, Snapshot } from "./lib/types";
import { Activity } from "./screens/activity";
import { AddNetwork, WaitForLogin } from "./screens/add";
import { Empty } from "./screens/empty";
import { NetworkPage } from "./screens/network";
import { Overview } from "./screens/overview";
import { Routes } from "./screens/routes";
import { Settings } from "./screens/settings";
import { AppProvider, useWindowSize } from "./ui/app";
import { Button, Dot, NetworkControl, Tip } from "./ui/controls";
import { ActivityIcon, Logo, OverviewIcon, PlusIcon, RoutesIcon, SettingsIcon } from "./ui/icons";
import { Lens } from "./ui/lens";
import { NetworkMenu } from "./ui/menu";

type Screen = "overview" | "routes" | "activity" | "settings" | { network: string };
type Overlay = { kind: "add" } | { kind: "wait"; id: string; added: boolean };

const NAV = [
  ["overview", "Overview", OverviewIcon],
  ["routes", "Routes", RoutesIcon],
  ["activity", "Activity", ActivityIcon],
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
  const networks = useMemo(() => snap.overview.networks.filter((n) => n.managed), [snap]);
  const mac = snap.platform === "macos";
  const l = layout(snap.platform, size.width, size.height, networks.length, snap.settings.density);
  const waiting = overlay?.kind === "wait" ? networks.find((n) => n.id === overlay.id) : undefined;
  const { expired, dismiss } = useExpired(networks, waiting?.id);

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
    run(api.connect(id).then((opened) => opened && setOverlay({ kind: "wait", id, added: false })));
  };
  const cancelWait = () => {
    if (overlay?.kind === "wait") run(api.cancelLogin(overlay.id, overlay.added));
    setOverlay(undefined);
  };

  const current = typeof screen === "object" ? networks.find((n) => n.id === screen.network) : undefined;
  const page = typeof screen === "object" ? (current ? "network" : "overview") : screen;
  const empty = networks.length === 0;
  const live = networks.filter((n) => n.state === "connected").length;
  const anyOn = networks.some((n) => n.wanted);
  const overlaps = snap.overview.overlaps.length;

  const [title, subtitle]: [string, string] =
    page === "network" && current ? [current.name, `${status(current.state)}, ${host(current.management_url)}`]
    : page === "routes" ? ["Routes", `Where traffic from ${mac ? "this Mac" : "this PC"} goes`]
    : page === "activity" ? ["Activity", "Today"]
    : page === "settings" ? ["Settings", `ZeroHub ${snap.version}`]
    : ["Overview", empty ? "No networks yet" : `${live} of ${networks.length}${l.rail ? "" : " networks"} connected`];

  const body: ReactNode =
    page === "network" && current ? <NetworkPage key={current.id} network={current} wide={!l.rail} />
    : page === "routes" ? <Routes picture={!l.rail} />
    : page === "activity" ? <Activity networks={networks} rail={l.rail} />
    : page === "settings" ? <Settings />
    : empty ? <Empty add={() => setOverlay({ kind: "add" })} />
    : <Overview layout={l} networks={networks} open={(id) => setScreen({ network: id })} review={() => setScreen("routes")} />;

  const nav = (id: "overview" | "routes" | "activity" | "settings", label: string, Icon: () => ReactNode) => (
    <Tip key={id} text={l.rail ? label : undefined}>
      <button type="button" className="nav" aria-label={label} aria-current={page === id ? "page" : undefined} onClick={() => setScreen(id)}>
        <Icon />
        {!l.rail && <span className="grow">{label}</span>}
        {id === "routes" && overlaps > 0 && (
          <span className="badge" role="img" aria-label={`${overlaps} ${overlaps === 1 ? "overlap" : "overlaps"}`}>{overlaps}</span>
        )}
      </button>
    </Tip>
  );
  const refract = snap.settings.refraction && !mac ? "refract" : "";

  return (
    <AppProvider value={{ api, snap, run, signIn }}>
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
          {!l.rail && <div className="side-title">Networks</div>}
          <div className="side-list">
            {!l.rail && networks.map((n) => (
              <NetworkMenu key={n.id} network={n}>
                <div className={`side-net ${current?.id === n.id ? "current" : ""}`}>
                  <button type="button" className="nav" onClick={() => setScreen({ network: n.id })}>
                    <Dot hue={n.hue} state={n.state} />
                    <span className="grow" style={{ display: "flex", flexDirection: "column" }}>
                      <span className="strong clip">{n.name}</span>
                      {!l.dense && <span className="faint" style={{ fontSize: 11.5 }}>{status(n.state)}</span>}
                    </span>
                  </button>
                  <NetworkControl network={n} onConnect={() => signIn(n.id)} onDisconnect={() => run(api.change({ cmd: "disconnect", id: n.id }))} />
                </div>
              </NetworkMenu>
            ))}
            {!l.rail && empty && <div className="faint" style={{ padding: "4px 10px" }}>None yet</div>}
          </div>
          {nav("settings", "Settings", SettingsIcon)}
        </nav>
        <main className={`main ${l.rail ? "rail-page" : ""}`}>
          {!mac && <Captions api={api} />}
          <header className="head">
            <div className="grow"><h1 className="clip">{title}</h1><div className="dim clip">{subtitle}</div></div>
            {page === "overview" && !empty && (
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
