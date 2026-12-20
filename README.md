# drmLLMstudio

[Передача управления разработкой W1](docs/engineering/W1-HANDOFF.md) · [Живая очередь W1.1](https://github.com/dreamkinRU/drmLLMstudio/blob/coordination/w1-1/tools/dispatch/state.json)

drmLLMstudio объединяет настольное приложение для Windows, ядро на Rust и браузерную версию Web Lite. Возможности и способ запуска зависят от выбранного приложения.

| Компонент | Что можно проверить | Как запустить |
|---|---|---|
| Desktop | Диагностика ядра и оборудования, настройка интерфейса и мониторинг отрисовки | В успешном запуске [Windows desktop candidate](https://github.com/dreamkinRU/drmLLMstudio/actions/workflows/desktop-candidate.yml?query=branch%3Amain) откройте Artifacts и скачайте диагностическую сборку. [Инструкция для Windows](apps/desktop/README.md) |
| Web Lite | Чат с локальной моделью в браузере через WASM или WebGPU. Для облачных моделей нужен личный шлюз | [Запуск Web Lite](apps/web-lite/README.md) · [Настройка шлюза](apps/web-lite/gateway/README.md) |
| Core | Контракты, жизненный цикл процессов, планирование ресурсов, управление доступом, сохранение и чтение истории SQLite | Из корня репозитория выполните `cargo test --workspace --locked`. Для проверки запуска выполните `cargo run --locked -p drm-runtime --bin drm-core-smoke -- self-check`. [Статус ядра](docs/core/CORE_STATUS.md) |
| Нативный движок | Инженерные испытания llama.cpp, изоляции процессов и Vulkan на фиксированных профилях | [CPU](tools/llama-native/REFERENCE.md) · [Vulkan](tools/llama-native/VULKAN.md) |

Проверка полноценного локального чата в Desktop относится к этапу G3. Условия его приёмки включают генерацию, отмену и восстановление истории в настоящем приложении Windows. [Критерии приёмки](docs/quality/ACCEPTANCE.md)

## Разработка

- [План проекта](ROADMAP.md), [спецификация](docs/SPECIFICATION.md) и [принятые решения](docs/DECISIONS.md).
- [Координация работ](docs/product/WORKFLOW.md), [задачи](docs/product/TASKS.md) и [правила репозитория](AGENTS.md).
- [Архитектура Visual](docs/visual/ARCHITECTURE.md), [визуальные эталоны](docs/visual/references/README.md) и [проверки интерфейса](docs/visual/EVIDENCE.md).
- [Версии инструментов и кэши CI](.github/ci/README.md), [лицензия](LICENSE).
