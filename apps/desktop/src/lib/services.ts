import type { Platform } from "./layout";
import type { Service, Snapshot } from "./types";

/** Where a copy comes from. Always shown next to its name. */
export type Source = "official" | "own" | "managed";

export const SOURCES: Record<Source, string> = { official: "Official NetBird", own: "Installed by you", managed: "Managed by ZeroHub" };

export const NAMES = { netbird: "NetBird" } as const;

export const device = (platform: Platform) => (platform === "macos" ? "this Mac" : "this PC");

/** The copy the interface talks about: the one in use, else the user's own. Undefined if there is none. */
export function source(s: Service): Source | undefined {
  if (s.choice === "managed" && s.version) return "managed";
  if (!s.own) return undefined;
  return s.own.official ? "official" : "own";
}

export function older(version: string, than: string): boolean {
  const [a, b] = [version, than].map((v) => v.split(".").map(Number)) as [number[], number[]];
  // A build without a number cannot be compared.
  if (a.some(Number.isNaN)) return false;
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    if ((a[i] ?? 0) !== (b[i] ?? 0)) return (a[i] ?? 0) < (b[i] ?? 0);
  }
  return false;
}

/** The note about a newer version of the user's own copy. */
export const newer = (s: Service) =>
  s.own && older(s.own.version, s.latest) ? `NetBird ${s.latest} is available. Update it from NetBird when you’re ready.` : undefined;

export const canUpdate = (s: Service) => source(s) === "managed" && older(s.version!, s.latest);

/** What the first setup will do, mirrors `plan` in services.rs. */
export const usesOwn = (s: Service) => s.own?.usable === true && s.choice !== "managed";

/** Something ZeroHub cannot work without is not there. A helper that only stopped is. */
export const needsSetup = (s: Snapshot) =>
  s.helper === "missing" || s.helper === "outdated" ||
  (s.helper === "ready" && s.services.some((v) => v.choice !== "off" && v.version === null));

export function profiles(names: string[]): { title: string; body: string } {
  const list = new Intl.ListFormat("en").format(names);
  return names.length === 1
    ? { title: `1 profile: ${list}`, body: "Import it to run it next to your other networks. ZeroHub then runs it in place of the NetBird app, so turn it off there first." }
    : { title: `${names.length} profiles: ${list}`, body: `Import them to run ${names.length === 2 ? "both" : "all of them"} at once. ZeroHub then runs them in place of the NetBird app, so turn them off there first.` };
}
