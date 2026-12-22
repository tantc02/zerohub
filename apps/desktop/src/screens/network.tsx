import { Tabs } from "radix-ui";
import { connection, destination, ip, isExit, online, rate } from "../lib/format";
import type { Network as Net, Options } from "../lib/types";
import { useApp } from "../ui/app";
import { Button, Dot, hueStyle, SettingRow, Switch, Tip } from "../ui/controls";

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
  const on = n.state === "connected";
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
                <Dot tiny hue={online(p) && on ? n.hue : "gray"} state={online(p) && on} />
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

export function NetworkPage({ network: n, wide }: { network: Net; wide: boolean }) {
  const { api, run } = useApp();
  const on = n.state === "connected";
  const routes = n.routes.filter((r) => !isExit(r));
  return (
    <div className="page" style={{ gap: 18, ...hueStyle(n.hue) }}>
      <div className="card facts">
        <Fact name="Provider" value="NetBird" />
        <Fact name="Address" value={ip(on ? n.address : null)} />
        <Fact name="Interface" value={n.interface ?? "–"} />
        <Fact name="WireGuard port" value={n.wg_port?.toString() ?? "–"} />
        <Fact name="Traffic" value={on ? `↓ ${rate(n.rx_rate)} ↑ ${rate(n.tx_rate)}` : "–"} />
      </div>
      <Tabs.Root defaultValue="peers" className="tab">
        <Tabs.List className="tabs" aria-label="Network">
          <Tabs.Trigger value="peers">Peers</Tabs.Trigger>
          <Tabs.Trigger value="resources">Resources</Tabs.Trigger>
          <Tabs.Trigger value="options">Options</Tabs.Trigger>
        </Tabs.List>
        <Tabs.Content value="peers"><Peers network={n} wide={wide} /></Tabs.Content>
        <Tabs.Content value="resources">
          {routes.length > 0 && (
            <div className="card">
              {routes.map((r) => (
                <SettingRow key={r.id} name={r.id} note={`${destination(r)}${r.via ? `, through ${r.via}` : ""}`}>
                  <Switch
                    on={r.enabled} hue={n.hue} label={r.id}
                    onChange={(enabled) => run(api.change({ cmd: "set_route", id: n.id, route: r.id, enabled }))}
                  />
                </SettingRow>
              ))}
            </div>
          )}
        </Tabs.Content>
        <Tabs.Content value="options" className="tab">
          <div className="card">
            {OPTIONS.map(([key, name, note]) => (
              <SettingRow key={key} name={name} note={note}>
                <Switch
                  on={n.options[key]} hue={n.hue} label={name}
                  onChange={(value) => run(api.change({ cmd: "set_options", id: n.id, options: { ...n.options, [key]: value } }))}
                />
              </SettingRow>
            ))}
          </div>
          <div className="row" style={{ justifyContent: "space-between", gap: 16 }}>
            <span className="dim">Removing a network deletes its keys and settings from this device.</span>
            <Button kind="danger" onClick={() => run(api.removeNetwork(n.id))}>Remove network</Button>
          </div>
        </Tabs.Content>
      </Tabs.Root>
    </div>
  );
}
