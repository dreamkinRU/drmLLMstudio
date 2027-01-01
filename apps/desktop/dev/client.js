import { createClient } from "./client-core.mjs";

const client = createClient({
  document,
  window,
  fetch: window.fetch.bind(window),
  loadModule: path => import(path),
  now: Date.now,
  setTimeout: window.setTimeout.bind(window),
  requestAnimationFrame: window.requestAnimationFrame.bind(window),
  Event,
});

client.update();
