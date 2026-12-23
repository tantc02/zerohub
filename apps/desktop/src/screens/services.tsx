import { RadioGroup } from "radix-ui";
import { useState, type ReactNode } from "react";
import { status } from "../lib/format";
import { canUpdate, device, NAMES, newer, profiles, source, SOURCES, type Source } from "../lib/services";
import type { Choice, Network, Outcome, Service } from "../lib/types";
import { useApp } from "../ui/app";
import { Button, Dot } from "../ui/controls";
import { Logo, ShieldIcon } from "../ui/icons";
import { Confirm } from "./remove";

const DENIED = "Permission wasn’t given, so nothing was installed.";

function SourceChip({ of }: { of: Source }) {
  return <span className={`source ${of}`}>{of === "managed" ? <Logo size={13} small /> : <ShieldIcon />}{SOURCES[of]}</span>;
}

/** Runs a step that may ask for an administrator, and keeps what went wrong. */
function useStep() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const step = async (work: () => Promise<Outcome | void>) => {
    setBusy(true);
    setError(undefined);
    try {
      if ((await work()) === "denied") setError(DENIED);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };
  return { busy, error, step };
}

function Row({ service: s, open }: { service: Service; open: () => void }) {
  const { api, snap, halted } = useApp();
  const { busy, error, step } = useStep();
  const from = source(s);
  const here = device(snap.platform);
  const update = canUpdate(s);
  const line =
    from === undefined ? `Not on ${here}. ZeroHub installs it and keeps it up to date.`
    : update ? `Version ${s.version}. Version ${s.latest} is ready to install.`
    : from === "managed" ? `Version ${s.version}. ZeroHub keeps it up to date.`
    : `Version ${s.own!.version}, already on ${here}. Updated by ${from === "official" ? "NetBird" : "you"}, not by ZeroHub.`;
  const note = from !== undefined && from !== "managed" ? newer(s) : undefined;
  return (
    <div className="service">
      <span aria-hidden className="letter">{NAMES[s.provider][0]}</span>
      <div style={{ flex: "1 1 220px", minWidth: 0 }}>
        <div className="service-name"><span style={{ fontWeight: 600 }}>{NAMES[s.provider]}</span>{from && <SourceChip of={from} />}</div>
        <div className="dim pretty">{line}</div>
        {note && <div className="warn pretty">{note}</div>}
        {error && <div role="alert" className="bad pretty">{error}</div>}
      </div>
      <div style={{ display: "flex", gap: 8 }}>
        {from && <Button onClick={open}>Details</Button>}
        {update && <Button kind="primary" disabled={busy || halted} onClick={() => void step(api.updateService)}>Update</Button>}
        {!from && (
          <Button kind="primary" disabled={busy || halted} onClick={() => void step(() => api.useService(s.provider, "managed"))}>
            {error ? "Try again" : "Install"}
          </Button>
        )}
      </div>
    </div>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return <section><h2 className="section">{title}</h2>{children}</section>;
}

export function Services({ open }: { open: (s: Service) => void }) {
  const { snap } = useApp();
  const mine = snap.services.filter((s) => source(s));
  const more = snap.services.filter((s) => !source(s));
  const rows = (list: Service[]) => <div className="card">{list.map((s) => <Row key={s.provider} service={s} open={() => open(s)} />)}</div>;
  return (
    <div className="page" style={{ gap: 24 }}>
      {mine.length > 0 && <Section title={`On ${device(snap.platform)}`}>{rows(mine)}</Section>}
      {more.length > 0 && <Section title="Available to install">{rows(more)}</Section>}
      <p className="dim pretty" style={{ maxWidth: 560 }}>
        ZeroHub uses the official version when you already have it. It only updates and removes the ones marked “Managed by ZeroHub”.
      </p>
    </div>
  );
}

export function ServicePage({ service: s, networks }: { service: Service; networks: Network[] }) {
  const { api, snap, halted } = useApp();
  const { busy, error, step } = useStep();
  const [asking, setAsking] = useState(false);
  const here = device(snap.platform);
  const from = source(s)!;
  const managed = from === "managed";
  const official = s.own?.official !== false;
  const facts = managed
    ? [["Version", `${s.version}, adapted by ZeroHub`], ["Signed by", "Not signed"], ["Updates", "With ZeroHub"], ["Location", s.managed_location]]
    : [["Version", s.own!.version], ["Signed by", official ? "NetBird" : "Not verified"], ["Updates", official ? "From NetBird" : "By you"], ["Location", s.own!.location]];
  const note = managed ? undefined : newer(s);
  const choices: { value: Choice; name: string; body: string; disabled: boolean }[] = [];
  if (s.own && (s.own.usable || snap.platform === "macos")) {
    choices.push({
      value: "installed", name: official ? "Your official NetBird" : "The NetBird you installed", disabled: !s.own.usable,
      body: s.own.usable
        ? `Version ${s.own.version}, already on ${here}. You keep updating it the way you do now.`
        : `Version ${s.own.version} is too old for ZeroHub. Update it from NetBird to use it here.`,
    }, {
      value: "managed", name: "A separate copy, managed by ZeroHub", disabled: false,
      body: `ZeroHub installs it and keeps it up to date. Your ${official ? "official" : "own"} NetBird stays as it is.`,
    });
  }
  const stop = managed
    ? { text: "Its networks turn off. Your official NetBird, if you have one, stays.", action: "Remove NetBird" }
    : { text: `ZeroHub’s NetBird networks turn off. NetBird itself stays on ${here}.`, action: "Stop using NetBird" };
  const found = snap.importable.length > 0 && profiles(snap.importable);
  const mine = networks.filter((n) => n.managed && n.provider === s.provider);
  return (
    <div className="page" style={{ gap: 24 }}>
      <div className="card" style={{ display: "flex", flexDirection: "column", gap: 14, padding: "15px 18px" }}>
        <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: "6px 12px" }}>
          <SourceChip of={from} />
          <span className="dim">{managed ? "Installed and updated by ZeroHub" : "You installed it. ZeroHub only runs it."}</span>
        </div>
        <div className="source-facts">
          {facts.map(([name, value]) => (
            <div key={name}><div className="small faint">{name}</div><div className="strong selectable" style={{ overflowWrap: "anywhere" }}>{value}</div></div>
          ))}
        </div>
        {note && <div className="warn">{note}</div>}
      </div>
      {choices.length > 0 && (
        <div>
          <h2 id="which" className="section" style={{ fontSize: "inherit" }}>Which NetBird should ZeroHub use?</h2>
          <RadioGroup.Root
            className="card" aria-labelledby="which" disabled={busy || halted} value={s.choice === "off" ? "" : (s.choice ?? "")}
            onValueChange={(choice) => void step(() => api.useService(s.provider, choice as Choice))}
          >
            {choices.map((c) => (
              <label key={c.value} className="choice copy">
                <RadioGroup.Item className="radio" value={c.value} disabled={c.disabled}><RadioGroup.Indicator asChild><span /></RadioGroup.Indicator></RadioGroup.Item>
                <span className="grow">
                  <span className="strong" style={{ display: "block" }}>{c.name}</span>
                  <span className="dim pretty" style={{ display: "block" }}>{c.body}</span>
                </span>
              </label>
            ))}
          </RadioGroup.Root>
        </div>
      )}
      {error && <p role="alert" className="bad pretty">{error}</p>}
      {found && (
        <Section title="In the NetBird app">
          <div className="card" style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 14, padding: "14px 16px" }}>
            <div style={{ flex: "1 1 240px" }}><div className="strong">{found.title}</div><div className="dim pretty">{found.body}</div></div>
            <Button disabled={busy || halted || s.choice === "off"} onClick={() => void step(api.importProfiles)}>
              {snap.importable.length === 1 ? "Import profile" : "Import profiles"}
            </Button>
          </div>
        </Section>
      )}
      {mine.length > 0 && (
        <Section title="Networks using NetBird">
          <div className="card">
            {mine.map((n) => (
              <div key={n.id} className="service-net"><Dot hue={n.hue} state={n.state} /><span className="grow strong clip">{n.name}</span><span className="dim">{status(n)}</span></div>
            ))}
          </div>
        </Section>
      )}
      {s.choice !== "off" && (
        <div className="row" style={{ justifyContent: "space-between", gap: 16 }}>
          <span className="dim">{stop.text}</span>
          <Button kind="danger" style={{ flex: "none" }} disabled={busy || halted} onClick={() => setAsking(true)}>{stop.action}</Button>
        </div>
      )}
      <Confirm
        open={asking} close={() => setAsking(false)} title={`${stop.action}?`} action={stop.action}
        run={() => void step(() => api.useService(s.provider, "off"))}
      >
        <p>{stop.text}</p>
      </Confirm>
    </div>
  );
}
