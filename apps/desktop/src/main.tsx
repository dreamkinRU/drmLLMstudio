import React from "react";
import { createRoot } from "react-dom/client";
import { StudioApp } from "./StudioApp";
const root=document.getElementById("root");
if(!root)throw Error("Missing root");
createRoot(root).render(<StudioApp/>);
