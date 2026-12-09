# Vulkan build candidate

Official LunarG Windows x64 SDK 1.4.363.1, SHA256 c02932bd9a968b22d404536108adaacac908c081cd6b0113f5bfefc523dd0a6a ([publisher download and digest](https://vulkan.lunarg.com/sdk/home/)). Use the publisher's documented [copy-only installation](https://vulkan.lunarg.com/doc/view/latest/windows/getting_started.html) on disposable hosted CI; no driver installation, no SDK distribution to users, no SDK install on owner machine.

Dedicated Windows workflow verifies every installer copy, uses a version/hash-keyed installer archive cache written only by main, restores shared Cargo archives, and builds/links a real Vulkan-feature probe in a separate target directory. First install is approximately 289 MB; cache restoration still transfers bytes. No Linux and no shared PR compiled cache. Hosted CPU and shader compilation is not evidence that the owner's AMD GPU works.

Probe enumerates actual backend devices without loading any model. Only Vulkan GPU/IGPU devices accepted; no DXGI-index assumption and no CPU fallback. Reported device-free memory is telemetry, not an admission permit. Do not execute on a user machine before reviewing artifact provenance and runtime dependencies. Next: isolated hardware probe, exact backend device identity, fixed GPU inference, measured footprint and hybrid placement. No claimed physical GPU benchmark or user model readiness.

## Build corrections
The short MSVC target fixed the first C1041 failure but the nested Visual Studio ExternalProject installation still failed with a missing cmake_install.cmake. Use the same MSVC compiler/SDK from VsDevCmd but select Ninja (including nested CMake ExternalProject), keeping the short target path. No dependency upgrade, no disabling shader build or tests. SDK archive remains SHA-256 verified and ref-scoped; default-branch fallback only. Actual Vulkan linkage pending.
