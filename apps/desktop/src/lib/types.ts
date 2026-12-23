// Mirrors crates/zerohub-core/src/model.rs and src-tauri/src/{state,settings}.rs.

export type Hue =
  | "blue" | "orange" | "teal" | "pink" | "purple" | "gray" | "green" | "indigo"
  | "cyan" | "red" | "amber" | "crimson" | "violet" | "brown" | "grass";

export type State = "off" | "connecting" | "needs_login" | "connected" | "error";

export interface Options {
  auto_connect: boolean;
  accept_routes: boolean;
  use_dns: boolean;
  allow_ssh: boolean;
  block_inbound: boolean;
  quantum_resistant: boolean;
}

export interface Peer {
  name: string;
  ip: string;
  link: "direct" | "relayed" | "connecting" | "idle" | "offline";
  latency_ms: number | null;
  /** Unix time of the last change of `link`. */
  since: number | null;
  rx_bytes: number;
  tx_bytes: number;
}

export interface Route {
  id: string;
  range: string | null;
  domains: string[];
  via: string | null;
  selected: boolean;
  enabled: boolean;
}

export interface Network {
  id: string;
  provider: "netbird";
  name: string;
  management_url: string;
  hue: Hue;
  managed: boolean;
  wanted: boolean;
  options: Options;
  state: State;
  login_url: string | null;
  /** Set in the state "error" only. */
  problem: "unreachable" | "stopped" | "key_rejected" | "other" | null;
  error: string | null;
  address: string | null;
  fqdn: string | null;
  interface: string | null;
  wg_port: number | null;
  peers: Peer[];
  rx_rate: number;
  tx_rate: number;
  routes: Route[];
  dns: { domain: string; server: string }[];
  warnings: string[];
}

/** A range the networks go without, because the user's own client uses it. */
export interface Overlap {
  range: string;
  networks: string[];
}

/** Two networks that use the same addresses. */
export interface Clash {
  networks: [string, string];
  ranges: string[];
}

/** A network that is off because of others. */
export interface KeptOff {
  network: string;
  by: string[];
  /** It had connected before its addresses were known. Otherwise it was skipped. */
  turned_off: boolean;
}

export interface ExitChoice {
  network: string;
  route: string;
}

export interface Overview {
  helper_version: string;
  networks: Network[];
  overlaps: Overlap[];
  clashes: Clash[];
  kept_off: KeptOff[];
  exit: ExitChoice | null;
  events: { at: number; network: string; message: string }[];
  next: { interface: string; wg_port: number } | null;
}

export interface Settings {
  theme: "system" | "light" | "dark";
  material: "clear" | "regular" | "solid";
  density: "comfortable" | "compact";
  refraction: boolean;
  tray: boolean;
  notify: boolean;
}

/** Which copy of a client runs the networks of its kind. */
export type Choice = "installed" | "managed" | "off";

export interface Service {
  provider: Network["provider"];
  /** Null while the helper is silent. */
  choice: Choice | null;
  /** Of the copy that runs the networks. Null if it is missing. */
  version: string | null;
  /** How many networks it can run. */
  capacity: number;
  /** The copy the user installed. */
  own: { official: boolean; version: string; location: string; usable: boolean } | null;
  /** The version that comes with this app. */
  latest: string;
  managed_location: string;
}

export interface Snapshot {
  platform: "macos" | "windows";
  version: string;
  helper: "starting" | "ready" | "stopped" | "missing" | "outdated";
  services: Service[];
  overview: Overview;
  settings: Settings;
  launch_at_login: boolean;
  reduce_transparency: boolean;
  /** Names of profiles in the user's NetBird that are not in ZeroHub yet. */
  importable: string[];
}

/** Changes the web view may ask the helper for. Everything else has a command of its own. */
export type Change =
  | { cmd: "disconnect"; id: string }
  | { cmd: "rename"; id: string; name: string }
  | { cmd: "connect_all" }
  | { cmd: "disconnect_all" }
  | { cmd: "set_options"; id: string; options: Options }
  | { cmd: "set_route"; id: string; route: string; enabled: boolean }
  | { cmd: "set_exit"; exit: ExitChoice | null }
  | { cmd: "dismiss"; networks: string[] };

export interface NewNetwork {
  provider: Network["provider"];
  name: string;
  management_url: string;
  hue: Hue;
  setup_key: string | null;
}

/** Why a network was not added, by the field of the dialog it belongs to. */
export type AddError = { field: "server" } | { field: "key" } | { field: "other"; message: string };

/** What came of a step that needs an administrator. */
export type Outcome = "done" | "denied";
