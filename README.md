# drmLLMstudio

drmLLMstudio объединяет настольное приложение для Windows, ядро на Rust и браузерную версию Web Lite. Возможности и способ запуска зависят от выбранного приложения.

| Компонент | Что можно проверить | Как запустить |
|---|---|---|
| Desktop | Локальный GGUF-чат, CPU/Vulkan, потоковый ответ, Stop, SQLite и телеметрия | В успешном запуске [Windows desktop candidate](https://github.com/dreamkinRU/drmLLMstudio/actions/workflows/desktop-candidate.yml?query=branch%3Amain) откройте Artifacts для первичной установки Portable; дальнейшее обновление — кнопкой приложения. [Инструкция для Windows](apps/desktop/README.md) |
| Монитор (бывший Web Lite) | Браузерный монитор локальной версии: статус ядра, hardware, сессии, история, stop/cancel. Desktop отдаёт страницу и API на `127.0.0.1` (read + cancel через policy-путь Core) | [Дизайн и threat model](docs/engineering/LOOPBACK_MONITOR_DESIGN.md) · [Страница](apps/web-lite/monitor.html) |
| Core | Контракты, жизненный цикл процессов, планирование ресурсов, управление доступом, сохранение и чтение истории SQLite | Из корня репозитория выполните `cargo test --workspace --locked`. Для проверки запуска выполните `cargo run --locked -p drm-runtime --bin drm-core-smoke -- self-check`. [Статус ядра](docs/core/CORE_STATUS.md) |
| Нативный движок | Инженерные испытания llama.cpp, изоляции процессов и Vulkan на фиксированных профилях | [CPU](tools/llama-native/REFERENCE.md) · [Vulkan](tools/llama-native/VULKAN.md) |

Проверка полноценного локального чата в Desktop относится к этапу G3. Условия его приёмки включают генерацию, отмену и восстановление истории в настоящем приложении Windows. [Критерии приёмки](docs/quality/ACCEPTANCE.md)

## Разработка

- [План проекта](ROADMAP.md), [спецификация](docs/SPECIFICATION.md) и [принятые решения](docs/DECISIONS.md).
- [Координация работ](docs/product/WORKFLOW.md), [задачи](docs/product/TASKS.md) и [правила репозитория](AGENTS.md).
- [Авторитетное текущее состояние, классы задач и lightweight CI](docs/engineering/STATE_SOURCE.md).
- [Архитектура Visual](docs/visual/ARCHITECTURE.md), [визуальные эталоны](docs/visual/references/README.md) и [проверки интерфейса](docs/visual/EVIDENCE.md).
- [Версии инструментов и кэши CI](.github/ci/README.md), [лицензия](LICENSE).
