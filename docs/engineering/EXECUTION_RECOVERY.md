# Execution recovery

Локальный engineering orchestrator принимает `--resume <plan-directory>` с исходным plan, repository revision, worker count и resource policy. Каталог должен быть прямым потомком output directory.

Recovery проверяет configuration, transaction records и SHA-256 artifact manifests. Повторно используются только проверенные успешные задачи. Неопределённый task directory, torn record или изменённый artifact заставляют recovery завершиться fail closed. Удалять эти записи для обхода проверки нельзя.

Источник заявляется один раз. Если процесс прерван после claiming, следует inspect его файл `resume-claimed`, найти successor directory и возобновить именно successor после завершения активного процесса. Output directory должен оставаться приватным для доверенных локальных операторов.

Journal сбрасывается перед release зависимых задач. POSIX directory metadata синхронизируются; эквивалентная Windows directory durability и гарантии при физическом power loss не установлены. Tool fingerprints покрывают executable paths и contents, но не каждую транзитивную toolchain dependency.

Engineering tests запускаются командой `python -m unittest discover -s tools/engineering -p "test_*.py" -v`. Journal benchmark — `python tools/engineering/benchmark_journal.py`; его synthetic measurements не являются end-to-end application benchmarks.
