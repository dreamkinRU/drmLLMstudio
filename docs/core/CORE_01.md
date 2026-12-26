# CORE-01 — кандидат bootstrap

Статус: кандидат реализации, **НЕ ПРИНЯТ**. Подготовлен в [prepatch #1 / PR #3](https://github.com/dreamkinRU/drmLLMstudio/pull/3) после указания Owner продолжить CORE-01. G0 остаётся **OPEN**; разрешения на merge или release нет. Ни одна зависимая production-задача не может считать этот gate пройденным.

## Область

Один Cargo workspace и один непубликуемый crate `drm-runtime` (внутренний идентификатор пакета 0.0.0, а не версия продукта). Синхронный std-only жизненный цикл Created → Ready → Stopped, явные state/status/error, безопасный повторный shutdown, отклонение недопустимых переходов и независимые экземпляры. CLI smoke для boot/status/shutdown; без model, engine, UI, storage, network listener, фоновых задач и unsafe-кода. Без placeholder-crates. Нет обещаний фактического inference, полного управления жизненным циклом, policy, cancellation или GPU-совместимости. Общие DTO остаются в области CORE-02.

## Воспроизведение

Предлагаемый минимальный компилятор — 1.85, edition 2021, без внешних зависимостей. Точный pin поддерживаемого toolchain остаётся за проверкой сборки; lockfile подготовлен вручную для workspace без зависимостей и не проверен Cargo. На доверенной машине с установленными Rust и Cargo:

```sh
rustc -Vv
cargo -V
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p drm-runtime --bin drm-core-smoke -- self-check
```

Ожидаемый smoke-вывод (не наблюдался):

```text
core.state=ready model_required=false
core.state=stopped
```

Авторы подготовили 8 unit-тестов и 4 CLI integration-теста. Все проверки компиляции, lint, тестов, smoke, совместимости с Windows и измерений ресурсов на Rust — **NOT RUN**: в текущей среде подготовки нет Rust/Cargo, а DNS official Rust distribution hostname не разрешилось. Выдуманных PASS нет. Следует записать фактические toolchain, target, команды, выводы и exit status; formatting/lockfile проверить реальным toolchain. Независимая приёмка G0 и branch protection остаются открытыми. Автоматических изменений CI или администраторских настроек нет.

## Откат

Откатить scoped candidate files этого PR; persisted data и системное состояние не изменяются. Продолжать CORE-02 только после совместимого workspace и принятых контрактных prerequisite.
