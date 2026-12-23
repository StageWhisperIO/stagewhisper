import React from "react";
import ReactDOM from "react-dom/client";
import "../index.css";
import { PanelGrips } from "@/components/panel-grips";
import { SessionPanel } from "@/components/session-panel";
import { followPanelZoom } from "../lib/panel-surface";
import { reportWebviewMounted } from "../lib/report-mounted";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <SessionPanel />
    <PanelGrips />
  </React.StrictMode>,
);

followPanelZoom();
reportWebviewMounted();
