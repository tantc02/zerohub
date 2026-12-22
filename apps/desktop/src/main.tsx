import { Toast, Tooltip } from "radix-ui";
import { StrictMode, useEffect } from "react";
import { createRoot } from "react-dom/client";
import { type Backend, backend } from "./lib/api";
import { MainWindow } from "./main-window";
import "./styles.css";
import { TrayPanel } from "./tray-panel";
import { Themed, useSnapshot } from "./ui/app";

function Root({ api }: { api: Backend }) {
  const snap = useSnapshot(api);
  const loaded = snap !== null;
  useEffect(() => {
    if (loaded && api.label === "main") void api.ready();
  }, [api, loaded]);
  if (!snap) return null;
  return (
    <Themed snap={snap}>
      <Tooltip.Provider delayDuration={400}>
        <Toast.Provider>{api.label === "tray" ? <TrayPanel api={api} snap={snap} /> : <MainWindow api={api} snap={snap} />}</Toast.Provider>
      </Tooltip.Provider>
    </Themed>
  );
}

const api = await backend();
if (!import.meta.env.DEV) addEventListener("contextmenu", (e) => e.preventDefault());
createRoot(document.getElementById("root")!).render(<StrictMode><Root api={api} /></StrictMode>);
