import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { HashRouter } from "react-router";
import App from "@/App";
import { hardenProductionWindow } from "@/lib/hardening";
import "@/globals.css";

hardenProductionWindow();

const container = document.getElementById("root");
if (container) {
  createRoot(container).render(
    <StrictMode>
      <HashRouter>
        <App />
      </HashRouter>
    </StrictMode>,
  );
}
