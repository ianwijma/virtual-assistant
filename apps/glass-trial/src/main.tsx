import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { startHud } from "./trial/hud";
import "./trial.css";

startHud();
const root = document.getElementById("root");
if (root)
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
