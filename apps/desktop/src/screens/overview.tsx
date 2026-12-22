import { useCallback, useLayoutEffect, useRef, useState } from "react";
import { ip, peerCount, rate, subline } from "../lib/format";
import { HUES } from "../lib/hues";
import { BEAMS_WIDTH, beamCenter, beamPath, DEVICE_HEIGHT, HEAD_HEIGHT, type Layout, minListHeight, type Scroll } from "../lib/layout";
import type { Network } from "../lib/types";
import { useApp } from "../ui/app";
import { Button, Dot, NetworkControl } from "../ui/controls";
import { DeviceIcon, OverlapIcon } from "../ui/icons";
import { NetworkMenu } from "../ui/menu";

function Beam({ network: n, path, dense }: { network: Network; path: string; dense: boolean }) {
  const on = n.state === "connected";
  const off = n.state === "off";
  return (
    <>
      <path
        d={path} stroke={off ? "var(--line2)" : HUES[n.hue]} strokeWidth={on ? (dense ? 3 : 5) : 1.5}
        strokeDasharray={on || off ? undefined : "2 6"}
      />
      {on && <path className="flow" d={path} stroke="var(--spark)" strokeWidth="1.6" strokeDasharray="10 50" />}
    </>
  );
}

export function Overview({ layout: l, networks, open, review }: {
  layout: Layout;
  networks: Network[];
  open: (id: string) => void;
  review: () => void;
}) {
  const { api, snap, run, signIn } = useApp();
  const list = useRef<HTMLDivElement>(null);
  const [scroll, setScroll] = useState<Scroll>({ top: 0, view: 0, full: 0 });
  const measure = useCallback(() => {
    const el = list.current;
    if (!el) return;
    const next = { top: el.scrollTop, view: el.clientHeight, full: el.scrollHeight };
    setScroll((old) => (old.top === next.top && old.view === next.view && old.full === next.full ? old : next));
  }, []);
  useLayoutEffect(measure);
  useLayoutEffect(() => {
    const watch = new ResizeObserver(measure);
    if (list.current) watch.observe(list.current);
    return () => watch.disconnect();
  }, [measure]);

  const over = scroll.full - scroll.view > 2;
  const more = over && scroll.top < scroll.full - scroll.view - 2;
  const center = beamCenter(networks.length, l.rowHeight, scroll);
  const overlap = snap.overview.overlaps[0];
  const name = (id: string) => snap.overview.networks.find((n) => n.id === id)?.name ?? id;
  const loser = overlap?.networks.find((id) => id !== overlap.winner);
  const refract = snap.settings.refraction && snap.platform === "windows";
  const two = !l.dense;

  return (
    <>
      <div ref={list} className={`nets ${over ? "over" : ""} ${more ? "fade" : ""}`} onScroll={measure}>
        <div style={{ position: "relative", display: "flex", alignItems: "flex-start", minHeight: minListHeight(l) }}>
          {l.beams && (
            <div className="beams">
              <svg aria-hidden width={BEAMS_WIDTH} height={l.rowHeight * networks.length} fill="none" strokeLinecap="round">
                {networks.map((n, i) => (
                  <Beam key={n.id} network={n} dense={l.dense} path={beamPath(i, networks.length, l.rowHeight, l.dense, center)} />
                ))}
              </svg>
              <div className={`prism lens ${refract ? "refract" : ""}`} style={{ top: HEAD_HEIGHT + center - DEVICE_HEIGHT / 2, height: DEVICE_HEIGHT }}>
                <DeviceIcon label={snap.platform === "macos" ? "This Mac" : "This PC"} />
              </div>
            </div>
          )}
          <table className="table" style={{ flex: 1, minWidth: 0, width: 0 }}>
            <thead>
              <tr>
                <th scope="col" style={{ width: l.columns.network }}>Network</th>
                {l.showAddress && <th scope="col" style={{ width: l.columns.device }}>This device</th>}
                {l.showPeers && <th scope="col" style={{ width: l.columns.peers }}>Peers</th>}
                <th scope="col" style={{ width: l.columns.traffic }}>Traffic</th>
                <th scope="col" style={{ width: l.columns.control }} aria-label="Connection" />
              </tr>
            </thead>
            <tbody>
              {networks.map((n) => {
                const on = n.state === "connected";
                return (
                  <NetworkMenu key={n.id} network={n}>
                    <tr>
                      <th scope="row" style={{ height: l.rowHeight }}>
                        <button type="button" onClick={() => open(n.id)} style={{ textAlign: "left", display: "block", maxWidth: "100%" }}>
                          <span className="row" style={{ gap: 9, fontWeight: 600 }}>
                            {!l.beams && <Dot hue={n.hue} state={n.state} />}
                            <span className="clip">{n.name}</span>
                          </span>
                          {two && <span className={`small clip ${n.state === "error" ? "bad" : "dim"}`} style={{ display: "block", fontWeight: 400 }}>{subline(n)}</span>}
                        </button>
                      </th>
                      {l.showAddress && (
                        <td>
                          <div>{ip(on ? n.address : null)}</div>
                          {two && <div className="small faint">{n.interface}</div>}
                        </td>
                      )}
                      {l.showPeers && <td>{on ? peerCount(n) : "–"}</td>}
                      <td>
                        <div style={{ display: "flex", flexDirection: two ? "column" : "row", columnGap: 10, alignItems: "baseline", whiteSpace: "nowrap" }}>
                          <span>{on ? `↓ ${rate(n.rx_rate)}` : "–"}</span>
                          {on && <span className="small faint">↑ {rate(n.tx_rate)}</span>}
                        </div>
                      </td>
                      <td>
                        <div style={{ display: "flex", justifyContent: "flex-end" }}>
                          <NetworkControl
                            network={n} onConnect={() => signIn(n.id)}
                            onDisconnect={() => run(api.change({ cmd: "disconnect", id: n.id }))}
                          />
                        </div>
                      </td>
                    </tr>
                  </NetworkMenu>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>
      {overlap && loser && (
        <div className="card overlap">
          <OverlapIcon />
          <div className="grow">
            <div style={{ fontWeight: 600 }}>Two networks both offer {overlap.range}</div>
            {l.showCardText && (
              <div className="dim">
                Traffic for that range goes to {name(overlap.winner)}. {name(loser)} can’t receive it until you switch.
              </div>
            )}
          </div>
          <Button onClick={review}>Review route</Button>
        </div>
      )}
    </>
  );
}
