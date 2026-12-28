import { contrast, isHexColor } from "./skin/shared.mjs";

export const contrastForegrounds = Object.freeze(["text", "muted", "accent", "ok", "warn", "error"]);
export const contrastBackgrounds = Object.freeze(["bg", "panel"]);

function channels(color) {
  if (!isHexColor(color)) throw Error("Contrast color must be #RRGGBB");
  return [1, 3, 5].map(index => Number.parseInt(color.slice(index, index + 2), 16));
}

function hex(values) {
  return "#" + values.map(value => Math.max(0, Math.min(255, Math.round(value))).toString(16).padStart(2, "0")).join("");
}

function mix(foreground, target, step) {
  const from = channels(foreground);
  const to = channels(target);
  return hex(from.map((value, index) => value + (to[index] - value) * step / 256));
}

export function minimumContrast(palette) {
  let minimum = null;
  for (const background of contrastBackgrounds) {
    for (const foreground of contrastForegrounds) {
      channels(palette[foreground]);
      channels(palette[background]);
      const ratio = contrast(palette[foreground], palette[background]);
      if (!minimum || ratio < minimum.ratio) minimum = { foreground, background, ratio };
    }
  }
  if (!minimum) throw Error("Contrast palette is empty");
  return minimum;
}

export function suggestContrastColor(foreground, background, minContrast = 4.5) {
  channels(foreground);
  channels(background);
  if (!Number.isFinite(minContrast) || minContrast < 1 || minContrast > 21) throw Error("Invalid contrast threshold");
  const ratio = contrast(foreground, background);
  if (ratio >= minContrast) return { color: foreground, ratio, changed: false };
  const white = "#ffffff";
  const black = "#000000";
  const target = contrast(white, background) >= contrast(black, background) ? white : black;
  if (contrast(target, background) < minContrast) throw Error("Contrast threshold is unreachable for this background");
  for (let step = 1; step <= 256; step += 1) {
    const color = mix(foreground, target, step);
    const suggestedRatio = contrast(color, background);
    if (suggestedRatio >= minContrast) return { color, ratio: suggestedRatio, changed: true };
  }
  return { color: target, ratio: contrast(target, background), changed: true };
}

export function contrastFixes(palette, minContrast = 4.5) {
  if (!Number.isFinite(minContrast) || minContrast < 1 || minContrast > 21) throw Error("Invalid contrast threshold");
  const fixes = [];
  for (const background of contrastBackgrounds) {
    for (const foreground of contrastForegrounds) {
      channels(palette[foreground]);
      channels(palette[background]);
      const ratio = contrast(palette[foreground], palette[background]);
      if (ratio >= minContrast) continue;
      const suggestion = suggestContrastColor(palette[foreground], palette[background], minContrast);
      fixes.push({
        foreground,
        background,
        ratio,
        color: suggestion.color,
        suggestedRatio: suggestion.ratio,
        note: `Авто-fix note: ${foreground}/${background} ${ratio.toFixed(2)} < ${minContrast}. Предложение ${suggestion.color} (${suggestion.ratio.toFixed(2)}); цвет не применён автоматически.`,
      });
    }
  }
  return fixes;
}
