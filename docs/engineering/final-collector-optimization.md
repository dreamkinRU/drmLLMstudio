# Final collector optimization — кандидат

Stage 9 измерил 970 runner seconds, из которых 918 предшествовали последнему required gate. Двухфазный discovery не собирает job pages и archives, пока gates pending. Для успешных jobs failure logs не нужны. Ближе к завершению listing interval составляет одну четверть обычного. Full stable discovery, attempt history, девять required IDs и acceptance остаются неизменными. Timeout по-прежнему даёт полные evidence и завершается fail closed. API savings и elapsed time требуют измерения; более быстрый listing сам по себе не гарантирует сокращение в каждой workload.

## Выполнимость Event DAG

Существующий final workflow отсутствует в main (точный base Contents 404). `workflow_run` требует регистрации в default branch и отдельного trust review. Reusable DAG через `needs` перенёс бы jobs в caller run; нельзя предполагать сохранение девяти независимых workflow IDs, используемых `REQUIRED_GATES`. Следует сохранить существующий `pull_request` finalizer и независимые workflows. Будущая миграция требует authorization default branch, точного SHA и PR binding, обработки rerun, read-only permissions, запрета выполнения untrusted artifacts и проверки независимой gate identity. Dispatch или изменение main не authorized.
