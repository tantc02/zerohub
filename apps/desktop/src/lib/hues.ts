import type { Hue, Network } from "./types";

/** The first six are offered for new networks, the rest only once those are taken. */
export const HUES: Record<Hue, string> = {
  blue: "#0090ff",
  orange: "#f76b15",
  teal: "#12a594",
  pink: "#d6409f",
  purple: "#8e4ec6",
  gray: "var(--gray)",
  green: "#30a46c",
  indigo: "#3e63dd",
  cyan: "#00a2c7",
  red: "#e5484d",
  amber: "#d9920a",
  crimson: "#e93d82",
  violet: "#6e56cf",
  brown: "#ad7f58",
  grass: "#6f9a1f",
};

const ORDER = Object.keys(HUES) as Hue[];
const FIRST = 6;

/** Colors to choose from: free ones first, always six. */
export function offeredHues(networks: Pick<Network, "hue">[]): Hue[] {
  const used = new Set(networks.map((n) => n.hue));
  const base = ORDER.slice(0, FIRST);
  if (base.some((h) => !used.has(h))) return base;
  const free = ORDER.filter((h) => !used.has(h));
  return [...free, ...ORDER.filter((h) => used.has(h))].slice(0, FIRST);
}

export function firstFreeHue(networks: Pick<Network, "hue">[]): Hue {
  const offered = offeredHues(networks);
  return offered.find((h) => networks.every((n) => n.hue !== h)) ?? offered[0]!;
}
