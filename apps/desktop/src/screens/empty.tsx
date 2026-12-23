import { hadNetworks, noNetworks, type Words } from "../lib/nodata";
import { useApp } from "../ui/app";
import { Button } from "../ui/controls";
import { Logo } from "../ui/icons";

/** The overview without networks. */
export function Empty({ add }: { add: () => void }) {
  const { api, snap, run } = useApp();
  const n = snap.importable.length;
  const words = noNetworks(hadNetworks());
  return (
    <div className="empty">
      <Logo size={92} />
      <h2>{words.title}</h2>
      <p>{words.body}</p>
      <div className="row" style={{ gap: 8 }}>
        <Button kind="primary" style={{ height: 34 }} onClick={add}>Add network</Button>
        {n > 0 && (
          <Button style={{ height: 34 }} onClick={() => run(api.importProfiles())}>
            Import {n} NetBird {n === 1 ? "profile" : "profiles"}
          </Button>
        )}
      </div>
    </div>
  );
}

const PICTURES = {
  routes: ["M8 20h34a4 4 0 0 1 4 4v18a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4V24a4 4 0 0 1 4-4ZM0 52h50M117 7a5 5 0 1 0 .1 0ZM117 29a5 5 0 1 0 .1 0ZM117 51a5 5 0 1 0 .1 0Z", "M58 33C86 33 82 12 108 12M58 34h50M58 35c28 0 24 21 50 21"],
  activity: ["M24 10a5 5 0 1 0 .1 0ZM24 48a5 5 0 1 0 .1 0Z", "M24 27v14M44 15h64M44 53h42"],
};

const BODIES = {
  routes: "Add a network, and this page shows which traffic goes through it. For now, everything goes out directly.",
  activity: "Connections, sign-ins and route changes show up here once you add a network.",
};

/** Routes and Activity without networks. */
export function Blank({ page, add }: { page: "routes" | "activity"; add: () => void }) {
  const [solid, dashed] = PICTURES[page];
  return (
    <div className="blank">
      <svg aria-hidden width="132" height="68" viewBox="0 0 132 68" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
        <path d={solid} /><path d={dashed} strokeDasharray="1 6" />
      </svg>
      <h2>{noNetworks(hadNetworks())[page]}</h2>
      <p>{BODIES[page]}</p>
      <Button kind="primary" onClick={add}>Add network</Button>
    </div>
  );
}

/** In place of a list with nothing in it. */
export function Nothing({ title, body, action, onAction }: Words & { action?: string; onAction?: () => void }) {
  return (
    <div className="card nothing">
      <div style={{ fontWeight: 600, fontSize: 14 }}>{title}</div>
      <p className="dim">{body}</p>
      {action && <Button style={{ marginTop: 14 }} onClick={onAction}>{action}</Button>}
    </div>
  );
}
