import { applyPreset, exportConfig, fresh, validateConfig } from "../runtime.mjs";

function customSkin(name, palette, font) {
  return {
    ...fresh().skin,
    name,
    scheme: "custom",
    palette,
    font,
    fontSize: 14,
    density: "compact",
    motion: false
  };
}

function profile(id, name, description, skin, layout) {
  const config = validateConfig({ ...fresh(), skin, ...(layout ?? {}) });
  return Object.freeze({
    id,
    name,
    description,
    raw: exportConfig(config, "skin"),
    skin: Object.freeze({
      ...config.skin,
      palette: Object.freeze({ ...config.skin.palette })
    }),
    layout: layout ? Object.freeze({
      workspace: Object.freeze({ ...config.workspace }),
      component: Object.freeze({ ...config.component })
    }) : undefined
  });
}

export const skinProfiles = Object.freeze([
  profile("industrial", "Industrial Glass", "Промышленный · системный шрифт · компактная плотность", applyPreset(fresh(), "industrial").skin),
  profile("minimal", "Semantic Minimalism", "Минимализм · системный шрифт · нейтральная палитра", applyPreset(fresh(), "minimal").skin),
  profile("cyber", "Cyber Grid", "Кибер-сетка · без засечек · фиолетовый акцент", customSkin("Cyber Grid", {
    bg: "#080b19", panel: "#17162d", text: "#f2efff", muted: "#bab5df",
    accent: "#bf9fff", ok: "#70e7c2", warn: "#ffcd7a", error: "#ff9aaf"
  }, "sans")),
  profile("terminal", "Terminal Classic", "Терминал · моноширинный · зелёный акцент", customSkin("Terminal Classic", {
    bg: "#07110b", panel: "#102016", text: "#e4f6e8", muted: "#a5c9ab",
    accent: "#79ef8e", ok: "#82e5aa", warn: "#f1d78f", error: "#ffaaaa"
  }, "mono")),
  profile("minimal-studio", "Minimal Studio", "Студия · светлая · нейтральный акцент · просторная", customSkin("Minimal Studio", {
    bg: "#f6f7f9", panel: "#ffffff", text: "#1c2430", muted: "#66707e",
    accent: "#3b6ea5", ok: "#1e7a4f", warn: "#9a6206", error: "#b02a2a"
  }, "sans"), { workspace: { ...fresh().workspace, profile: "standard", hidden: ["plugins"] }, component: { cardPadding: 24, cardRadius: 16 } }),
  profile("command-center", "Command Center", "Командный центр · тёмный · янтарный акцент · диагностика", customSkin("Command Center", {
    bg: "#0d0f12", panel: "#1a1e24", text: "#eceff3", muted: "#8b94a1",
    accent: "#f0b429", ok: "#4fd1a5", warn: "#f0b429", error: "#ef6a6a"
  }, "mono"), { workspace: { ...fresh().workspace, profile: "diagnostics", hidden: [] }, component: { cardPadding: 8, cardRadius: 0 } }),
  profile("aurora", "Aurora", "Аврора · градиентный акцент · без засечек · компактно", customSkin("Aurora", {
    bg: "#0a1024", panel: "#141b3a", text: "#eaf0ff", muted: "#9aa8d0",
    accent: "#7aa2ff", ok: "#6ee7c8", warn: "#ffd479", error: "#ff8fa3"
  }, "sans"), { workspace: { ...fresh().workspace, profile: "compact", hidden: ["status"] }, component: { cardPadding: 8, cardRadius: 12 } })
]);

export function applySkinProfile(config, id) {
  const selected = skinProfiles.find(item => item.id === id);
  if (!selected) throw Error("Unknown skin profile");
  const next = { ...config, skin: { ...structuredClone(selected.skin), motion: config.skin.motion } };
  // A full skin preset also carries layout: workspace profile/panels and component metrics.
  if (selected.layout) {
    next.workspace = structuredClone(selected.layout.workspace);
    next.component = structuredClone(selected.layout.component);
  }
  return validateConfig(next);
}
