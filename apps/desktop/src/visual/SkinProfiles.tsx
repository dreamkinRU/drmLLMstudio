import cyber from "../../../../packages/visual/themes/palette.drmskin";
import terminal from "../../../../packages/visual/themes/terminal.drmskin";
import { fresh, importConfig } from "../../../../packages/visual/runtime.mjs";
import type { Config } from "../../../../packages/visual/runtime.mjs";

const profiles = [cyber, terminal].map(raw => ({
  raw, skin: importConfig(raw, fresh()).skin
}));

export function SkinProfiles({ draft, choose }: { draft: Config, choose: (raw: string) => void }) {
  return <>{profiles.map(({raw, skin}) => {
    const p = skin.palette;
    const selected = skin.name === draft.skin.name && skin.scheme === draft.skin.scheme &&
      Object.entries(p).every(([key, color]) => draft.skin.palette[key as keyof typeof p] === color);
    return <button type="button" className="skin-card" aria-pressed={selected}
      key={skin.name} onClick={() => choose(raw)}>
      <div className="mini-skin" style={{background: p.bg}}>
        {[p.panel, p.accent, p.text, p.ok].map((color, i) => <i key={i} style={{background: color}}/>)}
      </div>
      <b>{skin.name}</b>
      <small>{skin.font === "mono" ? "Зелёный терминал" : "Фиолетовый акцент"}</small>
    </button>;
  })}</>;
}
