// Made-up data for working on the interface in a browser: `pnpm dev`, then for example
// http://127.0.0.1:5317/?platform=windows&theme=dark&count=15&window=tray
// sample=errors|helper, setup=found|fresh|denied|old, netbird=official|own|old|ancient|managed|update|none|off|full,
// sample=alloff|bare|removed|found|left|wide, import=none, own=on|off|login. In the Add dialog a URL with "wrong" or a key with "wrong" fails.
import type { Backend } from "../lib/api";
import { rememberNetworks } from "../lib/nodata";
import type { AddError, Change, Hue, Network, Outcome, Service, Snapshot } from "../lib/types";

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
    login_url: null, problem: null, error: null, address: on ? `${net}.14.7/16` : null, fqdn: "laptop.example", interface: `utun${101 + i}`, wg_port: 51821 + i,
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

function netbird(mac: boolean, kind: string): Service {
  const own = { official: true, version: "0.84.1", location: mac ? "/usr/local/bin/netbird" : "C:\\Program Files\\NetBird", usable: true };
  const base: Service = {
    provider: "netbird", choice: "installed", version: "0.84.1", capacity: 2, own, latest: "0.84.1",
    managed_location: mac ? "/Library/PrivilegedHelperTools/dev.zerohub.netbird" : "C:\\Program Files\\ZeroHub\\netbird.exe",
  };
  const managed = { choice: "managed", capacity: 32 } as const;
  switch (kind) {
    case "own": return { ...base, own: { ...own, official: false, location: "/opt/homebrew/bin/netbird" } };
    case "old": return { ...base, version: "0.60.4", own: { ...own, version: "0.60.4" } };
    case "ancient": return { ...base, ...managed, own: { ...own, version: "0.28.4", usable: false } };
    case "managed": return { ...base, ...managed };
    case "update": return { ...base, ...managed, version: "0.83.0" };
    case "none": return { ...base, choice: "off", version: null, own: null };
    case "off": return { ...base, choice: "off", version: null };
    default: return base;
  }
}

export function mock(): Backend {
  const listeners = new Set<(s: Snapshot) => void>();
  const networks = Array.from({ length: Number(query.get("count") ?? 5) }, (_, i) => network(i));
  let snap: Snapshot = {
    platform: query.get("platform") === "windows" ? "windows" : "macos", version: "0.1.0", helper: "ready", services: [netbird(query.get("platform") !== "windows", query.get("netbird") ?? "official")], launch_at_login: false,
    reduce_transparency: false, importable: query.get("import") === "none" ? [] : ["Office", "Personal"],
    settings: {
      theme: (query.get("theme") as "dark") ?? "light", material: (query.get("material") as "solid") ?? "regular", density: "comfortable",
      refraction: true, tray: true, notify: true,
    },
    overview: {
      helper_version: "0.1.0", networks, exit: null, next: query.get("netbird") === "full" ? null : { interface: `utun${101 + networks.length}`, wg_port: 51821 + networks.length },
      clashes: networks.length < 5 ? [] : query.get("sample") === "wide"
        ? [0, 1, 2].map((i) => ({ networks: [`n${i}`, "n4"] as [string, string], ranges: [["10.20.0.0/16", "192.168.1.0/24", "172.20.0.0/16"][i]!] }))
        : [{ networks: ["n0", "n4"], ranges: ["10.20.0.0/16"] }],
      kept_off: query.get("sample") === "found" ? [{ network: "n4", by: ["n0"], turned_off: true }]
        : query.get("sample") === "left" ? [{ network: "n4", by: ["n0"], turned_off: false }] : [],
      events: networks.length ? [
        { at: Date.now(), network: "n3", message: "Sign-in expired. Sign in again to reconnect." },
        { at: Date.now() - 4e5, network: "n0", message: "database switched from relayed to direct" },
        { at: Date.now() - 5e5, network: "n1", message: "Connected on utun102" },
      ] : [],
    },
  };
  const setup = query.get("setup");
  if (setup) snap = { ...snap, helper: setup === "old" ? "outdated" : "missing", services: snap.services.map((s) => ({ ...s, choice: null, version: null, own: setup === "fresh" ? null : s.own })), overview: { ...snap.overview, networks: [] } };
  if (query.get("sample") === "helper") {
    const off = snap.overview.networks.map((n) => ({ ...n, state: "off" as const, wanted: false, address: null, peers: [], login_url: null }));
    snap = { ...snap, helper: "stopped", overview: { ...snap.overview, networks: off } };
  }
  if (query.get("sample") === "errors") {
    const broken = { state: "error" as const, address: null, peers: [] };
    networks[0] = { ...networks[0]!, ...broken, problem: "unreachable", error: "192.0.2.1:443: no answer within 5 s" };
    networks[1] = { ...networks[1]!, ...broken, problem: "stopped", error: "the client ended twice within a minute" };
    snap = { ...snap, overview: { ...snap.overview } };
  }
  // The network of the NetBird app, on, off or without a session.
  const own = query.get("own");
  if (own) {
    const state = own === "off" ? "off" : own === "login" ? "needs_login" : "connected";
    const { address, peers, routes, dns, ...rest } = network(0);
    networks[0] = { ...rest, id: "system", name: "work", hue: "orange", managed: false, state, wanted: state === "connected", interface: "utun100", wg_port: null,
      ...(state === "connected" ? { address, peers, routes, dns } : { address: null, peers: [], routes: [], dns: [] }) };
    snap = { ...snap, overview: { ...snap.overview, clashes: snap.overview.clashes.map((c) => ({ ...c, networks: ["system", c.networks[1]] })) } };
  }
  if (query.get("sample") === "alloff") {
    const off = snap.overview.networks.map((n) => ({ ...n, state: "off" as const, wanted: false, address: null, peers: [], routes: [], dns: [] }));
    snap = { ...snap, overview: { ...snap.overview, networks: off } };
  }
  // The first network is new and has nothing to show.
  if (query.get("sample") === "bare") networks[0] = { ...networks[0]!, peers: [], routes: [] };
  if (query.get("sample") === "removed") {
    rememberNetworks();
    snap = { ...snap, overview: { ...snap.overview, networks: [], events: [] } };
  } else localStorage.clear();
  let denials = setup === "denied" ? 1 : 0;
  const admin = async (change: Partial<Snapshot>): Promise<Outcome> => {
    await new Promise((done) => setTimeout(done, 300));
    if (denials-- > 0) return "denied";
    update(change);
    return "done";
  };
  const update = (change: Partial<Snapshot>) => {
    snap = { ...snap, ...change };
    listeners.forEach((l) => l(snap));
  };
  const patch = (match: (n: Network) => boolean, change: Partial<Network>) =>
    update({ overview: { ...snap.overview, networks: snap.overview.networks.map((n) => (match(n) ? { ...n, ...change } : n)) } });
  const connect = (match: (n: Network) => boolean) => {
    patch(match, { state: "connecting", wanted: true, problem: null, error: null });
    setTimeout(() => patch((n) => match(n) && n.wanted, { state: "connected", address: "100.90.0.1/16" }), 1100);
  };
  const change = (c: Change) => {
    if (c.cmd === "connect_all") connect((n) => !n.wanted && n.state !== "needs_login");
    if (c.cmd === "disconnect_all") patch((n) => n.wanted, { state: "off", wanted: false });
    if (c.cmd === "disconnect") patch((n) => n.id === c.id, { state: "off", wanted: false });
    if (c.cmd === "rename") patch((n) => n.id === c.id, { name: c.name });
    if (c.cmd === "set_options") patch((n) => n.id === c.id, { options: c.options });
    if (c.cmd === "set_exit") update({ overview: { ...snap.overview, exit: c.exit } });
    if (c.cmd === "dismiss") update({ overview: { ...snap.overview, kept_off: snap.overview.kept_off.filter((k) => !c.networks.includes(k.network)) } });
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
      const fail = (field: "server" | "key") => Promise.reject({ field } satisfies AddError);
      if (n.management_url.includes("wrong")) return fail("server");
      if (n.setup_key?.includes("wrong")) return fail("key");
      const added = { ...network(snap.overview.networks.length % NAMES.length), ...n, id: `x${Date.now()}`, state: "needs_login" as const, login_url: "https://login.example/device" };
      update({ overview: { ...snap.overview, networks: [...snap.overview.networks, added] } });
      return { id: added.id, browser: true };
    },
    importProfiles: nothing,
    connect: async (id, off = []) => {
      patch((n) => off.includes(n.id), { state: "off", wanted: false });
      update({ overview: { ...snap.overview, kept_off: [] } });
      connect((n) => n.id === id);
      return false;
    },
    cancelLogin: async (id) => patch((n) => n.id === id, { state: "off", wanted: false, login_url: null }),
    removeNetwork: async (id) => update({ overview: { ...snap.overview, networks: snap.overview.networks.filter((n) => n.id !== id) } }),
    copyAddress: nothing,
    copyDetails: nothing,
    setUp: () => admin({ helper: "ready", services: snap.services.map((s) => ({ ...s, choice: s.own ? "installed" : "managed", version: s.latest })) }),
    useService: (_, choice) => admin({ services: snap.services.map((s) => ({ ...s, choice, version: choice === "off" ? null : choice === "installed" ? s.own!.version : s.latest })) }),
    updateService: () => admin({ services: snap.services.map((s) => ({ ...s, version: s.latest })) }),
    restartHelper: () => admin({ helper: "ready" }),
    openConsole: nothing,
    setSettings: async (settings) => update({ settings }),
    setLaunchAtLogin: async (on) => update({ launch_at_login: on }),
    openMain: nothing,
    onAdd: async () => () => {},
    quit: nothing,
    resizeTray: nothing,
    ready: nothing,
    windowAction: nothing,
  };
}
