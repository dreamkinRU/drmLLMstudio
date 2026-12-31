# WP A1 status — Visual / Industrial Glass Balance (#509, #506)

Дата: 2026-12-30 · Сессия: `vibe/wp-a1-visual-eafe10` · Scope: `apps/desktop/src/chat`, `apps/desktop/src/components`, визуальная презентация. Hardware adapter / shared entrypoints / SkinStudio — исключены.

## Чеклист #509

| Пункт | Статус | Где / доказательство |
|---|---|---|
| inventory | ✅ | 2 файла chat/, 13 компонентов; инвентарь в этом документе и PR |
| design tokens | ✅ | `--ig-*` токены в `style.css` (радиусы, отступы, blur, тени, `--rail-w`) |
| Balance | ✅ | единый glass-стиль панелей/карточек, `.effects-quality`/`economy` |
| vector icons | ✅ | `components/Icon.tsx` — 30+ SVG stroke-иконок, без emoji |
| collapsed rail | ✅ | свёрнут по умолчанию, `--rail-w-collapsed:56px` (в допуске 48–56) |
| expanded groups | ✅ | `NavRail.tsx` — группы с chevron,開рытие по current-странице |
| tooltips/future states | ✅ (усилено в этом PR) | native `title` + CSS-bubble из `data-tip` в свёрнутом рельсе; future-пункты помечены `скоро` и disabled |
| Chat layout | ✅ | chat-workspace, edit-grid поверх placeBlockAt (#550) |
| user messages | ✅ | `.chat-message.user` — справа, акцентный фон |
| AI messages | ✅ | `.chat-message.assistant` — слева, glass-фон, blur |
| telemetry layout | ✅ | `TelemetryPanel` + `TelemetryValue` DTO (value/unit/timestamp/source/quality/deviceId) |
| temperature display | ✅ | `TemperatureCard` CPU/GPU °C; без сенсора — «— / нет данных», цифры не выдумываются |
| resource graphs | ✅ | `ResourceGraph` — SVG-график по реальным замерам, empty-state «Нет данных», текст только в шапке (не поверх пиков) |
| density modes | ✅ | compact/comfortable/spacious |

## Изменения в этом PR

- `style.css`: tooltip-bubble (`::after` из `data-tip`) для свёрнутого рельса; комментарий о механике tooltips.
- `packages/visual/tests/desktop-browser.py`: целевые ассерты — ширина свёрнутого рельса 48–56px, `temp-cpu`/`temp-gpu` показывают «— / нет данных» без сенсоров, telemetry-панель видна, user/assistant сообщения имеют разные классы и `justify-self`.

## Блокеры / вне scope

- Реальные сенсоры CPU/GPU temperature требуют read-only capability в hardware adapter — вне scope WP A1 (исключён), задача за Lead/hardware owner.
- SkinStudio расширение — отдельный пункт #506, не этот пакет.
