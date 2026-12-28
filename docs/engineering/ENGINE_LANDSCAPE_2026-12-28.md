# Engine landscape — research for pain point №4 (второй движок / DOM-01)

**Дата: 2026-12-28. Статус: research only, без кода. Источники: web search (GitHub, docs), см. ссылки.**

## Текущее состояние drmLLMstudio

Единственный движок: **llama.cpp** (через `tools/llama-native`, DRMF-протокол, Vulkan на RX 7800 XT). В roadmap ENG-01/ENG-02/SEC-02/DOM-01 = «Не найдено».

## Кандидаты

### 1. mistral.rs (EricLBuehler) — [github.com/ericlbuehler/mistral.rs](https://github.com/ericlbuehler/mistral.rs)
- **Лицензия: MIT** — совместима с нашим supply-chain (verify_locks/hermetic).
- GGUF нативно, ISQ (in-situ quantization), paged attention, chunked prefill, multimodal (VL/audio), LoRA, UQFF.
- Производительность: ~95% от llama.cpp на A10 (GGUF); на Vulkan — экспериментальный candlе-бэкенд, **сильно отстаёт от llama.cpp Vulkan** (PR nglmercer: «far below llama.cpp Vulkan»); на CPU заметно медленнее.
- **Вывод:** зрелый второй движок по API/фичам, но на нашей цели (Win10 + RX 7800 XT + Vulkan) llama.cpp быстрее. Кандидат на будущее для ISQ/multimodal, не для скорости.

### 2. Strata — [github.com/mehbul/strata](https://github.com/mehbul/strata)
- **Rust-движок под ROCm на Windows специально для AMD**: GGUF, weight placement VRAM+RAM, тюнинг по замерам, OpenAI-совместимый API + web console.
- Прямо заточен под нашу связку (AMD Radeon, Windows) — потенциально лучше llama.cpp Vulkan на RX 7800 XT.
- Молодой проект, верифицируемость/лицензия требуют аудита (как и у любого нового кандидата — наш TRUST-01/ENG-03).
- **Вывод:** главный кандидат на роль второго движка для AMD/Windows. Следующий шаг — license/provenance аудит + измеренный baseline (REF-BASE).

### 3. RustingStrata (RustingStudio) — GGUF, CUDA/Vulkan, MTP; заявляет превосходство над llama.cpp на RTX 3060.
- NVIDIA-ориентирован; для RX 7800 XT неактуален. В записки как backup.

### 4. «MXC» — отдельного inference-движка с таким именем не найдено; MXC в 2026 ассоциируется с MCP-Web-UI для llama-server, а не с бэкендом.
- **Вывод:** SEC-02 «MXC alternate backend» следует переименовать/закрыть как «не является самостоятельным движком».

## Рекомендация (для owner)

1. **Оставить llama.cpp основным** (Vulkan на RX 7800 XT — проверено).
2. **Strata (mehbul) — приоритетный кандидат в ENG-01**: сначала license/provenance + hermetic build, затем измеренный baseline на Win10/RX 7800 XT.
3. **mistral.rs — ENG-02** после Strata: MIT, зрелый, но медленнее на нашей цели; полезен для ISQ/multimodal.
4. DOM-01 (Universal LLM Router): начать с trait `Engine` + маршрутизация по capability, когда появится второй верифицированный движок.

## Ограничения отчёта

Web-данные на 2026-12-28; бенчмарки сторонние, не наши измерения. Перед интеграцией обязателен собственный замер (REF-BASE) и trust-аудит (TRUST-01/ENG-03, см. #354).
