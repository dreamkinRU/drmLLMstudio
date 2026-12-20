// Map typed Visual state to the existing shell. Validation and audit stay at
// the import/apply boundary. A draft can be incomplete while being edited.
export function skinVariables({ skin, component }) {
  const p = skin.palette;
  const font = skin.font === "mono" ? "Consolas, monospace"
    : skin.font === "sans" ? "Arial, sans-serif" : "Segoe UI, system-ui, sans-serif";
  return {
    "--bg": p.bg, "--panel": p.panel, "--text": p.text, "--muted": p.muted,
    "--accent": p.accent, "--ok": p.ok, "--warn": p.warn, "--error": p.error,
    "--font-size": skin.fontSize + "px", "--font": font,
    "--padding": component.cardPadding + "px", "--radius": component.cardRadius + "px"
  };
}
