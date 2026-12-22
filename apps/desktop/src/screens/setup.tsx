import { useState } from "react";
import { useApp } from "../ui/app";
import { Button } from "../ui/controls";
import { CheckIcon, Logo, RingIcon } from "../ui/icons";
import type { Snapshot } from "../lib/types";

const TOO_OLD = "This version is too old for ZeroHub";

/** Something ZeroHub cannot work without is not there. A helper that only stopped is. */
export const needsSetup = (s: Snapshot) => s.helper === "missing" || s.helper === "outdated" || s.client !== "ready";

type Step = "helper" | "netbird";

export function Setup({ done }: { done: () => void }) {
  const { api, snap } = useApp();
  const [busy, setBusy] = useState(false);
  const [errors, setErrors] = useState<Partial<Record<Step, string>>>({});
  const mac = snap.platform === "macos";
  const prompt = mac ? "macOS will ask for an administrator password." : "Windows will ask for permission.";

  const go = async (step: Step) => {
    setBusy(true);
    setErrors((e) => ({ ...e, [step]: undefined }));
    let error: string | undefined;
    try {
      const outcome = await (step === "helper" ? api.installHelper() : api.installNetbird());
      if (outcome === "denied") {
        error = `Permission wasn’t given, so ${step === "helper" ? "the helper" : "NetBird"} isn’t installed.`;
      }
    } catch (e) {
      error = String(e);
    }
    setErrors((e) => ({ ...e, [step]: error }));
    setBusy(false);
  };

  const steps = [
    {
      id: "helper", name: "Background helper", ok: snap.helper === "ready",
      body: snap.helper === "outdated" ? `${TOO_OLD}. ${prompt}` : `Creates the network connections. ${prompt}`,
      action: snap.helper === "outdated" ? "Update helper" : "Install",
    },
    {
      id: "netbird", name: "NetBird", ok: snap.client === "ready",
      body: snap.client === "ready" ? "Installed"
        : snap.client === "outdated" ? `${TOO_OLD}. ${prompt}`
        : `Not set up for ZeroHub yet. ZeroHub uses its own copy to connect to NetBird networks. ${prompt}`,
      action: snap.client === "outdated" ? "Update NetBird" : "Get NetBird",
    },
  ] as const;

  return (
    <div className="setup">
      <Logo size={72} />
      <h2>Finish setting up ZeroHub</h2>
      <p>Two things are needed before your networks can connect.</p>
      <div className="card">
        {steps.map((s) => (
          <div key={s.id} className="setup-row">
            {s.ok ? <CheckIcon /> : <RingIcon bad={errors[s.id] !== undefined} />}
            <div className="grow">
              <div style={{ fontWeight: 600 }}>{s.name}</div>
              <div className="dim pretty">{s.body}</div>
              {!s.ok && errors[s.id] && <div role="alert" className="bad pretty" style={{ marginTop: 4 }}>{errors[s.id]}</div>}
            </div>
            {!s.ok && <Button kind="primary" disabled={busy} onClick={() => void go(s.id)}>{errors[s.id] ? "Try again" : s.action}</Button>}
          </div>
        ))}
      </div>
      <div className="setup-end">
        <Button kind="primary" style={{ height: 34 }} disabled={!steps.every((s) => s.ok)} onClick={done}>Continue</Button>
      </div>
    </div>
  );
}
