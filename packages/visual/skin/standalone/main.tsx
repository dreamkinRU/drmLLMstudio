import React, { useState } from "react";
import { createRoot } from "react-dom/client";
import { SkinStudio } from "../SkinStudio";
import { fresh } from "../../runtime.mjs";
import type { Config } from "../../runtime.mjs";
function App() {
  const [active, setActive] = useState<Config>(() => fresh());
  return <main><p>Автономная среда разработки · демонстрационные данные · без Core</p>
    <p>Применённая тема: {active.skin.name}</p>
    <SkinStudio initial={active} onApply={setActive}/>
  </main>;
}
createRoot(document.getElementById("root")!).render(<App/>);
