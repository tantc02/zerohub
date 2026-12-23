import { RadioGroup, Switch as RadixSwitch, ToggleGroup, Tooltip } from "radix-ui";
import type { ButtonHTMLAttributes, CSSProperties, ReactElement, ReactNode } from "react";
import { HUES } from "../lib/hues";
import type { Hue, Network, State } from "../lib/types";
import { useApp } from "./app";

export const hueStyle = (hue: Hue) => ({ "--hue": HUES[hue] }) as CSSProperties;

type Kind = "primary" | "plain" | "danger" | "destructive";

export function Button({ kind, className = "", ...rest }: ButtonHTMLAttributes<HTMLButtonElement> & { kind?: Kind }) {
  return <button type="button" className={`btn ${kind ?? ""} ${className}`} {...rest} />;
}

export function Switch(props: { on: boolean; label: string; hue?: Hue; disabled?: boolean; onChange: (on: boolean) => void }) {
  return (
    <RadixSwitch.Root
      className="switch" checked={props.on} disabled={props.disabled} aria-label={props.label}
      style={props.hue && hueStyle(props.hue)} onCheckedChange={props.onChange}
    >
      <RadixSwitch.Thumb asChild><span /></RadixSwitch.Thumb>
    </RadixSwitch.Root>
  );
}

/** Filled when connected, a ring otherwise. Always next to words that say the same. */
export function Dot({ hue, state, tiny }: { hue: Hue; state: State | boolean; tiny?: boolean }) {
  const on = state === true || state === "connected";
  return <span aria-hidden className={`dot ${on ? "on" : ""} ${tiny ? "tiny" : ""}`} style={hueStyle(hue)} />;
}

export function Segments<T extends string>(props: {
  label: string;
  value: T;
  options: { value: T; label: ReactNode }[];
  onChange: (value: T) => void;
  tall?: boolean;
  style?: CSSProperties;
}) {
  return (
    <ToggleGroup.Root
      type="single" className={`segments ${props.tall ? "tall" : ""}`} aria-label={props.label} style={props.style}
      value={props.value} onValueChange={(v) => v && props.onChange(v as T)}
    >
      {props.options.map((o) => (
        <ToggleGroup.Item key={o.value} value={o.value} className="btn">{o.label}</ToggleGroup.Item>
      ))}
    </ToggleGroup.Root>
  );
}

export function SettingRow(props: { name: string; note: string; tall?: boolean; children: ReactNode }) {
  return (
    <div className={`setting ${props.tall ? "tall" : ""}`}>
      <div className="grow">
        <div className="strong">{props.name}</div>
        <div className="small dim">{props.note}</div>
      </div>
      {props.children}
    </div>
  );
}

export function RadioList<T extends string>(props: {
  label: string;
  value: T;
  options: { value: T; name: string; note: string }[];
  onChange: (value: T) => void;
}) {
  return (
    <RadioGroup.Root className="card" aria-label={props.label} value={props.value} onValueChange={(v) => props.onChange(v as T)}>
      {props.options.map((o) => (
        <label key={o.value} className="choice">
          <RadioGroup.Item className="radio" value={o.value}>
            <RadioGroup.Indicator asChild><span /></RadioGroup.Indicator>
          </RadioGroup.Item>
          <span>
            <span className="strong" style={{ display: "block" }}>{o.name}</span>
            <span className="small faint" style={{ display: "block" }}>{o.note}</span>
          </span>
        </label>
      ))}
    </RadioGroup.Root>
  );
}

export function Tip({ text, side = "right", children }: { text?: string; side?: "right" | "top"; children: ReactElement }) {
  if (!text) return children;
  return (
    <Tooltip.Root>
      <Tooltip.Trigger asChild>{children}</Tooltip.Trigger>
      <Tooltip.Portal>
        <Tooltip.Content className="tooltip" side={side} sideOffset={8}>{text}</Tooltip.Content>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

/** The switch of a network, or a button for what it needs. */
export function NetworkControl(props: { network: Network; onConnect: () => void; onDisconnect: () => void }) {
  const { network: n } = props;
  const { halted } = useApp();
  if (n.state === "needs_login") return <Button onClick={props.onConnect}>{n.managed ? "Sign in" : "Open NetBird"}</Button>;
  if (n.state === "error") return <Button onClick={props.onConnect}>{n.problem === "stopped" ? "Restart" : "Retry"}</Button>;
  return (
    <Switch
      disabled={halted} on={n.wanted} hue={n.hue} label={`Connect ${n.name}`}
      onChange={(on) => (on ? props.onConnect() : props.onDisconnect())}
    />
  );
}
