import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import MiniPlayer from "./views/MiniPlayer";
import { applyCachedTheme } from "./lib/settings";
import "./App.css";

applyCachedTheme();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {getCurrentWindow().label === "mini" ? <MiniPlayer /> : <App />}
  </React.StrictMode>,
);
