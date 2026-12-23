import type { Change, Choice, NewNetwork, Outcome, Service, Settings, Snapshot } from "./types";

export interface Backend {
  label: "main" | "tray";
  snapshot(): Promise<Snapshot>;
  subscribe(listener: (s: Snapshot) => void): Promise<() => void>;
  change(change: Change): Promise<void>;
  /** `browser`: the login goes on in the browser. Rejects with an `AddError`. */
  addNetwork(network: NewNetwork): Promise<{ id: string; browser: boolean }>;
  importProfiles(): Promise<void>;
  /** Connects. True if the network asked for a login and the browser was opened. */
  /** `off`: the networks the user agreed to turn off for it. */
  connect(id: string, off?: string[]): Promise<boolean>;
  /** Gives up a login. `forget` also removes the network that was just added. */
  cancelLogin(id: string, forget: boolean): Promise<void>;
  removeNetwork(id: string): Promise<void>;
  copyAddress(id: string): Promise<void>;
  copyDetails(id: string): Promise<void>;
  /** The first setup: the helper, and a client if one is missing. */
  setUp(): Promise<Outcome>;
  /** Changes what runs the networks of a kind, and restarts them. */
  useService(provider: Service["provider"], choice: Choice): Promise<Outcome>;
  updateService(): Promise<Outcome>;
  restartHelper(): Promise<Outcome>;
  openConsole(id: string): Promise<void>;
  setSettings(settings: Settings): Promise<void>;
  setLaunchAtLogin(on: boolean): Promise<void>;
  /** `add`: also asks the main window for its Add dialog. */
  openMain(add?: boolean): Promise<void>;
  /** The tray panel asked for the Add dialog. */
  onAdd(listener: () => void): Promise<() => void>;
  quit(): Promise<void>;
  resizeTray(height: number): Promise<void>;
  ready(): Promise<void>;
  windowAction(action: "minimize" | "toggleMaximize" | "close"): Promise<void>;
}

async function tauri(): Promise<Backend> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  const window = getCurrentWindow();
  return {
    label: window.label === "tray" ? "tray" : "main",
    snapshot: () => invoke("snapshot"),
    subscribe: (listener) => listen<Snapshot>("snapshot", (e) => listener(e.payload)),
    change: (change) => invoke("change", { change }),
    addNetwork: (network) => invoke("add_network", { network }),
    importProfiles: () => invoke("import_profiles"),
    connect: (id, off = []) => invoke("connect", { id, off }),
    cancelLogin: (id, forget) => invoke("cancel_login", { id, forget }),
    removeNetwork: (id) => invoke("remove_network", { id }),
    copyAddress: (id) => invoke("copy_address", { id }),
    copyDetails: (id) => invoke("copy_details", { id }),
    setUp: () => invoke("set_up"),
    useService: (provider, choice) => invoke("use_service", { provider, choice }),
    updateService: () => invoke("update_service"),
    restartHelper: () => invoke("restart_helper"),
    openConsole: (id) => invoke("open_console", { id }),
    setSettings: (settings) => invoke("set_settings", { settings }),
    setLaunchAtLogin: (on) => invoke("set_launch_at_login", { on }),
    openMain: (add = false) => invoke("open_main", { add }),
    onAdd: (listener) => listen("add", listener),
    quit: () => invoke("quit"),
    resizeTray: (height) => invoke("resize_tray", { height }),
    ready: () => window.show(),
    windowAction: (action) => window[action](),
  };
}

export async function backend(): Promise<Backend> {
  // `pnpm dev` in a plain browser shows the interface with made-up data.
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    return (await import("../dev/mock")).mock();
  }
  return tauri();
}
