"""Check shared cache/runner contract; no dependencies beyond Python."""
import json
from pathlib import Path
import re

root = Path(__file__).resolve().parents[2]
manifest = json.loads((root / ".github/ci/environment.json").read_text(encoding="utf-8"))
assert manifest["schema"] == 1
assert (root / ".github/ci/node-version").read_text(encoding="utf-8").strip() == manifest["node"]
for lock in manifest["cache"]["cargo_locks"]:
    contents = (root / lock).read_text(encoding="utf-8")
    assert contents.strip(), lock
    assert 'source = "git+' not in contents, "Git source requires separate reviewed cache policy"
assert (root / manifest["cache"]["npm_lock"]).stat().st_size > 0
warm = (root / ".github/workflows/cache-warm.yml").read_text(encoding="utf-8")
assert "pull_request_target:" not in warm and "workflow_run:" not in warm
assert "contents: read" in warm
for workflow in ("core-candidate.yml", "desktop-candidate.yml", "llama-native.yml", "sandbox-compat.yml"):
    text = (root / ".github/workflows" / workflow).read_text(encoding="utf-8")
    assert "runs-on: " + manifest["runner_family"] in text, workflow
    assert "Restore shared Cargo download archives" in text, workflow
    if workflow == "core-candidate.yml":
        assert "drm-private-v1-core-1.85.0-" in text and "hashFiles(" in text, workflow
        assert "${{ github.ref }}" in text and "id: core_main_target" in text, workflow
        assert "github.event_name == 'pull_request'" in text and "refs/heads/main" in text, workflow
        main_restore = text.split("id: core_main_target", 1)[1].split("      - name:", 1)[0]
        assert "restore-keys:" not in main_restore, workflow
        assert "key: ${{ steps.core_target.outputs.cache-primary-key }}" in text, workflow
    elif workflow == "desktop-candidate.yml":
        assert "drm-desktop-v2-" in text and "drm-worker-v1-" in text and "hashFiles(" in text, workflow
        assert "restore-keys:" in text and "steps.worker_cache.outputs.cache-hit" in text, workflow
    else:
        assert "drm-private-v1-" in text and "${{ github.ref }}-${{ github.sha }}" in text, workflow
    assert "pull_request_target:" not in text, workflow
    for key in re.findall(r"^\s*key: (drm-shared-.*)$", text, re.M):
        assert key in warm, (workflow, key)
    assert not re.search(r"^\s+uses: actions/cache/save@[^\n]+\n\s+with:\n\s+path: \|\n\s+~/.cargo/registry/index", text), workflow
print("Shared environment contract: PASS; Windows runtime and cross-PR cache access require CI evidence")
