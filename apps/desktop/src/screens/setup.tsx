import { useState } from "react";
import { device, NAMES, needsSetup, source, usesOwn } from "../lib/services";
import { useApp } from "../ui/app";
import { Button } from "../ui/controls";
import { CheckIcon, Logo, SpinIcon } from "../ui/icons";

export function Setup({ done }: { done: () => void }) {
  const { api, snap } = useApp();
  const [phase, setPhase] = useState<"choose" | "run" | "done">("choose");
  const [error, setError] = useState<string>();
  const [on, setOn] = useState(true);
  const mac = snap.platform === "macos";
  const here = device(snap.platform);
  const service = snap.services[0]!;
  const own = usesOwn(service);

  const start = async () => {
    setPhase("run");
    setError(undefined);
    try {
      if ((await api.setUp()) === "done") return setPhase("done");
      setError("Permission wasn’t given, so nothing was installed.");
    } catch (e) {
      setError(String(e));
    }
    setPhase("choose");
  };

  const ready = phase === "done" && !needsSetup(snap);
  const line = own ? `${service.own!.official ? "Official version" : "Installed by you"}, already on ${here}. Nothing to install.`
    : on ? "Will be installed" : `Not on ${here}`;
  const steps = [
    { name: "ZeroHub helper", ok: snap.helper === "ready", line: snap.helper === "ready" ? "Installed" : "Installing" },
    {
      name: NAMES[service.provider], ok: ready,
      line: !ready ? "Waiting" : source(service) === "managed" ? "Installed" : `Using your ${service.own?.official ? "official" : "own"} version`,
    },
  ];

  if (phase === "choose") {
    return (
      <div className="setup">
        <Logo size={72} />
        <h2>Set up ZeroHub</h2>
        <p>Choose the services your networks use. ZeroHub installs anything that’s missing.</p>
        <div className="card">
          <label className="setup-row">
            <input type="checkbox" checked={on} onChange={(e) => setOn(e.target.checked)} />
            <span aria-hidden className="letter">{NAMES[service.provider][0]}</span>
            <span className="grow">
              <span style={{ display: "block", fontWeight: 600 }}>{NAMES[service.provider]}</span>
              <span className="dim pretty" style={{ display: "block" }}>{line}</span>
            </span>
          </label>
        </div>
        {error && <p role="alert" className="bad setup-error">{error}</p>}
        <div className="setup-end">
          <span className="dim pretty">{mac ? "macOS asks for your password once" : "Windows asks for permission once"}, so ZeroHub can create network connections.</span>
          <Button kind="primary" style={{ flex: "none", height: 34 }} disabled={!on} onClick={() => void start()}>{error ? "Try again" : "Set up"}</Button>
        </div>
      </div>
    );
  }
  return (
    <div className="setup">
      <Logo size={72} />
      <h2>{ready ? "ZeroHub is ready" : "Setting up ZeroHub"}</h2>
      <p>{ready ? "Add your first network to get started." : `You can keep using ${here} while this finishes.`}</p>
      <div className="card">
        {steps.map((s) => (
          <div key={s.name} className="setup-row">
            {s.ok ? <CheckIcon /> : <SpinIcon />}
            <div className="grow"><div style={{ fontWeight: 600 }}>{s.name}</div><div className="dim">{s.line}</div></div>
          </div>
        ))}
      </div>
      <div className="setup-end" style={{ justifyContent: "flex-end" }}>
        <Button kind="primary" style={{ height: 34 }} disabled={!ready} onClick={done}>Continue</Button>
      </div>
    </div>
  );
}
