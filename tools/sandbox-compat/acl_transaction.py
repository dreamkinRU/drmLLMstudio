"""Backend-neutral ACL transaction candidate; not a Windows ACL adapter."""

class RollbackFailed(RuntimeError):
    pass


def grant_transaction(backend, targets, grant, operation):
    """Backend must pin identities and snapshot complete security descriptors.

    Restore even the target whose grant raised (partial mutation is possible).
    A rollback failure must quarantine the scope, never authorize reuse.
    """
    targets = tuple(targets)
    if len(set(targets)) != len(targets):
        raise ValueError('duplicate ACL target')
    snapshots = [(target, backend.snapshot(target)) for target in targets]
    attempted = []
    try:
        for target, snapshot in snapshots:
            attempted.append((target, snapshot))
            backend.grant(target, grant)
        return operation()
    finally:
        failures = []
        for target, snapshot in reversed(attempted):
            try:
                backend.restore(target, snapshot)
                if backend.snapshot(target) != snapshot:
                    raise RuntimeError('ACL restoration mismatch')
            except BaseException as exc:
                failures.append((target, exc))
        if failures:
            raise RollbackFailed('ACL rollback unresolved; quarantine required') from failures[0][1]
