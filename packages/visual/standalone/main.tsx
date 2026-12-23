import React from "react";
import { createRoot } from "react-dom/client";
import { Roadmap } from "../../../apps/desktop/src/visual/Roadmap";
import { RenderMonitor } from "../../../apps/desktop/src/visual/RenderMonitor";
createRoot(document.getElementById("root")!).render(<main>
<h1>drmVisual Studio</h1><p>Автономная среда разработки · без Core · демонстрационный режим</p>
<RenderMonitor ram={null} sample={null} mode="adaptive"/>
<Roadmap/>
</main>);
