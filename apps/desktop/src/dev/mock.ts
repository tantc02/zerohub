// Made-up data for working on the interface in a browser: `pnpm dev`, then for example
// http://127.0.0.1:5317/?platform=windows&theme=dark&count=15&window=tray
import type { Backend } from "../lib/api";
import type { Change, Hue, Network, Snapshot } from "../lib/types";

const NAMES: [string, Hue][] = [
  ["Production", "blue"], ["Home", "orange"], ["Staging", "teal"], ["Client A", "pink"], ["Warehouse", "purple"], ["Clinic", "green"],
  ["Logistics", "indigo"], ["Office", "cyan"], ["Retail", "red"], ["Cloud", "amber"], ["Research", "crimson"], ["Studio", "violet"],
  ["Partners", "brown"], ["Site", "grass"], ["Legacy", "gray"],
];
const query = new URLSearchParams(location.search);

function network(i: number): Network {
  const [name, hue] = NAMES[i]!;
  const state = i % 5 === 3 ? "needs_login" : i % 5 === 4 ? "off" : "connected";
  const on = state === "connected";
  const net = `100.${70 + i * 3}`;
  const route = (id: string, range: string, selected = true) => ({ id, range, domains: [], via: "gateway", selected: on && selected, enabled: true });
  return {
    id: `n${i}`, provider: "netbird", name, hue, state, managed: true, wanted: on,
    management_url: i % 2 ? "https://api.netbird.io" : `https://netbird.${name.toLowerCase().replace(" ", "-")}.example`,
    options: { auto_connect: true, accept_routes: true, use_dns: true, allow_ssh: false, block_inbound: false, quantum_resistant: i === 0 },
    login_url: null, error: null, address: on ? `${net}.14.7/16` : null, fqdn: "laptop.example", interface: `utun${101 + i}`, wg_port: 51821 + i,
    peers: on ? (["direct", "direct", "relayed", "idle", "offline"] as const).map((link, p) => ({
      name: ["database", "gateway", "grafana", "runner", "backup"][p]!, ip: `${net}.14.${p + 2}`, link,
      latency_ms: link === "direct" ? 8 + p * 3 : link === "relayed" ? 46 : null, since: Date.now() / 1000 - 3 * 86400 - 60, rx_bytes: 0, tx_bytes: 0,
    })) : [],
    rx_rate: on ? 4_200_000 / (i + 1) ** 2 : 0, tx_rate: on ? 860_000 / (i + 1) ** 2 : 0,
    routes: i === 0 ? [route("Office LAN", "10.20.0.0/16"), route("Database subnet", "10.8.0.0/24")]
      : i === 1 ? [route("Home LAN", "192.168.1.0/24"), { ...route("exit", "0.0.0.0/0", false), via: "pi-gateway" }]
      : i === 2 ? [route("Office LAN", "10.20.0.0/16", false), route("Cluster", "172.20.0.0/16")] : [],
    dns: on ? [{ domain: `${name.toLowerCase()}.example`, server: `${net}.255.254` }] : [], warnings: [],
  };
}

export function mock(): Backend {
  const listeners = new Set<(s: Snapshot) => void>();
  const networks = Array.from({ length: Number(query.get("count") ?? 5) }, (_, i) => network(i));
  let snap: Snapshot = {
    platform: query.get("platform") === "windows" ? "windows" : "macos", version: "0.1.0", helper: "ready", launch_at_login: false,
    reduce_transparency: false, importable: 2,
    settings: {
      theme: (query.get("theme") as "dark") ?? "light", material: (query.get("material") as "solid") ?? "regular", density: "comfortable",
      refraction: true, tray: true, notify: true,
    },
    overview: {
      helper_version: "0.1.0", networks, exit: null, next: { interface: `utun${101 + networks.length}`, wg_port: 51821 + networks.length },
      overlaps: networks.length > 2 ? [{ range: "10.20.0.0/16", networks: ["n0", "n2"], winner: "n0", can_choose: true }] : [],
      events: networks.length ? [
        { at: Date.now(), network: "n3", message: "Sign-in expired. Sign in again to reconnect." },
        { at: Date.now() - 4e5, network: "n0", message: "database switched from relayed to direct" },
        { at: Date.now() - 5e5, network: "n1", message: "Connected on utun102" },
      ] : [],
    },
  };
  const update = (change: Partial<Snapshot>) => {
    snap = { ...snap, ...change };
    listeners.forEach((l) => l(snap));
  };
  const patch = (match: (n: Network) => boolean, change: Partial<Network>) =>
    update({ overview: { ...snap.overview, networks: snap.overview.networks.map((n) => (match(n) ? { ...n, ...change } : n)) } });
  const connect = (match: (n: Network) => boolean) => {
    patch(match, { state: "connecting", wanted: true });
    setTimeout(() => patch((n) => match(n) && n.wanted, { state: "connected", address: "100.90.0.1/16" }), 1100);
  };
  const change = (c: Change) => {
    if (c.cmd === "connect_all") connect((n) => !n.wanted && n.state !== "needs_login");
    if (c.cmd === "disconnect_all") patch((n) => n.wanted, { state: "off", wanted: false });
    if (c.cmd === "disconnect") patch((n) => n.id === c.id, { state: "off", wanted: false });
    if (c.cmd === "set_options") patch((n) => n.id === c.id, { options: c.options });
    if (c.cmd === "set_exit") update({ overview: { ...snap.overview, exit: c.exit } });
    if (c.cmd === "set_winner") update({ overview: { ...snap.overview, overlaps: snap.overview.overlaps.map((o) => ({ ...o, winner: c.id })) } });
  };
  const nothing = async () => {};
  return {
    label: query.get("window") === "tray" ? "tray" : "main",
    snapshot: async () => snap,
    subscribe: async (listener) => {
      const own = (s: Snapshot) => listener(s);
      listeners.add(own);
      return () => void listeners.delete(own);
    },
    change: async (c) => change(c),
    addNetwork: async (n) => {
      const added = { ...network(snap.overview.networks.length % NAMES.length), ...n, id: `x${Date.now()}`, state: "needs_login" as const, login_url: "https://login.example/device" };
      update({ overview: { ...snap.overview, networks: [...snap.overview.networks, added] } });
      return { id: added.id, browser: true };
    },
    importProfiles: nothing,
    connect: async (id) => {
      connect((n) => n.id === id);
      return false;
    },
    cancelLogin: async (id) => patch((n) => n.id === id, { state: "off", wanted: false, login_url: null }),
    removeNetwork: async (id) => update({ overview: { ...snap.overview, networks: snap.overview.networks.filter((n) => n.id !== id) } }),
    copyAddress: nothing,
    openConsole: nothing,
    setSettings: async (settings) => update({ settings }),
    setLaunchAtLogin: async (on) => update({ launch_at_login: on }),
    openMain: nothing,
    quit: nothing,
    resizeTray: nothing,
    ready: nothing,
    windowAction: nothing,
  };
}
