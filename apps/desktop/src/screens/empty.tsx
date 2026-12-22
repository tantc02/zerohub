import { useApp } from "../ui/app";
import { Button } from "../ui/controls";
import { Logo } from "../ui/icons";

export function Empty({ add }: { add: () => void }) {
  const { api, snap, run } = useApp();
  const n = snap.importable;
  return (
    <div className="empty">
      <Logo size={92} />
      <h2>Add your first network</h2>
      <p>Bring your zero trust networks into one place, starting with NetBird. They all run side by side, each on its own interface.</p>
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
