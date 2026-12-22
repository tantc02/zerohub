// Breakpoints and beam geometry. All numbers come from the design source.

export type Platform = "macos" | "windows";

export interface Layout {
  rail: boolean;
  sideWidth: number;
  beams: boolean;
  showAddress: boolean;
  showPeers: boolean;
  showAll: boolean;
  showCardText: boolean;
  dense: boolean;
  rowHeight: number;
  columns: { network: string; device: string; peers: string; traffic: string; control: string };
}

export const BEAMS_WIDTH = 204;
export const HEAD_HEIGHT = 30;

export function layout(
  platform: Platform,
  width: number,
  height: number,
  count: number,
  density: "comfortable" | "compact",
): Layout {
  const mac = platform === "macos";
  const rail = width < 760;
  const sideWidth = rail ? 78 : 252;
  const content = width - sideWidth - (mac ? 56 : 48);
  const beams = content >= 740;
  const table = content - (beams ? BEAMS_WIDTH : 0);
  const showAddress = table >= 500;
  const showPeers = table >= 590;
  const dense = count > 8;
  const pick = (none: string, noPeers: string, full: string) => (!showAddress ? none : !showPeers ? noPeers : full);
  return {
    rail,
    sideWidth,
    beams,
    showAddress,
    showPeers,
    showAll: width >= 540,
    showCardText: width >= 900 && height >= 600,
    dense,
    rowHeight: dense ? (mac ? 36 : 34) : density === "compact" ? 58 : 86,
    columns: {
      network: pick("42%", "34%", dense ? "27%" : "35%"),
      device: dense ? "18%" : "21%",
      peers: dense ? "15%" : "13%",
      traffic: pick("38%", "32%", dense ? "27%" : "18%"),
      control: pick("20%", "16%", "13%"),
    },
  };
}

export interface Scroll {
  top: number;
  view: number;
  full: number;
}

/** The height of the picture of the device. */
export const DEVICE_HEIGHT = 148;

/**
 * The least height of the list. Without it the device would stick out below a single row, make the
 * list scroll, move because of that, no longer stick out, and so on. Leaves room for its shadow.
 */
export const minListHeight = (l: Pick<Layout, "beams">) => (l.beams ? DEVICE_HEIGHT + 40 : 0);

/** Where the device sits, so that it stays in view while a long list scrolls. */
export function beamCenter(count: number, rowHeight: number, scroll: Scroll): number {
  const height = rowHeight * count;
  if (scroll.full - scroll.view <= 2) return height / 2;
  return Math.min(scroll.top + (scroll.view - HEAD_HEIGHT) / 2, height - 78);
}

export function beamPath(index: number, count: number, rowHeight: number, dense: boolean, center: number): string {
  const y = rowHeight * index + rowHeight / 2;
  const from = center + (index - (count - 1) / 2) * (dense ? 8 : 17);
  return `M22 ${from}C120 ${from} 104 ${y} 204 ${y}`;
}
