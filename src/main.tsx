import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./design/tokens.css";
import "./design/base.css";
import "./design/glass.css";
import "./design/components.css";
import "./design/layout.css";
import "./design/features.css";
import "./design/chrome.css";
import "./design/assistant.css";
import "./design/tasks.css";
import "./design/ideas.css";
import "./design/dashboard.css";
import "./design/dev.css";
import "./design/graph.css";
import { App } from "./app/App";

// The native context menu (reload, inspect) is not part of the product.
if (import.meta.env.PROD) {
  window.addEventListener("contextmenu", (e) => {
    const t = e.target as HTMLElement;
    if (!t.closest("input, textarea, [contenteditable='true']"))
      e.preventDefault();
  });
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
