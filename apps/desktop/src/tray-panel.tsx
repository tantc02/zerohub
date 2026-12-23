import { Select } from "radix-ui";
import { useEffect, useRef, useState } from "react";
import type { Backend } from "./lib/api";
import { held, rivals } from "./lib/clash";
import { rate, status } from "./lib/format";
import { hadNetworks, known, noNetworks } from "./lib/nodata";
import type { Network, Snapshot } from "./lib/types";
import { TraySwitching } from "./screens/clash";
import { useExits } from "./screens/routes";
import { AppProvider } from "./ui/app";
import { Button, Dot, NetworkControl } from "./ui/controls";
import { ChevronIcon } from "./ui/icons";

function ExitNode() {
  const exits = useExits();
  return (
    <Select.Root value={exits.value} onValueChange={exits.pick}>
      <Select.Trigger className="nav" aria-label="Exit node">
        <span className="grow">Exit node</span>
        <span className="dim clip"><Select.Value /></span>
        <ChevronIcon />
      </Select.Trigger>
      <Select.Portal>
        <Select.Content className="menu quiet sheet" position="popper" align="end" collisionPadding={10} style={{ width: 300 }}>
          <Select.Viewport>
            <Select.Item className="item" value="none"><Select.ItemText>None</Select.ItemText><Select.ItemIndicator>✓</Select.ItemIndicator></Select.Item>
            {exits.choices.map((c) => (
              <Select.Item key={c.value} className="item" value={c.value}><Select.ItemText>{c.name}</Select.ItemText><span>{c.note}</span></Select.Item>
            ))}
          </Select.Viewport>
        </Select.Content>
      </Select.Portal>
    </Select.Root>
  );
}

export function TrayPanel({ api, snap }: { api: Backend; snap: Snapshot }) {
  const networks = snap.overview.networks.filter((n) => n.managed);
  const body = useRef<HTMLDivElement>(null);
  const mac = snap.platform === "macos";
  const empty = networks.length === 0;
  const anyOn = networks.some((n) => n.wanted);
  const run = (work: Promise<unknown>) => void work.catch((e: unknown) => console.error(e));
  const halted = snap.helper === "stopped";
  const off = (n: Network) => (halted ? [] : rivals(snap.overview, n));
  const [asking, setAsking] = useState<string>();
  const wanted = networks.find((n) => n.id === asking);
  const ask = wanted && off(wanted).length > 0;
  const signIn = (id: string) => {
    const network = networks.find((n) => n.id === id);
    if (network && off(network).length > 0) setAsking(id);
    else run(api.connect(id));
  };
  const line = (n: Network) => (n.state === "connected" ? `↓ ${rate(n.rx_rate)}   ↑ ${rate(n.tx_rate)}` : (held(off(n)) ?? status(n)));
  const skipped = snap.overview.kept_off.filter((k) => !k.turned_off).flatMap((k) => networks.filter((n) => n.id === k.network && !n.wanted));
  const note = skipped.length > 0 && `${skipped.length > 1 ? `${skipped.length} networks` : skipped[0]!.name} stayed off: same addresses`;
  // The panel has no menu, so nothing here asks for these.
  const none = () => {};

  useEffect(() => {
    const el = body.current;
    if (!el) return;
    const watch = new ResizeObserver(() => void api.resizeTray(Math.ceil(el.getBoundingClientRect().height)));
    watch.observe(el);
    return () => watch.disconnect();
  }, [api]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (!(mac ? e.metaKey : e.ctrlKey)) return;
      const action = { o: () => api.openMain(), q: api.quit }[e.key.toLowerCase()];
      if (action) {
        e.preventDefault();
        run(action());
      }
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, [api, mac]);

  return (
    <AppProvider value={{ api, snap, run, signIn, halted, rename: none, remove: none }}>
      <div className="tray" ref={body}>
        <div className="tint" />
        <div className="tray-body">
          {ask ? <TraySwitching network={wanted} off={off(wanted)} close={() => setAsking(undefined)} /> : <>
          {empty && known(snap) && (
            <div style={{ padding: "0 10px 8px" }}>
              <div style={{ fontWeight: 600, fontSize: 14 }}>{noNetworks(hadNetworks()).tray}</div>
              <div className="dim pretty" style={{ marginTop: 2 }}>Add one, and you can turn it on and off from here.</div>
              <Button kind="primary" style={{ marginTop: 12 }} onClick={() => run(api.openMain(true))}>Add network</Button>
            </div>
          )}
          {!empty && <div className="row" style={{ justifyContent: "space-between", padding: "0 6px 10px 10px" }}>
            <div style={{ minWidth: 0 }}>
              <div style={{ fontWeight: 600, fontSize: 14 }}>{networks.filter((n) => n.state === "connected").length} of {networks.length} connected</div>
              {note && <div className="small dim">{note}</div>}
            </div>
            <Button disabled={halted} onClick={() => run(api.change({ cmd: anyOn ? "disconnect_all" : "connect_all" }))}>
              {anyOn ? "Disconnect all" : "Connect all"}
            </Button>
          </div>}
          <div className="tray-nets">
            {networks.map((n) => (
              <div key={n.id} className="tray-net">
                <Dot hue={n.hue} state={n.state} />
                <div className="grow">
                  <div className="strong clip">{n.name}</div>
                  <div className={`small num ${n.state === "error" ? "bad" : "dim"}`} style={{ whiteSpace: "pre" }}>{line(n)}</div>
                </div>
                <NetworkControl network={n} onConnect={() => signIn(n.id)} onDisconnect={() => run(api.change({ cmd: "disconnect", id: n.id }))} />
              </div>
            ))}
          </div>
          {(!empty || known(snap)) && <div style={{ height: 1, margin: "8px 10px", background: "var(--line)" }} />}
          {!empty && <ExitNode />}
          <button type="button" className="nav" onClick={() => run(api.openMain())}><span className="grow">Open ZeroHub</span><span className="dim">{mac ? "⌘O" : "Ctrl+O"}</span></button>
          <button type="button" className="nav" onClick={() => run(api.quit())}><span className="grow">{empty ? "Quit ZeroHub" : "Quit and disconnect"}</span><span className="dim">{mac ? "⌘Q" : "Ctrl+Q"}</span></button>
          </>}
        </div>
      </div>
    </AppProvider>
  );
}
