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

function profile(id, name, description, skin) {
  const config = validateConfig({ ...fresh(), skin });
  return Object.freeze({
    id,
    name,
    description,
    raw: exportConfig(config, "skin"),
    skin: Object.freeze({
      ...config.skin,
      palette: Object.freeze({ ...config.skin.palette })
    })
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
  profile("minimal-studio", "Minimal Studio", "Студия · светлая · нейтральный акцент", customSkin("Minimal Studio", {
    bg: "#f6f7f9", panel: "#ffffff", text: "#1c2430", muted: "#66707e",
    accent: "#3b6ea5", ok: "#1e7a4f", warn: "#9a6206", error: "#b02a2a"
  }, "sans")),
  profile("command-center", "Command Center", "Командный центр · тёмный · янтарный акцент", customSkin("Command Center", {
    bg: "#0d0f12", panel: "#1a1e24", text: "#eceff3", muted: "#8b94a1",
    accent: "#f0b429", ok: "#4fd1a5", warn: "#f0b429", error: "#ef6a6a"
  }, "mono")),
  profile("aurora", "Aurora", "Аврора · градиентный акцент · без засечек", customSkin("Aurora", {
    bg: "#0a1024", panel: "#141b3a", text: "#eaf0ff", muted: "#9aa8d0",
    accent: "#7aa2ff", ok: "#6ee7c8", warn: "#ffd479", error: "#ff8fa3"
  }, "sans"))
]);

export function applySkinProfile(config, id) {
  const selected = skinProfiles.find(item => item.id === id);
  if (!selected) throw Error("Unknown skin profile");
  return validateConfig({ ...config, skin: structuredClone(selected.skin) });
}
