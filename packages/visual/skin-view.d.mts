import type { Config, Palette } from "./runtime.mjs";
type Variable = `--${keyof Palette | "font" | "font-size" | "padding" | "radius"}`;
export function skinVariables(config: Pick<Config, "skin" | "component">): Record<Variable, string>;
