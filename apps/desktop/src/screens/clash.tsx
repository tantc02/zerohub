import { held, list, news, question, rivals, type Rival } from "../lib/clash";
import { useApp } from "../ui/app";
import type { Network } from "../lib/types";
import { Button, Dot } from "../ui/controls";
import { AlertIcon, OverlapIcon } from "../ui/icons";
import { Confirm } from "./remove";

/** Asks before networks turn off for another one. */
export function Switching({ network, close }: { network?: Network; close: () => void }) {
  const { api, snap, run } = useApp();
  const off = network ? rivals(snap.overview, network) : [];
  if (!network || off.length === 0) return null;
  return (
    <Confirm
      open close={close} kind="primary" title={`Turn on ${network.name}?`} action={`Switch to ${network.name.length > 22 ? "it" : network.name}`}
      run={() => run(api.connect(network.id, off.map((r) => r.network.id)))}
    >
      <p>{question(off)}</p>
      <div className="card turn-off">
        {off.map(({ network: n, ranges }) => (
          <div key={n.id}>
            <Dot hue={n.hue} state={n.state} />
            <span className="grow strong">{n.name}</span>
            <span className="dim">Shares {ranges.join(", ")}</span>
          </div>
        ))}
      </div>
    </Confirm>
  );
}

/** The same question in the tray, where it takes the place of the list. */
export function TraySwitching({ network, off, close }: { network: Network; off: Rival[]; close: () => void }) {
  const { api, run } = useApp();
  return (
    <div role="alertdialog" aria-label={`Turn on ${network.name}?`} style={{ padding: "4px 10px 6px" }} onKeyDown={(e) => e.key === "Escape" && close()}>
      <div style={{ fontWeight: 600, fontSize: 14 }}>Turn on {network.name}?</div>
      <div className="dim pretty" style={{ marginTop: 4 }}>{question(off)}</div>
      <div className="card turn-off tall">
        {off.map(({ network: n, ranges }) => (
          <div key={n.id}>
            <Dot hue={n.hue} state={n.state} />
            <div className="grow">
              <div className="strong clip">{n.name}</div>
              <div className="small dim">Shares {ranges.join(", ")}</div>
            </div>
          </div>
        ))}
      </div>
      <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 16 }}>
        <Button autoFocus onClick={close}>Cancel</Button>
        <Button kind="primary" onClick={() => { run(api.connect(network.id, off.map((r) => r.network.id))); close(); }}>Switch</Button>
      </div>
    </div>
  );
}

/** Says that a network is off because of others: below the overview, on top of other pages. */
export function KeptOffCard({ below }: { below?: boolean }) {
  const { api, snap, run, signIn } = useApp();
  const text = news(snap.overview);
  if (!text) return null;
  const dismiss = () => run(api.change({ cmd: "dismiss", networks: text.ids }));
  return (
    <div role="alert" className={`card notice ${below ? "below" : "above"}`}>
      <AlertIcon warn />
      <div style={{ flex: "1 1 240px" }}>
        <div style={{ fontWeight: 600 }}>{text.title}</div>
        <div className="dim pretty">{text.body}</div>
      </div>
      <div style={{ flex: "none", display: "flex", gap: 8 }}>
        {text.switchTo && <Button onClick={() => { dismiss(); signIn(text.switchTo!); }}>Switch to it</Button>}
        <Button onClick={dismiss}>OK</Button>
      </div>
    </div>
  );
}

/** On the page of a network that is off. */
export function HeldCard({ network }: { network: Network }) {
  const { snap } = useApp();
  const off = rivals(snap.overview, network);
  const told = news(snap.overview)?.switchTo === network.id;
  if (!held(off) || told) return null;
  const ranges = [...new Set(off.flatMap((r) => r.ranges))].join(", ");
  return (
    <div className="card notice" style={{ padding: "13px 16px" }}>
      <OverlapIcon />
      <div className="grow">
        <div style={{ fontWeight: 600 }}>Can’t run with {list(off.map((r) => r.network.name))}</div>
        <div className="dim pretty">They use the same addresses: {ranges}. If you turn this on, ZeroHub asks before turning anything off.</div>
      </div>
    </div>
  );
}

/** Every pair, whether they are on or not. */
export function Pairs() {
  const { networks, clashes } = useApp().snap.overview;
  const pairs = clashes.map((c) => ({ ...c, two: c.networks.map((id) => networks.find((n) => n.id === id)).filter((n) => n !== undefined) }));
  if (pairs.length === 0) return null;
  return (
    <section>
      <h2 style={{ marginBottom: 2, fontSize: 13, fontWeight: 600 }}>Can’t be on together</h2>
      <p className="dim pretty" style={{ marginBottom: 9 }}>These networks use the same addresses, so only one of each pair can be on.</p>
      <div className="card">
        {pairs.map(({ two, ranges, networks }) => (
          <div key={networks.join()} className="pair">
            <div>{two.map((n) => <span key={n.id} className="strong row" style={{ gap: 9 }}><Dot hue={n.hue} state={n.state} />{n.name}</span>)}</div>
            <span className="dim num">{ranges.join(", ")}</span>
          </div>
        ))}
      </div>
    </section>
  );
}
