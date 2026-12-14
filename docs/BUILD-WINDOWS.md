# Windows 10: самостоятельная сборка drmLLMstudio

Инструкция для Product First PR #193. Сборка не заменяет проверку установленной программы, ответа GGUF и фактического Vulkan GPU offload.

## Подготовка

Требуется Windows 10/11 x64, Git, Python 3, CMake, Ninja, LLVM с libclang.dll, Visual Studio Build Tools (MSVC C++ x64 и Windows SDK), WebView2 Runtime, Node.js **22.23.5**, Rust **1.100.1** через rustup. Для GPU также нужен Vulkan SDK **1.4.363.1** с glslc.exe. Не нужно отключать CI или security gates. Запускайте команды из **x64 Native Tools PowerShell** — обычный терминал часто не видит cl.exe.

Установите нужный Rust один раз:

    rustup toolchain install 1.100.1 --profile minimal

## Команды

Этот сценарий доступен в отдельной ветке, чтобы не отменять уже запущенную Windows CI сборку PR #193.

    git clone https://github.com/dreamkinRU/drmLLMstudio.git
    cd drmLLMstudio
    git fetch origin engineering/pf193-windows-local-build-20261214
    git switch --track origin/engineering/pf193-windows-local-build-20261214
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tools\engineering\build-windows-installer.ps1

Для диагностики CPU без Vulkan:

    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tools\engineering\build-windows-installer.ps1 -CpuOnly

Для нестандартного SDK:

    powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tools\engineering\build-windows-installer.ps1 -VulkanSdkDir 'D:\SDK\VulkanSDK\1.4.363.1'

Скрипт воспроизводит CI: строит **drm-stdio-local-worker.exe** с фичами local-worker,vulkan, размещает Tauri externalBin, делает npm ci и frontend, запускает native Tauri tests, собирает NSIS, сообщает полный путь и SHA256. Он не загружает ваш GGUF, не публикует релиз и не утверждает успех реальной генерации.

Нормальная команда cargo build внутри apps/desktop/src-tauri **недостаточна**, поскольку Native worker живёт в другом Cargo workspace. Без него графическая программа не сможет вызвать модель.

## После установки

Укажите путь к конкретному GGUF-файлу (например, в E:\_AI\_LLM\), отправьте первое сообщение без ручного создания сессии, проверьте реальную CPU-генерацию, затем отдельно Vulkan на RX 7800 XT, Stop и восстановление SQLite после перезапуска. До этого статус — PRODUCT NOT ACCEPTED.

Важное ограничение: текущий host **полностью копирует GGUF** во временную staging-папку перед запуском. Нужно свободное место как минимум под вторую копию модели; это может объяснять долгую паузу без нагрузки GPU. Метрики staging отражают прогресс копирования, но не ускоряют процесс.

## Диагностика

| Ошибка | Действие |
| --- | --- |
| cl.exe отсутствует | Откройте x64 Native Tools, установите MSVC C++ workload и Windows SDK |
| libclang.dll отсутствует | Установите LLVM, передайте -LlvmBinDir |
| glslc.exe отсутствует | Установите Vulkan SDK 1.4.363.1, либо -CpuOnly |
| PDB C1041 / длинные пути | Передайте короткий -NativeTargetDir, избегайте длинных путей |
| --locked не проходит | Сверьте HEAD и Rust toolchain, не удаляйте lock-файлы |
| Программа молчит после установки | Проверьте stage=staging, worker_spawn, model_loaded, first_persisted_delta и фактические terminal errors. Компиляция не означает генерацию |
