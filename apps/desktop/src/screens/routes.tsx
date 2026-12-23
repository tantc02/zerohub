import { destination, isExit, status } from "../lib/format";
import { HUES } from "../lib/hues";
import { usualDns } from "../lib/nodata";
import type { ExitChoice, Network, Overlap } from "../lib/types";
import { useApp } from "../ui/app";
import { Dot, RadioList, Segments } from "../ui/controls";
import { Nothing } from "./empty";

const mix = (color: string, percent: number) => `color-mix(in srgb, ${color} ${percent}%, transparent)`;

function OverlapCard({ overlap, networks, picture }: { overlap: Overlap; networks: Network[]; picture: boolean }) {
  const { api, run } = useApp();
  const holders = overlap.networks.map((id) => networks.find((n) => n.id === id)).filter((n) => n !== undefined);
  const [a, b] = holders;
  if (!a || !b) return null;
  const winner = holders.find((n) => n.id === overlap.winner) ?? a;
  return (
    <section className="card" style={{ padding: 18, display: "flex", alignItems: "center", gap: 24 }}>
      {picture && (
        <svg aria-hidden width="150" height="84" viewBox="0 0 150 84" style={{ flex: "none" }}>
          <circle cx="54" cy="42" r="40" fill={mix(HUES[a.hue], 12)} stroke={HUES[a.hue]} strokeWidth={winner === a ? 2.5 : 1} />
          <circle cx="96" cy="42" r="40" fill={mix(HUES[b.hue], 14)} stroke={HUES[b.hue]} strokeWidth={winner === b ? 2.5 : 1} />
          <path d="M75 8a40 40 0 0 1 0 68a40 40 0 0 1 0-68Z" fill={HUES[winner.hue]} />
        </svg>
      )}
      <div className="grow">
        <h2 style={{ marginBottom: 2, fontSize: 15, fontWeight: 600 }}>{overlap.range} overlaps</h2>
        <p className="dim" style={{ marginBottom: overlap.can_choose ? 12 : 0, textWrap: "pretty" }}>
          {overlap.can_choose
            ? "Both networks advertise this range. Choose which one gets the traffic; the other keeps its remaining routes."
            : `Both networks advertise this range. The NetBird app on this device uses it, so ${winner.name} gets the traffic.`}
        </p>
        {overlap.can_choose && (
          <Segments
            tall label={`Send ${overlap.range} to`} value={winner.id} style={{ flexWrap: "wrap", maxWidth: "100%" }}
            options={holders.map((n) => ({ value: n.id, label: <><Dot tiny hue={n.hue} state />{n.name}</> }))}
            onChange={(id) => run(api.change({ cmd: "set_winner", range: overlap.range, id }))}
          />
        )}
      </div>
    </section>
  );
}

export function useExits() {
  const { api, snap, run } = useApp();
  const key = (e: ExitChoice) => JSON.stringify([e.network, e.route]);
  const choices = snap.overview.networks
    .filter((n) => n.managed && n.state === "connected")
    .flatMap((n) => n.routes.filter((r) => isExit(r) && r.enabled).map((r) => ({
      value: key({ network: n.id, route: r.id }), name: r.via ?? r.id, note: n.name,
    })));
  const chosen = snap.overview.exit && key(snap.overview.exit);
  return {
    choices,
    value: choices.some((c) => c.value === chosen) ? chosen! : "none",
    pick: (value: string) => {
      const [network, route] = value === "none" ? [] : (JSON.parse(value) as [string, string]);
      run(api.change({ cmd: "set_exit", exit: network && route ? { network, route } : null }));
    },
  };
}

export function Routes({ picture, overview }: { picture: boolean; overview: () => void }) {
  const { snap } = useApp();
  const { networks, overlaps } = snap.overview;
  const live = networks.filter((n) => n.state === "connected");
  const exits = useExits();
  const rows = live.flatMap((n) => [
    ...n.routes.filter((r) => r.selected && !isExit(r)).map((r) => {
      const other = overlaps.find((o) => o.range === r.range && o.winner === n.id)?.networks.find((id) => id !== n.id);
      const loser = networks.find((x) => x.id === other)?.name;
      return { key: `${n.id} ${r.id}`, to: destination(r), what: r.id, n, sub: `${n.interface ?? ""}${loser ? `, not ${loser}` : ""}` };
    }),
    ...(n.address ? [{ key: n.id, to: subnet(n.address), what: `${n.name} peers`, n, sub: n.interface ?? "" }] : []),
  ]);
  const dns = live.flatMap((n) => n.dns.map((d) => ({ ...d, n })));
  return (
    <div className="page">
      {overlaps.map((o) => <OverlapCard key={o.range} overlap={o} networks={networks} picture={picture} />)}
      <div style={{ display: "flex", flexWrap: "wrap", gap: 28, alignItems: "flex-start" }}>
        <section style={{ flex: "999 1 380px", minWidth: 0 }}>
          {live.length === 0 && (
            <Nothing
              title="No network is on" body="Turn one on to see which traffic goes through it. For now, everything goes out directly."
              action="Go to Overview" onAction={overview}
            />
          )}
          {rows.length > 0 && <table className="table">
            <thead><tr><th scope="col" style={{ width: "48%" }}>Destination</th><th scope="col" style={{ width: "52%" }}>Sent through</th></tr></thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.key}>
                  <td style={{ height: 50 }}>
                    <div className="strong clip selectable">{r.to}</div>
                    <div className="small faint clip">{r.what}</div>
                  </td>
                  <td>
                    <div className="row" style={{ gap: 8 }}><Dot tiny hue={r.n.hue} state /><span className="clip">{r.n.name}</span></div>
                    <div className="small faint clip" style={{ paddingLeft: 16 }}>{r.sub}</div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>}
        </section>
        <section style={{ flex: "1 1 288px", minWidth: 0, display: "flex", flexDirection: "column", gap: 22 }}>
          <div>
            <h2 style={{ marginBottom: 8, fontSize: 13, fontWeight: 600 }}>Exit node</h2>
            <RadioList
              label="Exit node" value={exits.value} onChange={exits.pick}
              options={[{ value: "none", name: "None", note: "Internet traffic goes out directly" }, ...exits.choices]}
            />
            <p className="small dim" style={{ marginTop: 8 }}>Only one network can carry all your internet traffic at a time.</p>
          </div>
          <div>
            <h2 style={{ marginBottom: 8, fontSize: 13, fontWeight: 600 }}>DNS</h2>
            <div className="card">
              {dns.length === 0 && <div className="choice dim">{usualDns(snap.platform)}</div>}
              {dns.map(({ n, ...d }) => (
                <div key={`${n.id} ${d.domain}`} className="choice" title={status(n)}>
                  <Dot tiny hue={n.hue} state />
                  <span className="grow clip">{d.domain}</span>
                  <span className="small faint">{d.server}</span>
                </div>
              ))}
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}

/** 100.92.14.7/16 → 100.92.0.0/16 */
export function subnet(address: string): string {
  const [ip = "", length] = address.split("/");
  const parts = ip.split(".").map(Number);
  if (parts.length !== 4 || !length) return address;
  const bits = Number(length);
  const value = parts.reduce((all, part) => all * 256 + part, 0);
  const size = 2 ** (32 - bits);
  const base = Math.floor(value / size) * size;
  return `${[24, 16, 8, 0].map((s) => Math.floor(base / 2 ** s) % 256).join(".")}/${bits}`;
}
