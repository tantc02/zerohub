import { Dialog, Select } from "radix-ui";
import { type FormEvent, useEffect, useRef, useState } from "react";
import { host } from "../lib/format";
import { firstFreeHue, HUES, offeredHues } from "../lib/hues";
import { NAMES, source } from "../lib/services";
import type { AddError, Network, Service } from "../lib/types";
import { useApp } from "../ui/app";
import { Button, Segments } from "../ui/controls";
import { ChevronsIcon, TickIcon } from "../ui/icons";

const note = (s: Service) => ({ official: "Official", own: "Installed by you", managed: "Managed by ZeroHub", none: "Not installed yet" })[source(s) ?? "none"];

const MESSAGES = {
  server: "No NetBird server answered at this address. Check the spelling, or ask your admin.",
  key: "This key has expired or was already used. Ask your admin for a new one.",
};

/** The same rule as `validate_management_url` in the core, which has the last word. */
export function urlProblem(raw: string): string | undefined {
  try {
    const url = new URL(raw.trim());
    const loopback = ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname);
    if (url.protocol === "https:" || (url.protocol === "http:" && loopback)) return undefined;
  } catch {
    // Falls through.
  }
  return "Start the address with https://";
}

export function AddNetwork({ networks, close, onAdded }: { networks: Network[]; close: () => void; onAdded: (id: string, browser: boolean) => void }) {
  const { api, snap } = useApp();
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [method, setMethod] = useState<"sso" | "key">("sso");
  const [key, setKey] = useState("");
  const [hue, setHue] = useState(() => firstFreeHue(networks));
  const [problem, setProblem] = useState<{ field: "url" | "key"; text: string; submitted?: boolean }>();
  const form = useRef<HTMLFormElement>(null);
  useEffect(() => {
    if (problem?.submitted) form.current?.querySelector<HTMLElement>("[aria-invalid]")?.focus();
  }, [problem]);
  const [busy, setBusy] = useState(false);
  const [provider, setProvider] = useState(snap.services[0]!.provider);
  const service = snap.services.find((s) => s.provider === provider)!;
  const install = source(service) === undefined;
  const { next } = snap.overview;
  const full = !next && service.choice !== "off" && service.version !== null;
  const badUrl = problem?.field === "url";
  const badKey = problem?.field === "key";
  const checkUrl = () => {
    const text = urlProblem(url);
    setProblem(text ? { field: "url", text } : undefined);
    return !text;
  };

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!checkUrl()) return;
    setBusy(true);
    try {
      const added = await api.addNetwork({ provider, name, management_url: url, hue, setup_key: method === "key" ? key.trim() : null });
      onAdded(added.id, added.browser);
    } catch (error) {
      const e = error as AddError;
      setProblem(
        e.field === "key" ? { field: "key", text: MESSAGES.key, submitted: true }
        : { field: "url", text: e.field === "server" ? MESSAGES.server : e.message, submitted: true },
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <form ref={form} onSubmit={submit}>
      <Dialog.Title asChild><h2 style={{ marginBottom: 18 }}>Add network</h2></Dialog.Title>
      <div style={{ display: "flex", flexDirection: "column", gap: 15 }}>
        <div className="field">
          <span id="service">Service</span>
          <Select.Root value={service.provider} onValueChange={(v) => setProvider(v as Service["provider"])}>
            <Select.Trigger className="input" style={{ gap: 8 }} aria-labelledby="service">
              <span className="grow"><Select.Value>{NAMES[service.provider]}</Select.Value></span>
              <span className="dim">{note(service)}</span>
              <ChevronsIcon />
            </Select.Trigger>
            <Select.Portal>
              <Select.Content className="menu quiet sheet" position="popper" sideOffset={4} style={{ width: "var(--radix-select-trigger-width)" }}>
                <Select.Viewport>
                  {snap.services.map((s) => (
                    <Select.Item key={s.provider} className="item pick" value={s.provider}>
                      <span style={{ width: 12 }}><Select.ItemIndicator><TickIcon /></Select.ItemIndicator></span>
                      <span className="grow strong"><Select.ItemText>{NAMES[s.provider]}</Select.ItemText></span>
                      <span className="dim">{note(s)}</span>
                    </Select.Item>
                  ))}
                </Select.Viewport>
              </Select.Content>
            </Select.Portal>
          </Select.Root>
        </div>
        <label className="field">Name<input className="input" required maxLength={64} autoFocus value={name} onChange={(e) => setName(e.target.value)} /></label>
        <label className="field">
          Management URL
          <input
            className="input" required spellCheck={false} autoCapitalize="off" autoCorrect="off" value={url}
            aria-invalid={badUrl || undefined} onBlur={() => url && !problem && checkUrl()} onChange={(e) => { setUrl(e.target.value); setProblem(undefined); }}
          />
          {badUrl ? <span className="note bad" role="alert">{problem.text}</span> : <span className="note">For NetBird Cloud, use https://api.netbird.io</span>}
        </label>
        <div className="field">
          <span>Sign in with</span>
          <Segments
            tall label="Sign in with" value={method} onChange={(m) => { setMethod(m); setProblem(undefined); }}
            style={{ display: "grid", gridTemplateColumns: "repeat(2, minmax(0, 1fr))" }}
            options={[{ value: "sso", label: "Browser (SSO)" }, { value: "key", label: "Setup key" }]}
          />
        </div>
        {method === "key" && (
          <label className="field">
            Setup key
            <input
              className="input" type="password" autoComplete="off" required placeholder="Paste the key from your admin" value={key}
              aria-invalid={badKey || undefined} onChange={(e) => { setKey(e.target.value); setProblem(undefined); }}
            />
            {badKey && <span className="note bad" role="alert">{problem.text}</span>}
          </label>
        )}
        <div className="row" style={{ gap: 10 }} role="group" aria-label="Color">
          <span className="strong grow">Color</span>
          {offeredHues(networks).map((h) => (
            <button
              key={h} type="button" aria-label={h} aria-pressed={h === hue} onClick={() => setHue(h)}
              style={{
                width: 24, height: 24, borderRadius: "50%", background: HUES[h],
                boxShadow: h === hue ? `0 0 0 2px var(--swatch-gap), 0 0 0 4px ${HUES[h]}` : undefined,
              }}
            />
          ))}
        </div>
        {(install || full || next) && (
          <p className="dim pretty" style={{ paddingTop: 14, borderTop: "1px solid var(--line)" }}>
            {install ? `ZeroHub installs ${NAMES[provider]} first. You only do this once.`
              : full ? `Your own NetBird can run ${service.capacity} networks in ZeroHub. For more, choose the copy managed by ZeroHub in Services.`
              : `Runs separately from your other networks, on ${next!.interface} and port ${next!.wg_port}.`}
          </p>
        )}
      </div>
      <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 20 }}>
        <Button onClick={close}>Cancel</Button>
        <Button kind="primary" type="submit" disabled={busy || full}>{install ? "Install and continue" : method === "sso" ? "Continue in browser" : "Connect"}</Button>
      </div>
    </form>
  );
}

export function WaitForLogin({ network, cancel }: { network: Network; cancel: () => void }) {
  const { api, run } = useApp();
  let page = host(network.management_url);
  if (network.login_url) page = new URL(network.login_url).host;
  return (
    <div style={{ display: "flex", flexDirection: "column", alignItems: "center", textAlign: "center", padding: "18px 20px 4px" }}>
      <svg className="spin" aria-hidden width="34" height="34" viewBox="0 0 34 34" fill="none" strokeWidth="3.5" strokeLinecap="round">
        <circle cx="17" cy="17" r="14" stroke="var(--fill2)" />
        <path d="M17 3a14 14 0 0 1 14 14" stroke="currentColor" />
      </svg>
      <Dialog.Title asChild><h2 style={{ margin: "18px 0 4px" }}>Finish signing in</h2></Dialog.Title>
      <p className="dim" style={{ marginBottom: 22 }}>We opened {page} in your browser. This window updates when you’re done.</p>
      <div className="row" style={{ gap: 8 }}>
        <Button onClick={cancel}>Cancel</Button>
        <Button onClick={() => run(api.connect(network.id))}>Open browser again</Button>
      </div>
    </div>
  );
}
