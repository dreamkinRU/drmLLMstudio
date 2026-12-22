import React from "react";
import { createRoot } from "react-dom/client";
import { StudioApp } from "./StudioApp";
import { nativeChatServices } from "./adapters/native-services";
const root=document.getElementById("root");
if(!root)throw Error("Missing root");
createRoot(root).render(<StudioApp services={nativeChatServices}/>);
