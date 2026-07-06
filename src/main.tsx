import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles.css";

// Desktop app: suppress the webview's native context menu (Back/Reload/...).
// Components with their own context menus stop propagation before this fires.
document.addEventListener("contextmenu", (event) => {
  event.preventDefault();
});

const root = document.getElementById("root");
if (!root) {
  throw new Error("Root element #root not found");
}

ReactDOM.createRoot(root).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
