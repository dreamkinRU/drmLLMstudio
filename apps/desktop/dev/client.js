// Этот скрипт попадает только на локальную страницу DEV.
const state = document.documentElement.dataset;
const badge = document.getElementById("dev");
const report = message => {
  badge.textContent = "DEV · тестовые данные · " + message;
  document.title = "drmLLMstudio · " + badge.textContent;
};
const navKey = "dev.returnPage";
const saved = sessionStorage.getItem(navKey);
if (saved) {
  sessionStorage.removeItem(navKey);
  const observer = new MutationObserver(() => {
    const button = document.querySelector('[data-nav="' + CSS.escape(saved) + '"]');
    if (button) {
      observer.disconnect();
      if (!button.hasAttribute("aria-current")) button.click();
    }
  });
  observer.observe(document.getElementById("root"), {childList:true, subtree:true});
  setTimeout(() => observer.disconnect(), 3000);
}

// Не переносить текст между ревизиями и не терять незавершённый ввод при blur.
const drafts = new Set();
document.addEventListener("input", ({target}) => {
  if (target.matches('textarea,input:not([type]),input[type=text],input[type=search],input[type=password],[contenteditable=true]'))
    drafts.add(target);
}, true);
function hasDraft() {
  for (const element of drafts) {
    if (!element.isConnected || !(element.value ?? element.textContent)) drafts.delete(element);
  }
  return drafts.size > 0;
}

async function update() {
  try {
    const response = await fetch("./status", {cache:"no-store"});
    if (!response.ok) throw new Error();
    const next = await response.json();
    if (next.error) return report("ошибка сборки, подробности в терминале");
    if (!next.code) return report("ожидание исходников");
    if (next.code !== state.code) {
      if (document.activeElement?.matches("textarea,input,select,[contenteditable=true]") || document.querySelector("dialog[open]"))
        return report("перезагрузка после выхода из поля или диалога");
      if (hasDraft()) return report("обновление ждёт очистки черновика или ручной перезагрузки");
      const page = document.querySelector('[data-nav][aria-current="page"]')?.dataset.nav;
      if (page) sessionStorage.setItem(navKey, page);
      return location.reload();
    }
    if (next.css !== state.css) {
      const current = document.getElementById("style");
      const fresh = current.cloneNode();
      fresh.href = "./" + next.css + "/app.css";
      await new Promise((ok, fail) => {
        fresh.onload = ok;
        fresh.onerror = () => { fresh.remove(); fail(new Error()); };
        current.after(fresh);
      });
      current.remove();
      state.css = next.css;
    }
    report(next.source);
  } catch {
    report("нет связи с локальной сборкой");
  } finally {
    setTimeout(update, 500);
  }
}
update();
