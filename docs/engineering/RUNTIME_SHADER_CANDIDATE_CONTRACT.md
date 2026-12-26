# Native Runtime/Shader candidate contract — drmLLMstudio

**Status: integrity-only / opt-in / NOT a supported source-built release contract.**

The drmLLMstudio experimental recipe from Preview 745 is captured as a read-only plan. Its patched Vulkan loader and `drm-shaders.pack` must be built and validated as one compatible unit, not independently switched. This contract is internal to drmLLMstudio and does not depend on external build managers.

Run from a **clean** Studio checkout:

```powershell
python tools/engineering/runtime_shader_contract.py plan --source .
python tools/engineering/runtime_shader_contract.py seal-candidate --source . --assets C:\\isolated\\runtime --output C:\\isolated\\evidence\\candidate.json
python tools/engineering/runtime_shader_contract.py verify-candidate --assets C:\\isolated\\runtime --receipt C:\\isolated\\evidence\\candidate.json --source .
python tools/engineering/runtime_shader_contract.py verify-release --assets C:\\portable --sums C:\\release\\SHA256SUMS.txt
python -m unittest discover -s tools/engineering -p test_runtime_shader_contract.py -v
```

`verify-release` cross-checks a local Portable folder against the one-click updater `SHA256SUMS.txt` manifest — the same file the in-app updater downloads and compares before replacing changed files.

`plan` does **not** execute compilation, download anything or patch sources. `seal-candidate` and `verify-candidate` only check exact eight filenames, non-symlink files, SHA-256, source fingerprints, stable toolchain declaration, size budget (49,901,568 bytes) and minimal shader pack header. The receipt is explicitly `CANDIDATE_UNVERIFIED`; a hash is not an authenticity certificate. There is **no** trusted build status or launch permit, nor a claim that the shader pack was decoded or that its loader matched. Native build, full Windows shader decoding, PE dependency closure, Vulkan proof and owner acceptance require separate evidence and gates.

No changes to Shader Freeze, Preview 745, default profiles, releases or the one-click differential updater. Independent Windows compilation and compatible shader/loader acceptance remain **NOT RUN**.

## Relation to drmLLMstudio gates

- **R1 protected inference** ([#159](https://github.com/dreamkinRU/drmLLMstudio/issues/159)): this contract does not unfreeze R1. `CANDIDATE_UNVERIFIED` is not a trust marker for AppContainer/DACL paths.
- **One-click update**: the updater compares local SHA-256 against the stable Release manifest and never promotes an unverified candidate. A sealed receipt here is input to a future owner decision, not an update trigger.
- **Portable scope**: the eight-asset budget (49,901,568 bytes) matches the current Portable worker inventory; any change requires a new Release Scope Manifest.
- **CI**: synthetic tests only. Real Windows native compile requires a separate branch and owner-approved gate, per [DEVELOPMENT_REGULATION](DEVELOPMENT_REGULATION.md).
