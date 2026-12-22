// Shared pure validation helpers for skin and studio configuration schemas. No DOM, React, IPC or storage.
function lum(s){const c=s.match(/[0-9a-f]{2}/gi).map(x=>parseInt(x,16)/255).map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4);return c[0]*.2126+c[1]*.7152+c[2]*.0722;}
export function contrast(a,b){const x=lum(a),y=lum(b);return (Math.max(x,y)+.05)/(Math.min(x,y)+.05);}
export function isHexColor(v){return typeof v==='string'&&/^#[0-9a-f]{6}$/i.test(v);}
export function exactKeys(x,keys){return !!x&&typeof x==='object'&&!Array.isArray(x)&&Object.keys(x).length===keys.length&&keys.every(k=>Object.hasOwn(x,k));}
