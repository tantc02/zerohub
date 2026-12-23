import { describe, expect, it } from "vitest";
import { held, list, news, question, rivals } from "./clash";
import { connection, host, rate } from "./format";
import { firstFreeHue, offeredHues } from "./hues";
import { canUpdate, newer, older, source } from "./services";
import { noPeers, noResources, usualDns } from "./nodata";
import type { KeptOff, Network, Overview, Service } from "./types";
import { beamCenter, beamPath, DEVICE_HEIGHT, HEAD_HEIGHT, layout, minListHeight } from "./layout";

describe("layout", () => {
  it("follows the breakpoints", () => {
    const full = layout("macos", 1160, 760, 5, "comfortable");
    expect(full).toMatchObject({ rail: false, sideWidth: 252, beams: true, showPeers: true, rowHeight: 86 });
    expect(layout("macos", 759, 620, 5, "comfortable").rail).toBe(true);
    expect(layout("macos", 1047, 620, 5, "comfortable").beams).toBe(false);
    expect(layout("macos", 1048, 620, 5, "comfortable").beams).toBe(true);
    expect(layout("windows", 1040, 620, 5, "comfortable").beams).toBe(true);
    const min = layout("windows", 480, 420, 5, "comfortable");
    expect(min).toMatchObject({ showAddress: false, showPeers: false, showAll: false });
  });

  it("gets dense above eight networks, whatever the density", () => {
    expect(layout("macos", 1160, 760, 8, "compact")).toMatchObject({ dense: false, rowHeight: 58 });
    expect(layout("macos", 1160, 760, 9, "comfortable")).toMatchObject({ dense: true, rowHeight: 36 });
    expect(layout("windows", 1160, 760, 9, "comfortable").rowHeight).toBe(34);
  });

  it("keeps the device in view while scrolling", () => {
    // The device never makes the list longer, or its place and the scroll range would chase each other.
    for (const count of [1, 2, 3, 5, 15]) {
      for (const height of [420, 600, 760]) {
        const l = layout("macos", 1160, height, count, "comfortable");
        const full = Math.max(HEAD_HEIGHT + count * l.rowHeight, minListHeight(l));
        const view = Math.min(full, height - 174);
        const bottom = HEAD_HEIGHT + beamCenter(count, l.rowHeight, { top: full - view, view, full }) + DEVICE_HEIGHT / 2;
        expect(bottom).toBeLessThanOrEqual(full);
      }
    }
    expect(beamCenter(5, 86, { top: 0, view: 460, full: 460 })).toBe(215);
    expect(beamCenter(15, 36, { top: 100, view: 330, full: 570 })).toBe(250);
    expect(beamCenter(15, 36, { top: 540, view: 330, full: 570 })).toBe(462);
    expect(beamPath(2, 5, 86, false, 215)).toBe("M22 215C120 215 104 215 204 215");
  });
});

describe("format", () => {
  it("rates", () => {
    expect([0, 999, 1000, 860_000, 4_200_000, 999_600, 2e9].map(rate)).toEqual([
      "0 B/s", "999 B/s", "1.0 KB/s", "860 KB/s", "4.2 MB/s", "1.0 MB/s", "2.0 GB/s",
    ]);
  });
  it("hosts and connections", () => {
    expect(host("https://api.netbird.io")).toBe("NetBird Cloud");
    expect(host("https://vpn.example.com:8443")).toBe("vpn.example.com:8443");
    const peer = { name: "a", ip: "", link: "offline", latency_ms: null, since: 0, rx_bytes: 0, tx_bytes: 0 } as const;
    expect(connection({ ...peer, since: 1000 }, (1000 + 3 * 86400) * 1000)).toBe("Offline for 3 days");
    expect(connection({ ...peer, since: null })).toBe("Offline");
  });
});

describe("hues", () => {
  it("offers unused colors", () => {
    expect(firstFreeHue([])).toBe("blue");
    expect(firstFreeHue([{ hue: "blue" }, { hue: "teal" }])).toBe("orange");
    const six = offeredHues([]).map((hue) => ({ hue }));
    expect(offeredHues(six)[0]).toBe("green");
    expect(offeredHues(six)).toHaveLength(6);
  });
});

describe("services", () => {
  const own = { official: true, version: "0.84.1", location: "/x", usable: true };
  const service: Service = { provider: "netbird", choice: "installed", version: "0.84.1", capacity: 2, own, latest: "0.85.2", managed_location: "/y" };

  it("compares versions by number", () => {
    expect(older("0.9.9", "0.10.0")).toBe(true);
    expect(older("0.85.2", "0.85.2")).toBe(false);
    expect(older("1.0", "0.85.2")).toBe(false);
    expect(older("development", "0.85.2")).toBe(false);
  });

  it("names the source of the copy in use", () => {
    expect(source(service)).toBe("official");
    expect(source({ ...service, own: { ...own, official: false } })).toBe("own");
    expect(source({ ...service, choice: "managed" })).toBe("managed");
    expect(source({ ...service, choice: "off", version: null })).toBe("official");
    expect(source({ ...service, choice: "off", version: null, own: null })).toBeUndefined();
  });

  it("only a managed copy is updated by ZeroHub", () => {
    expect(canUpdate(service)).toBe(false);
    expect(newer(service)).toContain("0.85.2");
    expect(canUpdate({ ...service, choice: "managed" })).toBe(true);
  });
});

describe("no data", () => {
  const peer = { name: "a", ip: "100.64.0.2", link: "direct", latency_ms: 1, since: null, rx_bytes: 0, tx_bytes: 0 } as const;
  const net = (state: Network["state"], peers: Network["peers"] = [peer]) => ({ name: "Depot", state, peers }) as Network;

  it("shows peers only while connected", () => {
    expect(noPeers(net("connected"), true)).toBeUndefined();
    expect(noPeers(net("connected", []), true)?.title).toBe("No peers yet");
    expect(noPeers(net("connecting"), true)?.title).toBe("Connecting…");
    expect(noPeers(net("needs_login"), true)?.title).toBe("Not connected");
    expect(noPeers(net("error"), true)?.title).toBe("Not connected");
    expect(noPeers(net("off"), true)).toMatchObject({ title: "This network is off", turnOn: true });
    expect(noPeers(net("off"), false)?.title).toBe("Not connected");
  });

  it("does not say that a network shares nothing before it is connected", () => {
    expect(noResources(net("connected"), 0, true)?.title).toBe("No resources");
    expect(noResources(net("off"), 0, true)?.title).toBe("This network is off");
    expect(noResources(net("off"), 2, true)).toBeUndefined();
  });

  it("names the device", () => {
    expect(usualDns("macos")).toBe("Your Mac’s usual DNS");
    expect(usualDns("windows")).toBe("Your PC’s usual DNS");
  });
});

describe("networks with the same addresses", () => {
  const net = (id: string, state: Network["state"], wanted = state !== "off") => ({ id, name: id.toUpperCase(), state, wanted }) as Network;
  const overview = (networks: Network[], kept_off: KeptOff[] = []) => ({
    networks, kept_off,
    clashes: [{ networks: ["a", "c"], ranges: ["10.8.0.0/24"] }, { networks: ["b", "c"], ranges: ["10.9.0.0/24"] }],
  }) as unknown as Overview;
  const c = net("c", "off");

  it("asks only about networks that have their addresses", () => {
    const names = (...n: Network[]) => rivals(overview([...n, c]), c).map((r) => r.network.id);
    expect(names(net("a", "connected"), net("b", "error"))).toEqual(["a", "b"]);
    expect(names(net("a", "off"), net("b", "needs_login"))).toEqual([]);
    expect(rivals(overview([net("a", "connected"), c]), net("c", "needs_login"))).toEqual([]);
    expect(rivals(overview([net("a", "connected"), c]), net("c", "connecting"))).toEqual([]);
  });

  it("names them", () => {
    const one = rivals(overview([net("a", "connected"), c]), c);
    const two = rivals(overview([net("a", "connected"), net("b", "connected"), c]), c);
    expect([held([]), held(one), held(two)]).toEqual([undefined, "Can’t run with A", "Can’t run with 2 networks"]);
    expect(question(two)).toContain("These turn off:");
    expect([list(["A"]), list(["A", "B", "C"]), list(["A", "B", "C", "D"])]).toEqual(["A", "A, B and C", "4 networks"]);
  });

  it("tells about a network until it is on again", () => {
    const found = { network: "c", by: ["a"], turned_off: true };
    expect(news(overview([net("a", "connected"), c], [found]))).toMatchObject({
      title: "C was turned off", body: "It uses the same addresses as A (10.8.0.0/24), so they can’t be on together.", switchTo: "c",
    });
    expect(news(overview([net("a", "off"), net("c", "connected")], [found]))).toBeUndefined();
    expect(news(overview([net("a", "connected"), c], [{ ...found, turned_off: false }]))?.title).toBe("C stayed off");
  });
});
