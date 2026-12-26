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
  }, "mono"))
]);

export function applySkinProfile(config, id) {
  const selected = skinProfiles.find(item => item.id === id);
  if (!selected) throw Error("Unknown skin profile");
  return validateConfig({ ...config, skin: structuredClone(selected.skin) });
}
