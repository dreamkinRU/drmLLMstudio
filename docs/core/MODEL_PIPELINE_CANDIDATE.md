# Кандидат model pipeline core

Параллельная подготовка исходников пока выполняется fixed isolated reference inference. Три ограниченных primitive, а не новые UI endpoints:

- **LLM model registry:** существующий доверенный read-only File, распознавание 24-byte header, streaming SHA-256 до 512 GiB, cooperative cancellation, 256 зарегистрированных references, content deduplication и явная revalidation. Только synthetic tests; это не доказывает полную валидность модели, доверие file path, immutable staging, durable catalog или фактическое load authorization. Caller должен иметь protected broker handle; произвольный UI path не принимается.
- **Hybrid placement:** использует явный per-layer footprint и известный доступный RAM/backend GPU budget, manual last-N layers, headroom и существующий ResourceGovernor; никогда не считает весь DXGI dedicated VRAM свободным, software adapter — compute и молча не меняет запрошенные layers. Консервативно резервируются все host weights, пока нет измеренных staging evidence.
- **Generation transcript:** ограниченные упорядоченные UTF-8 frames, точные generation/sequence, terminal watermark и гонка cancellation. В текущем v1 terminal отсутствует final watermark; интеграции нужны versioned transport contract и SQLite checkpoint receipts. Синтетический chat пользователю не expose.

Изменений Visual, trust permissions или shared cache policy нет. Windows CI проверяет существующий Core и новые тесты. Фактические model, worker и native GPU tests отслеживаются отдельно. Lock добавляет уже resolved `sha2 0.10.9` в `drm-llm`; версии зависимостей не меняются.
