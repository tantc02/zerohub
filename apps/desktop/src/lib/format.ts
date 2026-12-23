import type { Network, Peer, Route } from "./types";

export function rate(bytesPerSecond: number): string {
  if (bytesPerSecond < 1000) return `${Math.round(bytesPerSecond)} B/s`;
  for (const [unit, size] of [["KB", 1e3], ["MB", 1e6], ["GB", 1e9]] as const) {
    const value = bytesPerSecond / size;
    if (value < 999.5 || unit === "GB") return `${value < 9.95 ? value.toFixed(1) : Math.round(value)} ${unit}/s`;
  }
  return "";
}

export function status(n: Pick<Network, "state" | "problem">): string {
  switch (n.state) {
    case "connected": return "Connected";
    case "connecting": return "Connecting…";
    case "needs_login": return "Sign-in expired";
    case "error": return n.problem === "stopped" ? "Service stopped" : "Can’t connect";
    case "off": return "Off";
  }
}

/** The line below the name: the server, or what is wrong with it. */
export function subline(n: Network): string {
  if (n.state !== "error") return n.managed ? host(n.management_url) : "In the NetBird app";
  if (n.problem === "unreachable") return "Server didn’t answer";
  return n.problem === "stopped" ? "Service stopped" : (n.error ?? "Can’t connect");
}

export function host(url: string): string {
  try {
    const { host } = new URL(url);
    return host === "api.netbird.io" ? "NetBird Cloud" : host;
  } catch {
    return url;
  }
}

/** The address without the prefix length. */
export const ip = (address: string | null) => address?.split("/")[0] ?? "–";

/** NetBird reports a peer that is switched off as idle too, so only a tunnel counts. */
export const online = (p: Peer) => p.link === "direct" || p.link === "relayed";

export const peerCount = (n: Network) => `${n.peers.filter(online).length} of ${n.peers.length}`;

export function connection(p: Peer, now = Date.now()): string {
  switch (p.link) {
    case "direct": return "Direct";
    case "relayed": return "Relayed";
    case "connecting": return "Connecting…";
    case "idle": return "Idle";
    case "offline": {
      const days = p.since ? Math.floor((now / 1000 - p.since) / 86400) : 0;
      return days >= 1 ? `Offline for ${days} ${days === 1 ? "day" : "days"}` : "Offline";
    }
  }
}

export const isExit = (r: Route) => r.range === "0.0.0.0/0" || r.range === "::/0";

export const destination = (r: Route) => r.range ?? r.domains.join(", ");

export function time(at: number): string {
  return new Date(at).toLocaleTimeString("en-GB");
}
