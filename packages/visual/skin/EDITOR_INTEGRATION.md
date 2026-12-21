## drmSkin Studio MVP: product state and integration contract

The runtime is strictly a dependency of the editor. It has no reference to the editor, Core, or desktop host. The state machine `createSkinSession` handles separate active/draft, preview, Cancel, Apply with schema and contrast findings, Restore of last known good, and declarative `.drmskin` import/export.

**Editor integration requirements:** edit in draft; render preview using draft data; commit only after `apply().applied`; render errors without changing active; allow Cancel and Restore. Do not fetch Rust/Core data to change a color or panel. Preserve SVG/Canvas/WebGPU/native options. Existing Desktop Settings already offers palette/font/density/panels UI, so avoid duplicating it; integrate this state machine after #235 owns the root.

This branch does not claim a finished skin editor or release.