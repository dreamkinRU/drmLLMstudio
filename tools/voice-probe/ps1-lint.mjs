// ps1-lint.mjs — pragmatic PS 5.1 compatibility scanner for .ps1 fixtures.
// Flags syntax that PARSES ONLY in PowerShell 7+ and therefore breaks the whole
// script on Windows PowerShell 5.1 (ParserError kills the file before line 1):
//   ternary  ? :   (bare `?` in code),  null-coalescing `??` / `??=`,
//   null-conditional `?.`,  pipeline chain operators `&&` / `||`,
//   and the PS6+ switch `-AsHashtable`.
// Strings ('..' with '' escape, ".." with `"/"" escape) and comments
// (# line, <# #> block, @".."@ / @'..'@ here-strings) are stripped first, so
// `?` inside phrase text (e.g. 'Какая погода?') is NOT flagged.

const FLAGS = [
  { re: /\?\?=/, token: '??=' },
  { re: /\?\?/, token: '??' },
  { re: /\?\./, token: '?.' },
  { re: /&&/, token: '&&' },
  { re: /\|\|/, token: '||' },
  { re: /\?/, token: '? :' },
  { re: /-AsHashtable\b/, token: '-AsHashtable' },
];

// Strip comments/strings, returning code-only text (newlines preserved so
// line numbers stay aligned with the original file).
export function stripToCode(src) {
  let out = '';
  let i = 0, line = 1;
  const n = src.length;
  let state = 'code'; // code | sq | dq | block | hereDq | hereSq
  let hereTerm = null;
  const atLineStart = () => {
    // true if everything since last newline in `out` is empty
    const idx = out.lastIndexOf('\n');
    return out.slice(idx + 1).length === 0;
  };
  while (i < n) {
    const c = src[i];
    if (c === '\n') line++;
    if (state === 'code') {
      if (c === '#') { // line comment
        while (i < n && src[i] !== '\n') { out += ' '; i++; }
        continue;
      }
      if (c === '<' && src[i + 1] === '#') { state = 'block'; out += '  '; i += 2; continue; }
      if (c === "'") { state = 'sq'; out += ' '; i++; continue; }
      if (c === '"') { state = 'dq'; out += ' '; i++; continue; }
      if (c === '@' && (src[i + 1] === '"' || src[i + 1] === "'")) {
        // here-string opener: rest of line must be whitespace only
        let j = i + 2;
        while (j < n && src[j] !== '\n' && (src[j] === ' ' || src[j] === '\t' || src[j] === '\r')) j++;
        if (j >= n || src[j] === '\n') {
          state = src[i + 1] === '"' ? 'hereDq' : 'hereSq';
          hereTerm = src[i + 1] + '@';
          out += '   '; i += 2; continue;
        }
      }
      out += c; i++; continue;
    }
    if (state === 'block') {
      if (c === '#' && src[i + 1] === '>') { state = 'code'; out += '  '; i += 2; continue; }
      out += c === '\n' ? '\n' : ' '; if (c === '\n') line++; i++; continue;
    }
    if (state === 'sq') {
      if (c === "'" && src[i + 1] === "'") { out += '  '; i += 2; continue; }
      if (c === "'") { state = 'code'; out += ' '; i++; continue; }
      out += c === '\n' ? '\n' : ' '; if (c === '\n') line++; i++; continue;
    }
    if (state === 'dq') {
      if (c === '`') { out += '  '; i += 2; continue; } // backtick escape
      if (c === '"' && src[i + 1] === '"') { out += '  '; i += 2; continue; } // "" escape
      if (c === '"') { state = 'code'; out += ' '; i++; continue; }
      out += c === '\n' ? '\n' : ' '; if (c === '\n') line++; i++; continue;
    }
    // here-string body: ends when a line STARTS with the terminator ("@ or '@)
    if (state === 'hereDq' || state === 'hereSq') {
      if (atLineStart() && src.startsWith(hereTerm, i)) {
        state = 'code'; out += '  '; i += 2; continue;
      }
      out += c === '\n' ? '\n' : ' '; if (c === '\n') line++; i++; continue;
    }
  }
  return out;
}

export function lintPs1(source, fileName = '<ps1>') {
  const code = stripToCode(source);
  const lines = code.split('\n');
  const violations = [];
  lines.forEach((text, idx) => {
    for (const { re, token } of FLAGS) {
      let m;
      re.lastIndex = 0;
      while ((m = re.exec(text)) !== null) {
        violations.push({ file: fileName, line: idx + 1, col: m.index + 1, token, snippet: source.split('\n')[idx].trim().slice(0, 120) });
        if (re.global === false) break;
      }
    }
  });
  return violations;
}

export function isAscii(buf) {
  for (let i = 0; i < buf.length; i++) if (buf[i] > 0x7f) return false;
  return true;
}
