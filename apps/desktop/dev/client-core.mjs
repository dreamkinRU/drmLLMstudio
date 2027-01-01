export function createClient(env) {
  const { document, window, fetch, loadModule, now, setTimeout, requestAnimationFrame, Event } = env;
  const state = document.documentElement.dataset;
  const badge = document.getElementById("dev");
  const rootElement = document.getElementById("root");
  const native = state.native === "true";
  let activeModule = null;
  let failedCode = "";
  let lastLatencyMs = null;
  let swapping = false;
  const drafts = new Set();
  const meta = { branch: "", sha: "", version: "" };

  const report = message => {
    const mode = native ? "изолированные данные" : "тестовые данные";
    const identity = [meta.branch, meta.sha ? meta.sha.slice(0, 8) : "", meta.version].filter(Boolean).join(" · ");
    const latency = lastLatencyMs === null ? "" : ` · UI ${lastLatencyMs} мс`;
    badge.textContent = `DEV · ${mode}${identity ? " · " + identity : ""} · ${message}${latency}`;
    badge.title = meta.sha ? `DEV ${meta.branch} · ${meta.sha}${meta.version ? " · " + meta.version : ""}` : "";
    document.title = "drmLLMstudio · " + badge.textContent;
  };

  const post = async (path, body = {}) => fetch("./" + path, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });

  const generating = () => {
    const stop = document.querySelector('[aria-label="Остановить генерацию"]');
    const starting = Array.from(document.querySelectorAll("button")).some(button => button.textContent === "Генерация…");
    return Boolean(stop && !stop.disabled) || starting;
  };

  const focused = () => document.hasFocus() && document.activeElement?.matches("textarea,input,select,[contenteditable=true]");
  const dialogOpen = () => Boolean(document.querySelector("dialog[open]"));

  function hasDraft() {
    for (const element of drafts) {
      if (!element.isConnected || !(element.value ?? element.textContent)) drafts.delete(element);
    }
    return drafts.size > 0;
  }

  function lifecycle() {
    const active = generating();
    return {
      busy: active || hasDraft() || dialogOpen() || focused(),
      generating: active,
      native: native && typeof window.__TAURI_INTERNALS__?.invoke === "function",
    };
  }

  document.addEventListener("input", ({ target }) => {
    const persistedPrompt = target.matches('textarea[aria-label^="Ввод сообщения"]');
    if (!persistedPrompt && target.matches('textarea,input:not([type]),input[type=text],input[type=search],input[type=password],[contenteditable=true]'))
      drafts.add(target);
  }, true);

  async function measure(kind, next) {
    lastLatencyMs = Math.max(0, now() - next.sourceAt);
    try {
      await post("metrics", {
        kind,
        source: next.source,
        latencyMs: lastLatencyMs,
        buildMs: next.buildMs,
      });
    } catch {
      return;
    }
  }

  async function swapComponent(next) {
    if (swapping || failedCode === next.code) return "failed";
    if (activeModule && (generating() || hasDraft() || dialogOpen() || focused())) {
      report("component update после генерации, ввода и диалога");
      return "deferred";
    }
    swapping = true;
    const previous = activeModule;
    try {
      window.dispatchEvent(new Event("drm-dev-flush"));
      await new Promise(resolve => requestAnimationFrame(resolve));
      const module = await loadModule("./" + next.code + "/app.js");
      previous?.unmount();
      rootElement.replaceChildren();
      module.mount(rootElement);
      activeModule = module;
      failedCode = "";
      state.code = next.code;
      await measure("component", next);
      return "applied";
    } catch (error) {
      failedCode = next.code;
      if (previous) {
        try {
          previous.unmount();
          rootElement.replaceChildren();
          previous.mount(rootElement);
          activeModule = previous;
        } catch {
          activeModule = null;
        }
      }
      report("ошибка component update; сохранена последняя рабочая сборка");
      return "failed";
    } finally {
      swapping = false;
    }
  }

  async function swapCss(next) {
    const current = document.getElementById("style");
    const fresh = current?.cloneNode() ?? document.createElement("link");
    fresh.id = "style";
    fresh.rel = "stylesheet";
    fresh.href = "./" + next.css + "/app.css";
    await new Promise((resolve, reject) => {
      fresh.onload = resolve;
      fresh.onerror = () => { fresh.remove(); reject(new Error("CSS")); };
      if (current) current.after(fresh);
      else document.head.append(fresh);
    });
    current?.remove();
    state.css = next.css;
    await measure("css", next);
  }

  async function restart() {
    if (generating() || hasDraft() || dialogOpen() || focused()) {
      await post("restart/block", { reason: "Генерация, черновик, диалог или фокус ввода" });
      report("restart отменён: сохраните состояние и завершите ввод");
      return;
    }
    window.dispatchEvent(new Event("drm-dev-flush"));
    await new Promise(resolve => requestAnimationFrame(resolve));
    const accepted = await post("restart/accept");
    if (!accepted.ok) {
      await post("restart/block", { reason: "Restart не подтверждён свежим idle lifecycle" });
      report("restart не подтверждён; повторите после проверки состояния");
      return;
    }
    try {
      if (!native || typeof window.__TAURI_INTERNALS__?.invoke !== "function") throw new Error("Tauri window API unavailable");
      await window.__TAURI_INTERNALS__.invoke("plugin:window|close", { label: state.nativeLabel || "main" });
    } catch {
      await post("restart/block", { reason: "Окно не подтвердило close через Tauri" });
      report("restart не выполнен; окно остаётся открытым");
    }
  }

  async function update() {
    try {
      const response = await fetch("./status", { cache: "no-store" });
      if (!response.ok) throw new Error("status");
      const next = await response.json();
      meta.branch = typeof next.branch === "string" ? next.branch : "";
      meta.sha = typeof next.sha === "string" && /^[a-f0-9]{40}$/.test(next.sha) ? next.sha : "";
      meta.version = typeof next.version === "string" ? next.version : "";
      await post("lifecycle", lifecycle());
      if (next.mismatch && typeof next.mismatch === "object") {
        const actual = typeof next.mismatch.branch === "string" ? next.mismatch.branch : "другая ветка";
        const pinned = typeof next.mismatch.pinnedBranch === "string" ? next.mismatch.pinnedBranch : "";
        report(`источник сменился на ${actual}; сессия привязана к ${pinned} — запустите отдельную DEV-сессию Builder для смены ветки`);
        return;
      }
      if (next.restartRequested) {
        await restart();
        return;
      }
      if (next.restartBlocked) {
        report(next.restartBlocked);
        return;
      }
      if (next.buildError) {
        report(`ошибка ${next.restartRequired || "native"} сборки; предыдущая версия сохранена`);
        return;
      }
      if (next.error) {
        report("ошибка сборки, предыдущая версия сохранена");
        return;
      }
      if (!next.code) {
        report("ожидание исходников");
        return;
      }
      const component = !activeModule || next.code !== state.code ? await swapComponent(next) : "applied";
      if (component === "failed") return;
      if (next.css !== state.css) {
        try {
          await swapCss(next);
        } catch {
          report("ошибка CSS; предыдущие стили сохранены");
          return;
        }
      }
      if (component === "deferred") return;
      if (next.lastLatencyMs !== null && lastLatencyMs === null) lastLatencyMs = next.lastLatencyMs;
      if (next.restartRequired) {
        if (next.buildInProgress) report(`${next.restartRequired} сборка выполняется; текущая версия сохранена`);
        else if (next.restartPrepared) report(`проверенная ${next.restartRequired} сборка ждёт безопасный restart`);
        else report(`требуется ${next.restartRequired} restart · нажмите r в терминале`);
        return;
      }
      report(next.source);
    } catch {
      report("нет связи с локальной сборкой; повторное подключение");
    } finally {
      setTimeout(update, 500);
    }
  }

  window.addEventListener("pagehide", () => {
    void post("disconnect").catch(() => {});
  });

  return {
    update,
    swapComponent,
    swapCss,
    restart,
    lifecycle,
    active: () => activeModule,
    failed: () => failedCode,
    latency: () => lastLatencyMs,
  };
}
