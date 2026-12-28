import { auditConfig, geometryAudit, fresh, validateConfig, validateSkin } from "./runtime.mjs";
import { skinProfiles } from "./skin/profiles.mjs";
import { contrastFixes, minimumContrast } from "./contrast-fix.mjs";

export const registry = Object.freeze([
  Object.freeze({ id: "CORE-SCHEMA", tier: "core", severity: "CRITICAL", fix: "Восстановить допустимую конфигурацию" }),
  Object.freeze({ id: "CORE-CONTRAST", tier: "core", severity: "CRITICAL", fix: "Настроить контраст семантического текста и фона" }),
  Object.freeze({ id: "DEFAULT-OVERFLOW", tier: "default", severity: "ERROR", fix: "Увеличить доступную ширину или включить перенос текста" }),
  Object.freeze({ id: "CUSTOM-CONTRAST", tier: "custom", severity: "WARNING", fix: "Повысить контраст до выбранного порога" }),
]);

export function runRules(config, rects = []) {
  try {
    return [...auditConfig(config), ...geometryAudit(rects)];
  } catch (error) {
    return [{ id: "CORE-SCHEMA", severity: "CRITICAL", message: error instanceof Error ? error.message : "Недопустимая схема" }];
  }
}

export function runPresetRules(presets = skinProfiles) {
  if (!Array.isArray(presets)) throw Error("Presets must be an array");
  return presets.map(profile => {
    if (!profile || typeof profile.id !== "string" || typeof profile.name !== "string") throw Error("Invalid skin profile");
    const config = validateConfig({ ...fresh(), skin: structuredClone(profile.skin), ...(profile.layout ?? {}) });
    const findings = runRules(config);
    const fixes = contrastFixes(config.skin.palette, config.rules.minContrast);
    return {
      id: profile.id,
      name: profile.name,
      findings,
      minimum: minimumContrast(config.skin.palette),
      fixes,
      status: findings.length === 0 && fixes.length === 0 ? "PASS" : "FAIL",
    };
  });
}

export function contrastFixesFor(config) {
  const skin = validateSkin(config.skin);
  return contrastFixes(skin.palette, config.rules?.minContrast ?? 4.5);
}

export function validateRegistry(r = registry) {
  return Array.isArray(r) && r.length === registry.length && new Set(r.map(x => x.id)).size === r.length && registry.every(x => r.some(y => y.id === x.id && y.tier === x.tier && y.severity === x.severity && typeof y.fix === "string" && y.fix.length > 0));
}

export const severities = Object.freeze(["INFO", "SUGGESTION", "WARNING", "ERROR", "CRITICAL"]);

export function filterBySeverity(items, severity = "ALL") {
  if (!Array.isArray(items)) throw Error("Rules must be an array");
  if (severity === "ALL") return [...items];
  if (!severities.includes(severity)) throw Error("Unknown severity");
  return items.filter(item => item && item.severity === severity);
}
