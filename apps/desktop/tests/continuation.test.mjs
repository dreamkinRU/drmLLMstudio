import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import { build } from "esbuild";

// Run the actual TypeScript module, bundled without writing output to disk.
const compiled = await build({
  entryPoints: [fileURLToPath(new URL("../src/chat/continuation.ts", import.meta.url))],
  bundle: true,
  platform: "node",
  format: "esm",
  write: false,
  logLevel: "silent",
});
const { continuationPrompt } = await import(
  "data:text/javascript;base64," + Buffer.from(compiled.outputFiles[0].text).toString("base64")
);

const prefix = "Продолжи предыдущий ответ с места остановки, не повторяя написанное. Исходный вопрос: ";
const separator = "\nПоследний фрагмент ответа:\n";
const encode = (text) => new TextEncoder().encode(text).length;
const settings = (context, maxNewTokens = 512) => ({
  backend: "cpu", context, maxNewTokens, threads: 8, gpuLayers: 0,
  responseMode: "model_default",
});
function segments(prompt) {
  assert.ok(prompt.startsWith(prefix), "original prefix must be retained");
  const boundary = prompt.indexOf(separator, prefix.length);
  assert.notEqual(boundary, -1, "original separator must be retained");
  return {
    question: prompt.slice(prefix.length, boundary),
    answer: prompt.slice(boundary + separator.length),
  };
}
function assertNoBrokenSurrogates(text) {
  // Lone high/low UTF-16 surrogates must not arise from clipping emoji.
  for (let i = 0; i < text.length; i++) {
    const value = text.charCodeAt(i);
    if (value >= 0xd800 && value <= 0xdbff) {
      assert.ok(i + 1 < text.length, "no trailing high surrogate");
      const next = text.charCodeAt(++i);
      assert.ok(next >= 0xdc00 && next <= 0xdfff, "high surrogate has its low half");
    } else {
      assert.ok(value < 0xdc00 || value > 0xdfff, "no unpaired low surrogate");
    }
  }
}

test("Cyrillic is clipped on UTF-8 byte budget without changing the original suffix", () => {
  const question = "Расскажи о памяти и скорости";
  const answer = "Ответ про локальную модель. ".repeat(80);
  const config = settings(1400);
  const result = continuationPrompt(question, answer, config);
  assert.ok(result);
  const { question: actualQuestion, answer: tail } = segments(result);
  assert.equal(actualQuestion, question);
  assert.ok(answer.endsWith(tail));
  assert.ok(tail.length < answer.length);
  assert.ok(encode(result) <= config.context - config.maxNewTokens - 512);
});

test("emoji survive UTF-8 clipping without breaking UTF-16 pairs", () => {
  const question = "Какие признаки у модели? 🧠";
  const answer = "🧠🚀✨".repeat(90);
  const config = settings(1600);
  const result = continuationPrompt(question, answer, config);
  assert.ok(result);
  const { question: actualQuestion, answer: tail } = segments(result);
  assert.equal(actualQuestion, question);
  assert.ok(answer.endsWith(tail));
  assert.match(tail, /^(?:🧠|🚀|✨)+$/u);
  assertNoBrokenSurrogates(result);
  assert.ok(encode(result) <= config.context - config.maxNewTokens - 512);
});

test("empty and whitespace-only answers or questions cannot be continued", () => {
  assert.equal(continuationPrompt("Вопрос", "", settings(2048)), null);
  assert.equal(continuationPrompt("Вопрос", " \n ", settings(2048)), null);
  assert.equal(continuationPrompt("", "Ответ", settings(2048)), null);
  assert.equal(continuationPrompt(" \n ", "Ответ", settings(2048)), null);
});

test("TextEncoder boundary: a complete Cyrillic character fits but next does not", () => {
  const question = "Q";
  const available = 120;
  const maxNewTokens = 16;
  const config = settings(512 + maxNewTokens + encode(prefix + separator) + available, maxNewTokens);
  const result = continuationPrompt(question, "Я".repeat(100), config);
  assert.ok(result);
  const { question: actualQuestion, answer: tail } = segments(result);
  assert.equal(actualQuestion, question);
  assert.match(tail, /^Я+$/u);
  const capacity = config.context - config.maxNewTokens - 512;
  assert.ok(encode(result) <= capacity);
  assert.ok(encode(result) + 2 > capacity, "next two-byte code point cannot fit");
});

test("budget too small for both nonempty fragments produces null", () => {
  assert.equal(continuationPrompt("Вопрос", "Ответ", settings(1024)), null);
  assert.equal(continuationPrompt("Q", "A", settings(512, 512)), null);
});

test("a previously continued question is unwrapped, not nested", () => {
  const question = "Как работает KV?";
  const old = prefix + question + separator + "старый фрагмент";
  const result = continuationPrompt(old, "продолжение ответа", settings(2048));
  assert.ok(result);
  assert.equal(segments(result).question, question);
});
