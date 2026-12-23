// Networks that use the same addresses can't be on together. The helper finds and enforces it;
// here is only what the interface says about it.
import type { KeptOff, Network, Overview } from "./types";

export interface Rival {
  network: Network;
  ranges: string[];
}

/** Has its addresses: on, on its way, or tried again after a failure. */
const holds = (n: Network) => n.wanted && n.state !== "needs_login";

/** The networks that turn off if this one is turned on. */
export function rivals({ clashes, networks }: Overview, n: Network): Rival[] {
  // Whether a sign-in succeeds is open, so nothing turns off for it.
  if (holds(n) || n.state === "needs_login") return [];
  return clashes.filter((c) => c.networks.includes(n.id)).flatMap((c) => {
    const network = networks.find((o) => o.id !== n.id && c.networks.includes(o.id));
    return network && holds(network) ? [{ network, ranges: c.ranges }] : [];
  });
}

export function list(names: string[]): string {
  if (names.length > 3) return `${names.length} networks`;
  return names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : (names[0] ?? "");
}

export const all = (rivals: Rival[]) => rivals.map((r) => r.network.name).join(", ");

/** For a line with little room. Undefined if nothing is in the way of the network. */
export function held(rivals: Rival[]): string | undefined {
  if (rivals.length === 0) return undefined;
  return `Can’t run with ${rivals.length > 1 ? `${rivals.length} networks` : rivals[0]!.network.name}`;
}

export function question(rivals: Rival[]): string {
  return rivals.length > 1
    ? `It uses the same addresses as ${rivals.length} networks that are on, so they can’t be on together. These turn off:`
    : `It uses the same addresses as ${rivals[0]?.network.name}, so they can’t be on together. This turns off:`;
}

export interface News {
  title: string;
  body: string;
  /** The networks it is about. */
  ids: string[];
  /** The network to offer a switch to. */
  switchTo?: string;
}

/** What the user should hear about networks that are off because of others. */
export function news({ kept_off, networks, clashes }: Overview): News | undefined {
  const find = (id: string) => networks.find((n) => n.id === id);
  const off = kept_off.filter((k) => find(k.network)?.wanted === false);
  const names = (ids: string[]) => list(ids.map((id) => find(id)?.name ?? id));
  const found = off.find((k) => k.turned_off);
  if (found) {
    const ranges = clashes.find((c) => c.networks.includes(found.network) && c.networks.includes(found.by[0]!))?.ranges;
    return {
      title: `${names([found.network])} was turned off`,
      body: `It uses the same addresses as ${names(found.by)}${ranges ? ` (${ranges.join(", ")})` : ""}, so they can’t be on together.`,
      ids: [found.network], switchTo: found.network,
    };
  }
  if (off.length === 0) return undefined;
  const ids = off.map((k: KeptOff) => k.network);
  return { title: `${names(ids)} stayed off`, body: "Same addresses as a network that’s on, so they can’t be on together.", ids };
}
