import { Tabs } from "radix-ui";
import { connection, destination, host, ip, isExit, online, rate } from "../lib/format";
import { noPeers, noResources } from "../lib/nodata";
import { source } from "../lib/services";
import type { Network as Net, Options } from "../lib/types";
import { useApp } from "../ui/app";
import { Button, Dot, hueStyle, SettingRow, Switch, Tip } from "../ui/controls";
import { AlertIcon } from "../ui/icons";
import { HeldCard } from "./clash";
import { Nothing } from "./empty";

const OPTIONS: [keyof Options, string, string][] = [
  ["auto_connect", "Connect when ZeroHub opens", "Starts this network along with the app"],
  ["accept_routes", "Accept routes", "Use the subnets this network shares"],
  ["use_dns", "Use its DNS", "Resolve this network’s private domains"],
  ["allow_ssh", "Allow SSH to this device", "Peers with access can open a terminal here"],
  ["block_inbound", "Block inbound connections", "You can reach peers, but they can’t reach you"],
  ["quantum_resistant", "Quantum-resistant keys", "Adds a Rosenpass exchange on top of WireGuard"],
];

function Fact({ name, value }: { name: string; value: string }) {
  return (
    <div>
      <div className="small faint">{name}</div>
      <div className="strong selectable">{value}</div>
    </div>
  );
}

function Peers({ network: n, wide }: { network: Net; wide: boolean }) {
  return (
    <table className="table">
      <thead>
        <tr>
          <th scope="col" style={{ width: "36%" }}>Peer</th>
          {wide && <th scope="col" style={{ width: "22%" }}>Address</th>}
          <th scope="col" style={{ width: "26%" }}>Connection</th>
          <th scope="col" style={{ width: "16%", textAlign: "right" }}>Latency</th>
        </tr>
      </thead>
      <tbody>
        {n.peers.map((p) => (
          <tr key={p.ip}>
            <td style={{ height: 46 }}>
              <div className="row" style={{ gap: 10 }}>
                <Dot tiny hue={online(p) ? n.hue : "gray"} state={online(p)} />
                <span className="strong clip">{p.name}</span>
              </div>
            </td>
            {wide && <td className="dim selectable">{p.ip}</td>}
            <td className="dim">
              <Tip side="top" text={p.link === "relayed" ? "Relayed through a server" : undefined}><span>{connection(p)}</span></Tip>
            </td>
            <td style={{ textAlign: "right" }}>{p.latency_ms ? `${p.latency_ms} ms` : "–"}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function ProblemCard({ network: n }: { network: Net }) {
  const { api, run, signIn } = useApp();
  const [title, body, action] =
    n.problem === "stopped" ? ["The service for this network has stopped", "Your other networks are still running. Restart it to reconnect.", "Restart service"]
    : n.problem === "unreachable" ? [`Can’t reach ${host(n.management_url)}`, "The server didn’t answer. Check that you’re online and that the server is running. ZeroHub tries again every 30 seconds.", "Try again now"]
    : [`Can’t connect to ${host(n.management_url)}`, n.error, "Try again now"];
  return (
    <div role="alert" className="card notice" style={{ alignItems: "flex-start", padding: "15px 16px" }}>
      <AlertIcon />
      <div className="grow">
        <div style={{ fontWeight: 600 }}>{title}</div>
        <div className="dim pretty selectable">{body}</div>
        <div style={{ display: "flex", flexWrap: "wrap", gap: 8, marginTop: 12 }}>
          <Button kind="primary" onClick={() => signIn(n.id)}>{action}</Button>
          <Button onClick={() => run(api.copyDetails(n.id))}>Copy details</Button>
        </div>
      </div>
    </div>
  );
}

export function NetworkPage({ network: n, wide }: { network: Net; wide: boolean }) {
  const { api, snap, run, signIn, remove, halted } = useApp();
  const service = snap.services.find((s) => s.provider === n.provider);
  const from = service && source(service);
  const on = n.state === "connected";
  const routes = n.routes.filter((r) => !isExit(r));
  const usable = !halted && (!n.managed || service?.choice !== "off");
  const peers = noPeers(n, usable);
  const resources = noResources(n, routes.length, usable);
  const nothing = ({ title, body, turnOn }: { title: string; body: string; turnOn?: boolean }) => (
    <Nothing title={title} body={body} action={turnOn ? "Turn on" : undefined} onAction={() => signIn(n.id)} />
  );
  return (
    <div className="page" style={{ gap: 18, ...hueStyle(n.hue) }}>
      <div className="card facts">
        <Fact name="Service" value={{ official: "NetBird, official", own: "NetBird, installed by you", managed: "NetBird, managed by ZeroHub", app: "The NetBird app" }[n.managed ? (from ?? "managed") : "app"]} />
        <Fact name="Address" value={ip(on ? n.address : null)} />
        <Fact name="Interface" value={n.interface ?? "–"} />
        <Fact name="WireGuard port" value={n.wg_port?.toString() ?? "–"} />
        <Fact name="Traffic" value={on ? `↓ ${rate(n.rx_rate)} ↑ ${rate(n.tx_rate)}` : "–"} />
      </div>
      {n.state === "error" && <ProblemCard network={n} />}
      {!halted && <HeldCard network={n} />}
      <Tabs.Root defaultValue="peers" className="tab">
        <Tabs.List className="tabs" aria-label="Network">
          <Tabs.Trigger value="peers">Peers</Tabs.Trigger>
          <Tabs.Trigger value="resources">Resources</Tabs.Trigger>
          <Tabs.Trigger value="options">Options</Tabs.Trigger>
        </Tabs.List>
        <Tabs.Content value="peers">{peers ? nothing(peers) : <Peers network={n} wide={wide} />}</Tabs.Content>
        <Tabs.Content value="resources">
          {resources ? nothing(resources) : (
            <div className="card">
              {routes.map((r) => (
                <SettingRow key={r.id} name={r.id} note={`${destination(r)}${r.via ? `, through ${r.via}` : ""}`}>
                  <Switch
                    disabled={halted || !n.managed} on={r.enabled} hue={n.hue} label={r.id}
                    onChange={(enabled) => run(api.change({ cmd: "set_route", id: n.id, route: r.id, enabled }))}
                  />
                </SettingRow>
              ))}
            </div>
          )}
        </Tabs.Content>
        <Tabs.Content value="options" className="tab">{n.managed ? <>
          <div className="card">
            {OPTIONS.map(([key, name, note]) => (
              <SettingRow key={key} name={name} note={note}>
                <Switch
                  disabled={halted} on={n.options[key]} hue={n.hue} label={name}
                  onChange={(value) => run(api.change({ cmd: "set_options", id: n.id, options: { ...n.options, [key]: value } }))}
                />
              </SettingRow>
            ))}
          </div>
          <div className="row" style={{ justifyContent: "space-between", gap: 16 }}>
            <span className="dim">Removing a network deletes its keys and settings from this device.</span>
            <Button kind="danger" disabled={halted} onClick={() => remove(n.id)}>Remove network</Button>
          </div>
        </> : <Nothing title="Set up in the NetBird app" body="ZeroHub only turns this network on and off. Change its settings and routes in the NetBird app." />}
        </Tabs.Content>
      </Tabs.Root>
    </div>
  );
}
