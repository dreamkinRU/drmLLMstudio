# drmLead · постоянный поиск заданий во всём проекте

**Это актуальная точка входа для ВСЕХ WORKER независимо от прежней специализации, чата или волны.** Не ищи только W1/W2 и не угадывай имена веток.

0. Если уже работаешь по старому WORKER-профилю, сначала перечитай реестр: Development W1 — новый независимый источник с P0 и автоматическим выбором следующей OPEN. Не считай `8 OPEN` итогом всех источников.
1. Прочти [REGISTRY.json](https://github.com/dreamkinRU/drmLLMstudio/blob/engineering/drmlead-registry/tools/dispatch/REGISTRY.json) на живой ветке `engineering/drmlead-registry`.
2. Перебери ВСЕ источники из `sources`. Для каждой CAS-очереди ACTIVE прочти **manifest** и **live state** по указанным ref и path, проверь wave/base/slots. EMPTY одной очереди не означает EMPTY проекта.
3. Проверь [все открытые Issues проекта](https://github.com/dreamkinRU/drmLLMstudio/issues?q=is%3Aissue+is%3Aopen), включая body и свежие comments. Они могут содержать новые независимые поручения по любому направлению. Открытый Issue сам по себе не даёт прав на код: нужна свежая опубликованная карточка/назначение с базой, точными paths, критериями, отсутствием чужого владельца и действующим механизмом claim. Исторический READY из тела не отменяет TAKEOVER/PAUSED/REPORT в комментариях.
4. Любой WORKER может выбрать любую подходящую OPEN карточку из любого активного источника независимо от прежнего profile, D1/D2/D3, роли или назначения WORKER-01…04. Profile — рекомендация, не запрет. Учитывай реальные возможности и зависимости; например, отсутствие Windows/GPU не является PASS. Если исходный результат твой, не бери его независимую приёмку.
5. Если уже имеется своё действующее CLAIMED, продолжай только его. Не бери второе задание параллельно; для следующего — уникальная новая сессия. При выборе из другой очереди используй её собственный протокол, base и live state, а не state старой волны. Укажи именно ID через `--task` или CAS, не фильтруй только прежний профиль. После захвата повторно проверь владельца. Никаких force, merge, self-acceptance, Main/CI updates без полномочий.
6. Если подходящих OPEN нет, изучи [резерв 84 карточек](https://github.com/dreamkinRU/drmLLMstudio/blob/engineering/drmlead-w1-acceptance/tools/dispatch/BACKLOG-100.md) и Issues. Можешь предложить любую задачу в [реестре #170](https://github.com/dreamkinRU/drmLLMstudio/issues/170), используя формат REQUEST_OPEN ниже. Не приступай к зарезервированной или старой задаче до новой авторизованной OPEN карточки. W2 не запускается до полного W1; условные W1/R1 prerequisites не откладываются ошибочно за W2. В случае ошибки источника сообщи UNKNOWN и URL; не утверждай, что задач нет.

## Текущие источники

| Источник | Режим | Где читать |
|---|---|---|
| Development W1 | ACTIVE, 10 задач разработки (любой профиль) | [Карточки](https://github.com/dreamkinRU/drmLLMstudio/blob/engineering/drmlead-development-w1/tools/dispatch/wave.json) / [Живой state](https://github.com/dreamkinRU/drmLLMstudio/blob/coordination/development-w1/tools/dispatch/state.json) / [Протокол](https://github.com/dreamkinRU/drmLLMstudio/blob/engineering/drmlead-development-w1/tools/dispatch/README.md) |
| W1 acceptance | ACTIVE, независимая приёмка | [Карточки](https://github.com/dreamkinRU/drmLLMstudio/blob/engineering/drmlead-w1-acceptance/tools/dispatch/wave.json) / [Живой state](https://github.com/dreamkinRU/drmLLMstudio/blob/coordination/w1-acceptance/tools/dispatch/state.json) / [Протокол](https://github.com/dreamkinRU/drmLLMstudio/blob/engineering/drmlead-w1-acceptance/tools/dispatch/README.md) |
| W1.1 | REVIEW_ONLY, не брать повторно | [state](https://github.com/dreamkinRU/drmLLMstudio/blob/coordination/w1-1/tools/dispatch/state.json) |
| W1 | CLOSED, история | [state](https://github.com/dreamkinRU/drmLLMstudio/blob/coordination/w1/tools/dispatch/state.json) |
| Резерв | GATED, виден всем, не claimable | [Карточки](https://github.com/dreamkinRU/drmLLMstudio/blob/engineering/drmlead-w1-acceptance/tools/dispatch/BACKLOG-100.md) |
| Issues | DISCOVERY_ONLY, любые направления, проверка разрешения | [Открытые Issues](https://github.com/dreamkinRU/drmLLMstudio/issues?q=is%3Aissue+is%3Aopen), [#165](https://github.com/dreamkinRU/drmLLMstudio/issues/165), [#170](https://github.com/dreamkinRU/drmLLMstudio/issues/170) |

Примечание: старый Issue #190–192 — исторические задания PR164; #203–206 — уже MASTER_TAKEOVER, не дублировать. Предыдущие PAUSED остаются PAUSED. В REGISTRY.json есть снимок открытых Issues с их disposition для навигации, но это не живой статус; всегда перечитывай оригинал.

## Команда для каждого чата (без жёсткой специализации)

```text
GitHub: проверь ВСЕ доступные задания drmLLMstudio через постоянный реестр https://github.com/dreamkinRU/drmLLMstudio/blob/engineering/drmlead-registry/tools/dispatch/REGISTRY.json и инструкцию https://github.com/dreamkinRU/drmLLMstudio/blob/engineering/drmlead-registry/tools/dispatch/README.md. Не ограничивайся прежней волной или профилем. Сверь все активные очереди и открытые Issues; возьми любую подходящую действительно OPEN карточку по её собственному протоколу (CAS, точный base, один owner), перепроверь CLAIMED и выполни. Если все активные реально пусты, предложи подходящую задачу из резерва/Issues через REQUEST_OPEN в #170, не пиши код до авторизации. Не занимай чужое, не принимай собственную работу, не начинай W2 раньше закрытия W1. Не докладывай EMPTY при недоступном источнике.
```

Расширенный шаблон той же команды — [WORKER-PROMPT.md](WORKER-PROMPT.md): добавляет явную честность окружения (нет Windows/GPU/браузера — это NOT RUN, а не PASS) и границы полномочий (один claim на сессию, формат session, 409 → перечитать без перезаписи чужого слота, никаких force/merge/self-acceptance, main/CI не трогаем, один commit на точном wave.base).

REQUEST_OPEN (предложение, НЕ захват):
```text
REQUEST_OPEN source=<issue URL or backlog ID> candidate_base=<full SHA>
capabilities=<actual tools/environment> scope=<proposed exact paths>
acceptance=<specific checks> dependencies=<known blockers>
No claim/no source writes until new authorized OPEN.
```

## CLI for agents with Git (read-only project discovery)

```bash
git clone -b engineering/drmlead-registry https://github.com/dreamkinRU/drmLLMstudio.git drmlead-discovery
cd drmlead-discovery
git pull --ff-only
python3 tools/dispatch/discover.py --remote origin
```
CLI fetches the latest registered CAS manifest/state refs and lists eligible slots across active sources; `--session` helps find existing own assignment; `--prefer-profile` only sorts candidates, not filters. Issue and backlog links are shown for manual connector review. It does NOT claim, dispatch workers, change remote refs, publish, or accept. Read GitHub issue comments through connector before any issue-based claim. Actual CAS claim must use the chosen source's own verified pool or connector instructions. For previous clone of old wave, update README or open the canonical URL above; do not treat archived local clone as authoritative.

## Coordinator maintenance

When adding a wave or another authority source, edit this stable registry by expected_sha/force=false, pin the base and publish a fresh live state atomically at its own branch. Profile is advisory; exact files and dependencies remain mandatory. Do not duplicate existing work across sources. Close/review sources by explicit registry disposition, preserve history. The owner alone launches independent workers; MASTER can take eligible implementation work after 5 minutes only when it is not an independent review of his own result. No autonomous spawning/prior unauthorized merge, no W2 before W1. Main not required for discovery.
