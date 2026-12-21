import React from "react";
import { createRoot } from "react-dom/client";
import { StudioApp } from "./StudioApp";
import { createFixtureServices } from "./fixture-services";

const root = document.getElementById("root");
if (!root) throw Error("Missing browser fixture root");
const marker = document.createElement("aside");
marker.setAttribute("role", "status");
marker.textContent = "BROWSER FIXTURE · synthetic Core · native GGUF unavailable";
Object.assign(marker.style, {
  position: "fixed", right: "12px", top: "8px", zIndex: "9999",
  font: "11px system-ui", padding: "5px 9px",
  border: "1px solid #57616d", borderRadius: "6px",
  color: "#e5eef8", background: "#142235",
});
document.body.appendChild(marker);
createRoot(root).render(<StudioApp services={createFixtureServices()}/>);
