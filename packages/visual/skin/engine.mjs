// Standalone skin schema and palettes. No DOM, React, IPC or storage.
import {contrast,exactKeys,isHexColor} from "./shared.mjs";
export {contrast};
export const validKeys=exactKeys;
const palette={"bg":"#0b1421","panel":"#142235","text":"#e5eef8","muted":"#a8bbce","accent":"#48b7ff","ok":"#63dcb0","warn":"#ffca72","error":"#ff9a9a"};
const presets={"industrial":{"bg":"#0b1421","panel":"#142235","text":"#e5eef8","muted":"#a8bbce","accent":"#48b7ff","ok":"#63dcb0","warn":"#ffca72","error":"#ff9a9a"},"minimal":{"bg":"#10161d","panel":"#1c2630","text":"#edf1f5","muted":"#b2bdc7","accent":"#b0c6d9","ok":"#a9e3cb","warn":"#eed19a","error":"#ffb4b4"}};
export function validateSkin(s){if(!validKeys(s,["name","scheme","palette","font","fontSize","density","motion"]))throw Error("Некорректная схема скина");if(typeof s.name!=="string"||!s.name.trim()||s.name.length>80||!["industrial","minimal","custom"].includes(s.scheme)||!["system","sans","mono"].includes(s.font)||!Number.isInteger(s.fontSize)||s.fontSize<12||s.fontSize>22||!["compact","comfortable","spacious"].includes(s.density)||typeof s.motion!=="boolean")throw Error("Недопустимый параметр скина");if(!validKeys(s.palette,Object.keys(palette))||Object.values(s.palette).some(v=>!isHexColor(v)))throw Error("Палитра: только HEX #RRGGBB");return JSON.parse(JSON.stringify(s))}

export function presetSkin(skin, id) {
  if (!Object.hasOwn(presets, id)) throw Error("Unknown preset");
  return validateSkin({
    ...skin,
    name: id === "industrial" ? "Industrial Glass" : "Semantic Minimalism",
    scheme: id,
    palette: { ...presets[id] }
  });
}
