# База знаний build cache — handoff для агентов

## Наблюдаемый baseline (2026-12-20)

Production [50581739694](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50581739694), desktop job 156076197905: 0 Cargo Downloaded lines, 13 Compiling lines, sccache 100%, native step 8.42 s. Ранние наблюдения: 298 Compiling lines и native cold build 481 s (Production 50578426710). Это исторические наблюдения, не гарантия идентичных workloads. Fast 50581739725 failed потому что root Cargo.lock требовал обновления under --locked.

## Правила для агентов

- Сохранять существующие caches; не удалять или глобально bump cache namespaces для unrelated edits.
- Разделять registry downloads, incremental target, compiler cache, compact tools и exact executable caches.
- Exact worker/EXE reuse должен покрывать все effective build inputs, toolchain, runner image, flags и native dependencies. Никогда не использовать broad fallback для executable caches.
- Incremental target fallback может пересекать lockfile changes только в рамках compatible runner/toolchain/build configuration; Cargo должен revalidate fingerprints и build with --locked.
- Native и compact tool keys должны зависеть от их фактической build configuration, а не от unrelated workflow edits. Извлекать configuration перед удалением workflow hashes; валидировать cold и warm runs.
- Записывать run ID, commit, job duration, step duration, Downloaded и Compiling counts, cache restore keys, sccache hits/misses и product acceptance. Cache hit alone не является proof отсутствия recompilation.
- Разрешать successful run завершить cache saves перед push другого изменения. Никогда не заявлять GPU acceptance с CPU-only runner.
- Синхронизировать root и desktop lockfiles используя Cargo когда dependency features меняются. Не удалять --locked или suppress warnings.
- Только Fast и Production. Сохранять Draft PR и main; использовать CAS без force. Только in-app EXE update; retain required technical update payload, без extra user archive или NSIS.

## Pending

Native/compact key isolation, compatible desktop target fallback, root lock repair и fresh Fast/Production acceptance ещё не verified.

## Native Freeze implementation

Worker v3 и compact v2 keys используют SHA-256 соответствующих workflow step bodies (включая flags и SDK pin), через `.github/ci/native-cache-identity.py`, плюс фактические source/tool inputs. Unrelated workflow edits больше не invalidate эти exact keys. Ожидается один initial namespace miss; существующие incremental native target keys и старые caches остаются intact. CI verification pending.

## Native Freeze first CI

Production 50582402071 passed; log counts: 0 Downloaded, 13 Compiling. Fast 50582402013 failed потому что root Cargo.lock был stale. Удалены orphan windows-sys 0.61.2 и windows-link 0.2.1 оставшиеся после termcolor/winapi-util removal. Нет dependency upgrades, нет cache deletion. Locked CI verification pending.

## Desktop compatible target fallback

Fast 50582825791 и Production 50582825772 passed. Production job 156079537426: zero downloads, 296 Compiling lines, 373 sccache hits, 100% hit rate; exact Worker v3 restored. Desktop target missed потому что оба keys включали changed root Cargo.lock. Добавлен runner-image и Rust-version scoped fallback только для incremental target; Cargo validates fingerprints. Exact executable cache остаётся unchanged. Новая CI acceptance pending.

## EXE Freeze

Production 50583528918 и Fast 50583528905 passed. Desktop target и native worker restored, 0 downloads, 11 local Compiling lines vs 296, sccache 100%. EXE v2 hashes selected build configuration steps, фактические staged worker bytes, native configuration, source и tool inputs, без full workflow hash. Нет executable fallback. Старые caches retained; первый v2 miss ожидается. Fresh CI и unrelated-edit reuse verification pending.

## Verified zero-recompile acceptance (2026-12-20)

Коммит `4727493318db612e1b4b92251f1ab87cb4480175` изменил только packaging comment. Fast 50584412713 и Production 50584412715 succeeded. [Desktop log](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50584412715/job/156084408002): zero `Downloaded ` и zero `Compiling ` lines; npm, Rust, Cargo, desktop target, exact worker v3, exact desktop EXE v2 и reference GGUF restored. Desktop target fallback был restored и новый target key saved. Exact EXE и worker пережили unrelated workflow edit. Это верифицирует warm reuse, не zero compilation после фактических source changes. Publish был skipped; physical GPU acceptance остаётся отдельной. Возобновить product work; сохранять cache identities и не повторять packaging-only probes без regression.

## Fast Core cache regression

Run 50584721600, job 156085353131: пользователь сообщил о recompilation после documentation-only commit. Job log unavailable while running (404 BlobNotFound). Workflow inspection подтвердил что revision-only target key включает github.sha и не имел restore prefix. Retain существующий key namespace и добавить same runner/toolchain/ref fallback; Cargo revalidates fingerprints with --locked. Fetch offline first. Production-only zero compilation не является whole-CI acceptance. Верифицировать Fast и Production logs отдельно; exact counts pending.

## Fast Core warm-cache evidence

Fast 50584911285 Core job 156085967785: compatible target HIT, zero Cargo downloads, восемь local drm crates compiled в test profile (7.39s); нет external dependency compilation. Engineering failed на obsolete exact-revision assertion. Production 50584911243 desktop job 156085972916: zero Compiling и Downloaded, exact worker и desktop EXE HIT. Core primary key теперь hashes build inputs вместо revision; существующий fallback retained. Cargo fingerprint validation остаётся mandatory. Exact-key reuse и local crate freshness всё ещё требуют verification; нет zero-compile claim для Fast.

## Verified Fast и Production (4f51d114)

Fast 50585174644: все три jobs passed; Core 156086748594 restored предыдущий revision-key target via fallback, zero Downloaded, восемь local Compiling lines. Production 50585174641: desktop 156086748747 passed с zero Downloaded и Compiling, exact worker и desktop EXE v2 hits. Publish skipped. Точная причина local test-profile invalidation отсутствует в существующем log. Включить Cargo fingerprint info для workspace tests чтобы различать source timestamps от changed dependencies или flags. Не falsify source timestamps или bypass Cargo validation. Сохранять все существующие tests.

## Fingerprint diagnosis и exact source timestamp restoration

Fast 50585429847 Core 156087521088 passed с восемью local Compiling и zero Downloaded. Fingerprint log reports ChangedFile с newer checkout mtime чем cached dep-lib reference для contracts, llm, platform, resources, runtime; policy, storage, composition follow stale dependency fingerprints. Production 50585429866 passed с zero Compiling/Downloaded. Ввести exact-cache-only restoration оригинальных source timestamps, recorded после successful checks и guarded by SHA256 equality для каждого tracked Core input. Fallback caches никогда не restore timestamps. Нет test bypass; Cargo всё ещё validates. Первый run seeds manifest; warm verification pending.

## Verified warm replay: Core и Production zero recompilation

2026-12-20, unchanged HEAD `53d0b212286bf3a1472cfd0652b26757f9af7012` был replayed. Fast run 50611907677, Core job 156171126256: PASS, zero Compiling и Downloaded lines, exact Core cache HIT, 52 content-verified source timestamps restored. Cargo profile durations 0.16s, 0.10s, 0.03s, 0.17s. Production run 50611907674, desktop job 156171131639: PASS, zero Compiling и Downloaded lines, exact Desktop target, Worker v3, Desktop EXE v2 и GGUF cache HIT. Browser и engineering passed; publish skipped. Предыдущая cold-key попытка имела 8 Fast и 11 Production Compiling lines. Сохранять content verification перед timestamp restoration; никогда не restore timestamps для changed files или bypass Cargo validation. Zero recompilation применяется только к unchanged build inputs. Дополнительный warm replay не требуется absent regression. Возобновить Product First.

## Owner-directed Fast Core exact main-read exception (Draft)

2026-12-22 владелец направил fixes для каждого listed blocker ([issue #6 directive](https://github.com/dreamkinRU/drmLLMstudio/issues/6#issuecomment-7962514835)). Это engineering authorization для Draft PR, не merge или release approval. Pull request сначала restores свой own ref-scoped key. Только когда этот restore не имеет match, может restore `refs/heads/main` через единый exact key с тем же runner image, Rust 1.85.0, source/content hash, workflow и environment inputs; main restore не имеет `restore-keys`. Существующий same-ref compatible fallback остаётся subject to Cargo fingerprint validation. Source timestamps restored только для exact ref или exact main HIT и только после существующей SHA256 content check.

Core publication — отдельный successful step под primary ref key. PR который restored main всё ещё saves свой own PR key, никогда main key; failed runs не publish verified cache. Нет compile, test, smoke, Clippy, formatting или других gate skipped. Native Worker и Desktop build steps unchanged, но `.github/ci/**` policy edits намеренно меняют Production cache hash inputs; финальный Production должен быть rerun и каждый cache MISS reported.

Первый post-merge main run должен reseed новый exact key перед тем как matching PR может HIT его. Pre-merge exact main HIT для этого нового key невозможен: PR saves ref-scoped и main ещё не содержит новый workflow/environment hash. Acceptance поэтому требует отдельно owner-approved two-stage sequence: merge после green checks, main warmup, затем independent verification PR. До завершения этой sequence exact main HIT остаётся NOT RUN.

Финальный diff обновляет `.github/ci/README.md`, `.github/ci/check_environment.py` и `.github/ci/environment.json` так что written policy и executable contract соответствуют narrow exception. Эти файлы — Production hash inputs, поэтому worker, compact-tools, native-target, Desktop-target и EXE cache identities намеренно меняются и требуют final Production evidence. `check_environment.py` теперь validates Core content-addressed keys и Desktop worker v3. Review correction: его первый FAIL на обоих base и head был `core-candidate.yml`, не Desktop drift stated в старом PR body; stale Desktop worker-v1 assertion был additional defect found by source inspection. Active regression coverage — `tools/engineering/test_g3_integration.py`, включая policy/workflow synchronization.

Только исторические evidence: [Fast 51127117502](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51127117502) passed на superseded head `ff16b32` с ref и exact-main MISS, 73 Compiling lines и PR-key save. [Fast 51131115436](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51131115436) passed на `62f491e` через same-ref fallback `3fcded…` и saved exact PR key `a49883…`; его main restore был skipped, поэтому это не exact-main-HIT evidence. Начальный [Production 51127117669](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51127117669) использовал superseded `.github/ci/**` revision и не является final evidence. Final-head Fast/Production links и cache results записаны в PR body после required runs.
