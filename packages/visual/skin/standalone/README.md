# drmSkin Studio для Windows 10

Отдельный optional release artifact: автономный редактор оформлений без Tauri, Rust, Core, модели и сетевого backend. Пакет распространяется под Apache License 2.0; текст лицензии находится в `LICENSE.txt`.

## Запуск на Windows 10

1. Распакуйте `drmSkinStudio.zip` штатными средствами Windows и положите рядом файл `drmSkinStudio.zip.sha256`.
2. В PowerShell из каталога с этими файлами проверьте архив:

   ```powershell
   $expected = (Get-Content .\drmSkinStudio.zip.sha256 -Raw).Split()[0]
   $actual = (Get-FileHash .\drmSkinStudio.zip -Algorithm SHA256).Hash.ToLowerInvariant()
   if ($actual -ne $expected) { throw "SHA-256 mismatch" }
   ```

3. Из распакованного каталога запустите штатный Windows PowerShell:

   ```powershell
   powershell -NoProfile -File .\serve.ps1
   ```

4. Откройте `http://127.0.0.1:8080/`. Для другого порта используйте `powershell -NoProfile -File .\serve.ps1 -Port 8081`. Остановка — `Ctrl+C`.

Node.js, Python, WSL и дополнительные runtime не нужны. Запуск scripts должен разрешаться действующей политикой Windows; пакет не меняет ExecutionPolicy и не требует administrator rights.

## Безопасность и состав

`serve.ps1` слушает только `127.0.0.1` и отдаёт только `index.html`, `app.js` и `app.css`. Остальные файлы пакета по HTTP недоступны. В ZIP находятся эти три frontend файла, данный README, `serve.ps1`, `LICENSE.txt`, `BUILD-INFO.json` с source SHA и хешами, а также внутренний `SHA256SUMS.txt`. Внешний `.sha256` проверяет сам ZIP и не входит в Portable updater manifest.

Доступны четыре встроенных профиля: Industrial Glass, Semantic Minimalism, Cyber Grid и Terminal Classic. Предпросмотр профиля меняет только черновик; «Переключить» применяет его после аудита без перезапуска. Именованные версии работают как сохранённые пользовательские профили. Панели и профили поддерживают drag-and-drop; Escape и drop вне допустимой зоны отменяют операцию, клавиатурные стрелки сохранены. Rule Editor 2.0 показывает реестр и результаты Visual Auditor с фильтром INFO/SUGGESTION/WARNING/ERROR/CRITICAL. Custom Rules можно создавать, клонировать, отключать, редактировать и удалять через bounded contrast DSL v1 с обязательной валидацией перед переносом в черновик; Core Rules остаются read-only и всегда выполняются. Произвольный код и произвольные AND/OR-условия не поддерживаются.

Активная тема и сохранённые профили сохраняются в localStorage текущего browser profile. Черновики не сохраняются, rollback после reload недоступен, синхронизации между вкладками нет. Headless Chromium acceptance не заменяет независимую Windows/WebView2-приёмку; конкретные шаги и статусы находятся в `docs/visual/SKIN_STUDIO_ACCEPTANCE.md` в репозитории.
