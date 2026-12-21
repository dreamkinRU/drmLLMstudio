import React from "react";
import { createRoot } from "react-dom/client";
import { StudioApp } from "./StudioApp";
import { createFixtureServices } from "./fixture-services";

const root = document.getElementById("root");
if (!root) throw Error("Missing browser fixture root");
createRoot(root).render(<StudioApp services={createFixtureServices()}/>);
