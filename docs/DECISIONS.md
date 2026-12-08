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
