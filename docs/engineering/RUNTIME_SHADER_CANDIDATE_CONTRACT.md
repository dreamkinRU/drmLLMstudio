# Native Runtime/Shader candidate contract (Issue #354)

**Status: integrity-only / opt-in / NOT a supported source-built release contract.**

The Studio experimental recipe from Preview 745 is captured as a read-only plan. Its patched Vulkan loader and `drm-shaders.pack` must be built and validated as one compatible unit, not independently switched.

Run from a **clean** Studio checkout:

```powershell
python tools/engineering/runtime_shader_contract.py plan --source .
python tools/engineering/runtime_shader_contract.py seal-candidate --source . --assets C:\\isolated\\runtime --output C:\\isolated\\evidence\\candidate.json
python tools/engineering/runtime_shader_contract.py verify-candidate --assets C:\\isolated\\runtime --receipt C:\\isolated\\evidence\\candidate.json --source .
python -m unittest discover -s tools/engineering -p test_runtime_shader_contract.py -v
```

`plan` does **not** execute compilation, download anything or patch sources. `seal-candidate` and `verify-candidate` only check exact eight filenames, non-symlink files, SHA-256, source fingerprints, stable toolchain declaration, size budget (49,901,568 bytes) and minimal shader pack header. The receipt is explicitly `CANDIDATE_UNVERIFIED`; a hash is not an authenticity certificate. There is **no** trusted build status or launch permit, nor a claim that the shader pack was decoded or that its loader matched. Native build, full Windows shader decoding, PE dependency closure, Vulkan proof and owner acceptance require separate evidence and gates.

No changes to Shader Freeze, Preview 745, Builder, default profiles, releases or updater. Independent Windows compilation and compatible shader/loader acceptance remain **NOT RUN**.
