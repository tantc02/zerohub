import { ToggleGroup } from "radix-ui";
import type { CSSProperties } from "react";
import type { Settings as Values } from "../lib/types";
import { useApp } from "../ui/app";
import { Segments, SettingRow, Switch } from "../ui/controls";

const box = (left: number, top: number, width: number, height: number, background: string, borderRadius: number | string): CSSProperties =>
  ({ left, top, width, height, background, borderRadius });
const LINES = ["#0090ff", "#f76b15", "#12a594"];

function Thumb({ theme }: { theme: Values["theme"] }) {
  const dark = theme === "dark";
  const [desk, pane, side, text] = dark ? ["#1a2026", "#262b31", "#3a4149", "#dfe2e6"] : ["#a9cbd8", "#f8fafb", "#dfe7ec", "#3a4149"];
  return (
    <span aria-hidden className="thumb" style={{ background: desk }}>
      <span style={box(20, 18, 170, 110, pane, 9)} />
      <span style={box(24, 22, 42, 100, side, 6)} />
      <span style={box(76, 32, 60, 5, text, 3)} />
      {LINES.map((c, i) => <span key={c} style={box(76, 48 + 12 * i, 78, 4, c, 3)} />)}
      {theme === "system" && (
        <span style={{ right: 0, top: 0, width: "50%", height: 104, overflow: "hidden", background: "#1a2026" }}>
          <span style={box(0, 18, 90, 110, "#262b31", 0)} />
          {LINES.map((c, i) => <span key={c} style={box(0, 48 + 12 * i, 70, 4, c, "0 3px 3px 0")} />)}
        </span>
      )}
    </span>
  );
}

export function Settings() {
  const { api, snap, run } = useApp();
  const { settings: s, platform } = snap;
  const mac = platform === "macos";
  const set = (change: Partial<Values>) => run(api.setSettings({ ...s, ...change }));
  return (
    <div className="page">
      <div>
        <h2 style={{ marginBottom: 10, fontSize: 13, fontWeight: 600 }}>Theme</h2>
        <ToggleGroup.Root type="single" className="themes" aria-label="Theme" value={s.theme} onValueChange={(v) => v && set({ theme: v as Values["theme"] })}>
          {(["system", "light", "dark"] as const).map((theme) => (
            <ToggleGroup.Item key={theme} value={theme}>
              <Thumb theme={theme} />
              {{ system: "System", light: "Light", dark: "Dark" }[theme]}
            </ToggleGroup.Item>
          ))}
        </ToggleGroup.Root>
      </div>
      <div className="card">
        <SettingRow tall name="Window material" note="How much of your desktop shows through">
          <Segments
            label="Window material" value={s.material} onChange={(material) => set({ material })}
            options={[{ value: "clear", label: "Clear" }, { value: "regular", label: "Regular" }, { value: "solid", label: "Solid" }]}
          />
        </SettingRow>
        <SettingRow tall name="Density" note="Row height in lists">
          <Segments
            label="Density" value={s.density} onChange={(density) => set({ density })}
            options={[{ value: "comfortable", label: "Comfortable" }, { value: "compact", label: "Compact" }]}
          />
        </SettingRow>
        {/* macOS draws floating controls with blur and a rim, there is nothing to switch. */}
        {!mac && (
          <SettingRow tall name="Refraction" note="Bend light through floating controls. Off when your system reduces transparency.">
            <Switch
              label="Refraction" on={s.refraction && !snap.reduce_transparency} disabled={snap.reduce_transparency}
              onChange={(refraction) => set({ refraction })}
            />
          </SettingRow>
        )}
      </div>
      <div>
        <h2 style={{ marginBottom: 10, fontSize: 13, fontWeight: 600 }}>General</h2>
        <div className="card">
          <SettingRow name={mac ? "Open at login" : "Start with Windows"} note="Networks reconnect in the background">
            <Switch label="Open at login" on={snap.launch_at_login} onChange={(on) => run(api.setLaunchAtLogin(on))} />
          </SettingRow>
          <SettingRow name={mac ? "Show in menu bar" : "Show in system tray"} note="Switch networks without opening the window">
            <Switch label="Show in menu bar" on={s.tray} onChange={(tray) => set({ tray })} />
          </SettingRow>
          <SettingRow name="Notify me" note="When a sign-in expires or a network can’t stay on">
            <Switch label="Notify me" on={s.notify} onChange={(notify) => set({ notify })} />
          </SettingRow>
        </div>
      </div>
    </div>
  );
}
