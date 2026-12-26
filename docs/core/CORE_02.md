# CORE-02 — кандидат контрактной основы

Статус: **ЧАСТИЧНЫЙ** кандидат реализации, **НЕ ПРИНЯТ**. Тот же [prepatch #1 / PR #3](https://github.com/dreamkinRU/drmLLMstudio/pull/3), до принятия G0/CORE-01. Ни одна зависимая production-задача не может считать prerequisite пройденным.

## Реализованная исходная область

Отдельный std-only crate `drm-contracts` без зависимости от runtime или платформы. Проверка версии контракта; канонические enum operation/generation/retry/capability/evidence; чистая матрица переходов operation; точный parser последовательности uint64 и проверенный successor; инвариант watermark; классификация duplicate/gap; минимальный прототип export Rust-derived TS enum. Внутренние коды ошибок не образуют полный StructuredError DTO. Классификация последовательности предполагает, что caller уже сопоставил generation/epoch. Нет authorization, side effects, transport, persistence, реализации replay или реальной cancellation. Это намеренно первое подмножество, а не полный CORE-02. Подготовлено 12 семантических тестов Rust.

## Проверка

```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --quiet --locked -p drm-contracts --bin export-ts > packages/contracts/enums.generated.ts
tsc --noEmit --strict packages/contracts/enums.generated.ts
```

В среде подготовки Rust/Cargo отсутствовали; все команды Rust и проверка generated TS — **NOT RUN**. Lockfile подготовлен вручную и не проверен. Нет утверждения, что exporter скомпилирован или создал TS-файл. CORE-01 также остаётся **NOT RUN**.

Далее в CORE-02: фактические build/fmt и тесты, проверенная библиотека generator/serialization, полный типизированный command/request/status/error DTO, согласование общих fixture; Policy и durable effects остаются в CORE-05/03. Изменений acceptance, merge, CI или branch protection нет.

## Откат

Удалить scoped crate/package docs и членство в workspace вместе; persisted data и системное состояние не изменяются.

## Продолжение по DTO

Добавлены кандидат совместимости serde + ts-rs и начальный дискриминированный command DTO, ошибки, status, snapshot/delta, capability и metrics. Последовательность сериализуется в каноническую десятичную строку. Добавлено пять новых тестов Rust. Предварительные версии serde 1.0.219, serde_json 1.0.140, ts-rs 10.1.0 выбраны для эксперимента совместимости, а не для окончательной supply-приёмки. Реальный exporter или build локально не запускался. Полный inventory endpoint, вложенная валидация, канонический request fingerprint, интеграция fixture и wire-согласование остаются **OPEN**.
