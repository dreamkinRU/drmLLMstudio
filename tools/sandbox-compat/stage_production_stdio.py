"""CI-only disposable staging for synthetic protected stdio acceptance.

This is NOT release trusted policy; worker SHA comes from same-job build,
reference model has independently pinned published digest. No user paths.
"""
from __future__ import annotations

from hashlib import sha256
import json
import os
from pathlib import Path
import shutil

MODEL_SHA = '047bf46455a544931cff6fef14d7910154c56afbc23ab1c5e56a72e69912c04b'
MODEL_SIZE = 1_185_376


def _require_unredirected_directory(directory: Path) -> Path:
    """CI preflight against ordinary symlinks/junctions; native pinning still required."""
    path = Path(directory)
    if not path.is_absolute():
        raise ValueError('absolute source/staging directory required')
    if not path.is_dir():
        raise ValueError('missing source/staging directory')
    for ancestor in (path, *path.parents):
        if ancestor.is_symlink() or (hasattr(ancestor, 'is_junction') and ancestor.is_junction()):
            raise ValueError('redirected source/staging directory')
    return path


def stage_for_ci(repo: Path, reference_stage: Path, runner_temp: Path,
                 run_id: str, attempt: str):
    repo = _require_unredirected_directory(repo)
    reference_stage = _require_unredirected_directory(reference_stage)
    runner_temp = _require_unredirected_directory(runner_temp)
    worker = repo / 'tools/llama-native/target/debug/drm-stdio-fixture-worker.exe'
    model = reference_stage / 'reference.gguf'
    _require_unredirected_directory(worker.parent)
    if not worker.is_file() or worker.is_symlink() or not (0 < worker.stat().st_size <= 128*1024*1024):
        raise ValueError('missing or oversized test worker')
    if not model.is_file() or model.is_symlink() or model.stat().st_size != MODEL_SIZE:
        raise ValueError('invalid fixed model')
    if sha256(model.read_bytes()).hexdigest() != MODEL_SHA:
        raise ValueError('fixed reference model digest mismatch')
    original_worker = sha256(worker.read_bytes()).hexdigest()
    if not run_id.isdecimal() or not attempt.isdecimal():
        raise ValueError('invalid GitHub run identity')
    root = runner_temp / f'drm-protected-stdio-{run_id}-{attempt}'
    root.mkdir(exist_ok=False)
    try:
        (root/'ro').mkdir()
        (root/'rw').mkdir()
        nested = root/'rw/nested'
        nested.mkdir()
        (nested/'baseline.txt').write_bytes(b'R1 pre-existing RW descendant')
        shutil.copyfile(worker, root/'ro/drm-llama-worker.exe')
        shutil.copyfile(model, root/'ro/model.gguf')
        from verify_components import verify_stage
        verify_stage(root, original_worker, MODEL_SHA)
        return {'stage': str(root), 'worker_sha256': original_worker,
                'model_sha256': MODEL_SHA, 'source': 'same-job-CI-fixture-NOT-release'}
    except BaseException:
        shutil.rmtree(root)
        raise


def main():
    if os.environ.get('GITHUB_ACTIONS') != 'true':
        raise RuntimeError('CI-only staging')
    repo = Path(__file__).resolve().parents[2]
    result = stage_for_ci(repo, Path(os.environ['DRM_REFERENCE_STAGE']),
          Path(os.environ['RUNNER_TEMP']), os.environ['GITHUB_RUN_ID'],
          os.environ['GITHUB_RUN_ATTEMPT'])
    print(json.dumps(result, sort_keys=True))


if __name__ == '__main__':
    main()
