import { skinProfiles } from "../../../../packages/visual/skin/profiles.mjs";
import type { Config } from "../../../../packages/visual/runtime.mjs";

/** Compare every Desktop v1 skin field, independent of object key order. */
export function sameSkin(a: Config["skin"], b: Config["skin"]): boolean {
  const keys = Object.keys(a.palette) as (keyof typeof a.palette)[];
  return a.name === b.name && a.scheme === b.scheme && a.font === b.font &&
    a.fontSize === b.fontSize && a.motion === b.motion && a.density === b.density &&
    keys.length === Object.keys(b.palette).length &&
    keys.every(key => Object.hasOwn(b.palette, key) && a.palette[key] === b.palette[key]);
}

export function SkinProfiles({ draft, choose }: { draft: Config, choose: (profileId: string) => void }) {
  return <>{skinProfiles.map(profile => {
    const skin = profile.skin;
    const p = skin.palette;
    const selected = sameSkin(skin, draft.skin);
    return <button type="button" className="skin-card" aria-pressed={selected}
      key={profile.id} data-profile-id={profile.id} onClick={() => choose(profile.id)}>
      <div className="mini-skin" style={{background: p.bg}}>
        {[p.panel, p.accent, p.text, p.ok].map((color, i) => <i key={i} style={{background: color}}/>)}
      </div>
      <b>{skin.name}</b>
      <small>{profile.description}</small>
    </button>;
  })}</>;
}
