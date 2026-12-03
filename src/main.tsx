import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { applyTheme, readTheme } from "./theme";
import "./style.css";
import "./themes.css";
import "./NeonShell.css";
import "./NeonField.css";
import "./MoveCards.css";

applyTheme(readTheme());
ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
