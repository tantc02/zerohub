import { describe, expect, it } from "vitest";
import { connection, host, rate } from "./format";
import { firstFreeHue, offeredHues } from "./hues";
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
