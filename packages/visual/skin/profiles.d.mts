import type { Config, Skin } from "../runtime.mjs";

export interface SkinProfile {
  readonly id: string;
  readonly name: string;
  readonly description: string;
  readonly raw: string;
  readonly skin: Skin;
}

export const skinProfiles: readonly SkinProfile[];
export function applySkinProfile(config: Config, id: string): Config;
