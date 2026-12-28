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

export type SkinPreviewMetrics = { ram?: string | null; vram?: string | null; ramPercent?: number | null; vramPercent?: number | null };

export function meterFraction(value: number | null | undefined): number | null {
  return typeof value === "number" && Number.isFinite(value) && value >= 0 ? Math.min(1, value) : null;
}

export function SkinProfiles({ draft, choose, metrics }: { draft: Config, choose: (profileId: string) => void, metrics?: SkinPreviewMetrics }) {
  return <>{skinProfiles.map(profile => {
    const skin = profile.skin;
    const p = skin.palette;
    const selected = sameSkin(skin, draft.skin);
    const themeMatch = sameSkin(skin, { ...draft.skin, motion: skin.motion });
    return <button type="button" className="skin-card" aria-pressed={selected} data-theme-match={themeMatch} data-motion={draft.skin.motion ? "enabled" : "disabled"}
      key={profile.id} data-profile-id={profile.id} onClick={() => choose(profile.id)}>
      <div className={metrics ? "mini-skin has-live-meters" : "mini-skin"} data-testid={`mini-skin-${profile.id}`} style={{background: p.bg}}>
        {[p.panel, p.accent, p.text, p.ok].map((color, i) => <i key={i} style={{background: color}}/>)}
        {metrics && <span className="mini-live-meters" data-testid={`live-meters-${profile.id}`}>
          <span className="mini-meter-label">RAM {metrics.ram ?? "—"}</span>
          <span className="mini-meter" aria-hidden="true">{meterFraction(metrics.ramPercent) !== null && <span style={{width: `${meterFraction(metrics.ramPercent)! * 100}%`}}/>}</span>
          <span className="mini-meter-label">VRAM {metrics.vram ?? "—"}</span>
          <span className="mini-meter" aria-hidden="true">{meterFraction(metrics.vramPercent) !== null && <span style={{width: `${meterFraction(metrics.vramPercent)! * 100}%`}}/>}</span>
        </span>}
      </div>
      <b>{skin.name}</b>
      <small>{profile.description}</small>
    </button>;
  })}</>;
}
