import { device } from "./services";
import type { Platform } from "./layout";
import type { Network, Snapshot } from "./types";

/** The words for a list that has nothing in it. */
export interface Words {
  title: string;
  body: string;
}

/** Whether the list of networks is really known. An empty one can also mean that the helper is silent. */
export const known = (s: Snapshot) => s.helper === "ready" || s.helper === "missing";

/** Why a network that is not connected has no peers or resources to show. */
function away(n: Network, usable: boolean, what: "peers" | "resources"): (Words & { turnOn?: boolean }) | undefined {
  const What = what === "peers" ? "Peers" : "Resources";
  if (n.state === "connected") return undefined;
  if (n.state === "connecting") return { title: "Connecting…", body: `${What} show up here in a moment.` };
  if (n.state !== "off" || !usable) return { title: "Not connected", body: `${What} show up here once this network connects.` };
  return { title: "This network is off", body: `Turn it on to see its ${what}.`, turnOn: true };
}

/** What stands in for the peers. Undefined if there are peers to show. `usable`: it could be turned on. */
export function noPeers(n: Network, usable: boolean) {
  const words = away(n, usable, "peers");
  if (words || n.peers.length > 0) return words;
  return { title: "No peers yet", body: `You’re the first device in ${n.name}. Others show up here when they join.` };
}

export function noResources(n: Network, count: number, usable: boolean) {
  if (count > 0) return undefined;
  return away(n, usable, "resources") ?? {
    title: "No resources",
    body: "This network doesn’t share any subnets or addresses with you. If you expected some, ask its admin.",
  };
}

export const noEvents = (from?: string): Words => ({
  title: from ? `Nothing from ${from} today` : "Nothing happened today",
  body: "Connections, sign-ins and route changes show up here.",
});

export const usualDns = (platform: Platform) => `${device(platform).replace("this", "Your")}’s usual DNS`;

/** The words for no networks at all: before the first one, or after the last one. */
export const noNetworks = (before: boolean) =>
  before
    ? {
        subtitle: "No networks", side: "None", tray: "No networks left", routes: "No routes", activity: "No activity",
        title: "No networks left", body: "ZeroHub isn’t carrying any traffic. Add a network when you need one again.",
      }
    : {
        subtitle: "No networks yet", side: "None yet", tray: "No networks yet", routes: "No routes yet", activity: "No activity yet",
        title: "Add your first network", body: "Bring your zero trust networks into one place and run several at once, each on its own interface.",
      };

// Both windows share this storage. It only picks between two texts, so it is no setting.
const KEY = "had-networks";
export const hadNetworks = () => localStorage.getItem(KEY) !== null;
export const rememberNetworks = () => localStorage.setItem(KEY, "1");
