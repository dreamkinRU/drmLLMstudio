"""Explicit, single-writer diagnostic execution entry point."""
from batch_runner import run_cycle
from checkpoint_store import CheckpointStore

def execute_cycle(operations, checkpoint_path, budget=10, *, max_attempts=3):
    """Run one bounded cycle; resume from the same path on the next invocation."""
    store = CheckpointStore(checkpoint_path)
    return run_cycle(operations, store.load(), store.save, budget,
                     max_attempts=max_attempts)
