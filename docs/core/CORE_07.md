# CORE-07 — кандидат Resource Governor

[Prepatch #1](https://github.com/dreamkinRU/drmLLMstudio/pull/3). **ЧАСТИЧНО, НЕ ПРИНЯТО**. Атомарные логические резервирования RAM и per-GPU под единым mutex, проверенная арифметика, ограниченные handles, RAII release, отклонение unknown GPU; сниженные limits блокируют новый admission. Подготовлено четыре теста, включая concurrency. Limits передаёт доверенный planner; нет физического VRAM cap, OS memory enforcement или kill foreign process, пока нет измеренной calibration admission/pressure/OOM. Тесты Rust локально — **NOT RUN**.
