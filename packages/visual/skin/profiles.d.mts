import type { Config, Skin } from "../runtime.mjs";

export interface SkinProfile {
  readonly id: string;
  readonly name: string;
  readonly description: string;
  readonly raw: string;
  readonly skin: Skin;
  readonly layout?: { workspace: Config["workspace"]; component: Config["component"] };
}

export const skinProfiles: readonly SkinProfile[];
export function applySkinProfile(config: Config, id: string): Config;
