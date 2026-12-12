# Final collector optimization — candidate

Stage 9 measured 970 runner seconds, of which 918 preceded the last required gate. Two-phase discovery avoids collecting job pages and archives while gates are pending. Successful jobs need no failure logs. Near completion the listing interval is one quarter of the normal interval. Full stable discovery, attempt history, nine required IDs and acceptance remain unchanged. Timeout still produces full evidence and fails closed. API savings and elapsed time require measurement; faster listing alone is not a guaranteed reduction in every workload.

## Event DAG feasibility

The existing final workflow is absent from main (exact base Contents 404). workflow_run requires default-branch registration and a separate trust review. A reusable DAG using needs would move jobs into a caller run; it cannot be assumed to preserve the nine independent workflow IDs used by REQUIRED_GATES. Keep existing pull_request finalizer and independent workflows. Future migration requires default-branch authorization, exact SHA and PR binding, rerun handling, read-only permissions, no execution of untrusted artifacts, and independent gate identity validation. No dispatch or main change authorized.
