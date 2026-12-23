import { createContext, use, useEffect, useState, type ReactNode } from "react";
import type { Backend } from "../lib/api";
import type { Snapshot } from "../lib/types";

interface App {
  api: Backend;
  snap: Snapshot;
  /** Runs a command and keeps a failure from getting lost. */
  run: (work: Promise<unknown>) => void;
  /** The helper does not run: nothing that needs it can be used. */
  halted: boolean;
  /** Connects, asks first if others have to turn off, and opens the login if the network needs one. */
  signIn: (id: string) => void;
  rename: (id: string) => void;
  remove: (id: string) => void;
}

const Context = createContext<App | null>(null);
export const AppProvider = Context.Provider;

export function useApp(): App {
  const app = use(Context);
  if (!app) throw new Error("outside of AppProvider");
  return app;
}

export function useSnapshot(api: Backend): Snapshot | null {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  useEffect(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    void api.subscribe(setSnap).then((s) => (gone ? s() : (stop = s)));
    void api.snapshot().then((s) => !gone && setSnap(s));
    return () => {
      gone = true;
      stop?.();
    };
  }, [api]);
  return snap;
}

function useDark(theme: Snapshot["settings"]["theme"]): boolean {
  const [system, setSystem] = useState(() => matchMedia("(prefers-color-scheme: dark)").matches);
  useEffect(() => {
    const query = matchMedia("(prefers-color-scheme: dark)");
    const update = () => setSystem(query.matches);
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, []);
  return theme === "system" ? system : theme === "dark";
}

/** Puts platform, theme and material on the root element, where styles.css picks them up. */
export function Themed({ snap, children }: { snap: Snapshot; children: ReactNode }) {
  const { settings, platform, reduce_transparency } = snap;
  const dark = useDark(settings.theme);
  const material = reduce_transparency ? "solid" : settings.material;
  useEffect(() => {
    // On the root element because menus and dialogs are rendered outside of the app's own tree.
    const root = document.documentElement;
    Object.assign(root.dataset, { platform, theme: dark ? "dark" : "light", material });
    root.classList.add("app");
  }, [platform, dark, material]);
  return children;
}

export function useWindowSize() {
  const [size, setSize] = useState({ width: innerWidth, height: innerHeight });
  useEffect(() => {
    const update = () => setSize({ width: innerWidth, height: innerHeight });
    addEventListener("resize", update);
    return () => removeEventListener("resize", update);
  }, []);
  return size;
}
