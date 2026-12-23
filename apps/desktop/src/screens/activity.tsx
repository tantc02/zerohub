import { ToggleGroup } from "radix-ui";
import { useState } from "react";
import { time } from "../lib/format";
import { noEvents } from "../lib/nodata";
import type { Network } from "../lib/types";
import { useApp } from "../ui/app";
import { Dot } from "../ui/controls";
import { Nothing } from "./empty";

export function Activity({ networks, rail }: { networks: Network[]; rail: boolean }) {
  const { snap } = useApp();
  const [picked, setFilter] = useState("all");
  const by = new Map(networks.map((n) => [n.id, n]));
  // The picked network can be removed in the meantime.
  const filter = by.has(picked) ? picked : "all";
  const events = snap.overview.events.filter((e) => by.has(e.network) && (filter === "all" || filter === e.network));
  const widths = rail ? ["22%", "34%", "44%"] : ["13%", "26%", "61%"];
  return (
    <div className="page" style={{ gap: 0 }}>
      <ToggleGroup.Root type="single" className="chips" aria-label="Filter by network" value={filter} onValueChange={(v) => v && setFilter(v)}>
        <ToggleGroup.Item className="btn" value="all">All</ToggleGroup.Item>
        {networks.map((n) => <ToggleGroup.Item key={n.id} className="btn" value={n.id}>{n.name}</ToggleGroup.Item>)}
      </ToggleGroup.Root>
      {events.length === 0 ? (
        <Nothing {...noEvents(by.get(filter)?.name)} action={filter === "all" ? undefined : "Show all networks"} onAction={() => setFilter("all")} />
      ) : <table className="table">
        <thead>
          <tr>{["Time", "Network", "Event"].map((h, i) => <th key={h} scope="col" style={{ width: widths[i] }}>{h}</th>)}</tr>
        </thead>
        <tbody>
          {events.map((e, i) => {
            const n = by.get(e.network)!;
            return (
              <tr key={events.length - i}>
                <td className="dim" style={{ height: 46 }}>{time(e.at)}</td>
                <td><div className="row" style={{ gap: 8 }}><Dot tiny hue={n.hue} state /><span className="clip">{n.name}</span></div></td>
                <td className="selectable">{e.message}</td>
              </tr>
            );
          })}
        </tbody>
      </table>}
    </div>
  );
}
