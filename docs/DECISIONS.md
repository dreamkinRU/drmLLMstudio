# Решения — drmLLMstudio

APPROVED — согласовано владельцем; PROPOSED — требует решения; DEFERRED — дальний backlog. Утверждение архитектуры не означает её реализацию.

| Решение | Статус |
|---|---|
| Самостоятельный репозиторий drmLLMstudio, разработка с нуля | APPROVED |
| React + TypeScript + Rust + Tauri 2, модульный Monorepo, типизированные контракты | APPROVED |
| Независимая визуальная система, без обязательных 3D/WebGL | APPROVED |
| Skin Engine, умный редактор без LLM, библиотеки, развитый DnD | APPROVED |
| Visual Studio в общей панели настроек, Basic/Advanced; Runtime исполняет проверенные конфигурации | APPROVED |
| Performance Inspector, предупреждения и варианты исправления, обязательный аудит ручных изменений | APPROVED |
| Invisible Optimization first | APPROVED |
| Visual Auditor = Geometry Auditor; визуальный Rule Editor, ID/условия/критичность/исправления | APPROVED |
| Core/Default/Custom Rules; INFO/SUGGESTION/WARNING/ERROR/CRITICAL | APPROVED |
| Rule Validator — аудит самого аудитора, независимые проверки | APPROVED |
| Playwright, настоящие скриншоты и сравнения | APPROVED |
| Версионирование/откат, защищённые ветки и CI, временные ветки | APPROVED |
| Иерархические AGENTS.md внешних разработчиков, отдельные правила внутренних агентов | APPROVED |
| Decision Assistant Pattern для всего проекта; Product Manager раздаёт задания | APPROVED |
| AI/LLM для редактора; отдельный AI-аудитор | Исключено из scope |
| drmAgentVisial | DEFERRED |
| Точный формат скина, пороги ресурсов, начальные IDs и детали UI | PROPOSED |
| Scope-Based Quality Gates, детали технических прав и merge | PROPOSED |

## Открытые вопросы владельцу / PM

1. Первый релиз: 0.1.0, 1.0.0 или пока без версии до первого прототипа?
2. Формат тем: сохранить предложенное .drmskin или новое расширение? Декларативность неизменна.
3. Эталоны: строго сохранить компоновку или адаптировать к функциональности нового продукта после сравнения?
4. Кто выполняет роль PM? Очередь: Issues + ROADMAP, Projects + Issues или другой процесс?
5. Экспериментальные прототипы чата: хранить в evidence/prototypes или отдельным архивом? Не считать production-кодом.
6. Точная матрица CI, required checks, CODEOWNERS с реальными идентичностями и порядок merge — PM/QA/CI.
7. Закрытие прежнего PR #414 — отдельное действие после подтверждения переноса; не входит в этот PR.

Никакое открытое решение не считается утверждённым из-за присутствия в документе.


## Актуализация после S11 (2026-12-09)
Исторические открытые вопросы выше не переписываются задним числом. [Core S01–S11](core/DECISIONS.md) — 109 утверждённых ответов; S06-10 исторически OPEN, resolved-by S10-10/S11-10. S11-02 GitHub Projects + Issues + Engineering Registry; S11-08 Protected Main + Delegated Review; S11-09 Incremental Public Releases 0.x, номер первого выпуска ещё не назначен; S11-06 MTS + Domain Specifications. Scope-Based Quality Gates APPROVED S09-09. Design решения по .drmskin, прототипам docs/visual/prototypes и обязательным сравнением эталонов зафиксированы в обсуждении; подтверждение актуальной Visual ревизии требуется. PM role approved, actual identity/permissions pending. [MTS](SPECIFICATION.md) — проект общего ТЗ, не разрешение реализации. Старый PR #414 вне scope данного PR.

## Visual owner decisions — design
APPROVED: initial product version unassigned; .drmskin extension; experimental prototypes docs/visual/prototypes/ (not production); adapt original references with mandatory visual comparison. Control Center and Settings approved decisions: [Issue #2](https://github.com/dreamkinRU/drmLLMstudio/issues/2). One modular drmRender plugin (E), one drmEvolutionEngine (1D/2D/3D/4B/5D); auto-apply only registered verified configurations through authorized host. Implementation register: [VIS-01–17](visual/VIS-01-17.md). CC-09/SI-10 unresolved; no invented approvals. No claim that old PR #414 was closed.

## Loopback Monitor (2026-12-22)
APPROVED (владелец, 2026-12-22): браузер-монитор локальной версии как осознанное исключение из контракта «no external IPC gateway» — loopback-only (`127.0.0.1`), authenticated (токен на все запросы включая чтение), команды только read + stop/cancel через существующий policy-путь Core; inference/load/model-path вне scope. Threat model и план gates: [docs/engineering/LOOPBACK_MONITOR_DESIGN.md](engineering/LOOPBACK_MONITOR_DESIGN.md). Реализация разрешена в рамках design-doc; расширение scope — только новым решением владельца.
