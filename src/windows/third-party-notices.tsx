import React from "react";
import ReactDOM from "react-dom/client";
import "../index.css";
import "@/i18n";
import { initTheme } from "@/hooks/useTheme";
import { ThirdPartyNoticesWindow } from "@/components/third-party-notices/notices-window";

initTheme();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ThirdPartyNoticesWindow />
  </React.StrictMode>,
);
