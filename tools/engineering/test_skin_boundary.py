from pathlib import Path
import tempfile
import unittest
from contextlib import redirect_stdout
from io import StringIO

from skin_boundary import dependencies, inspect, main


class TestSkinBoundary(unittest.TestCase):
    def scan(self, source):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "engine.mjs"
            path.write_text(source, encoding="utf-8")
            return inspect(path)

    def test_static_and_multiline(self):
        self.assertEqual(self.scan('import React\n from "react";\nimport "../util.mjs";'), [(1, "react")])

    def test_reexport_and_side_effect(self):
        self.assertEqual(self.scan('export * from "@tauri-apps/api/core";\nexport { x } from "../../../apps/desktop/src/main.tsx";\nimport "react-dom/client";'), [(1, "@tauri-apps/api/core"), (2, "../../../apps/desktop/src/main.tsx"), (3, "react-dom/client")])

    def test_dynamic_require_and_unresolved(self):
        self.assertEqual(self.scan('import("react");\nrequire("react-dom");\nimport(variable);\nrequire(`@tauri-apps/api`);'), [(1, "react"), (2, "react-dom"), (3, None), (4, "@tauri-apps/api")])

    def test_comments_strings_local_exports(self):
        self.assertEqual(self.scan('// import("react");\n/* require("react"); */\nconst s = "import React from \'react\'";\nconst t = `require("react")`;\nexport { s };\nimport "./allowed.mjs";'), [])

    def test_import_meta_and_property(self):
        self.assertEqual(self.scan('const a = import.meta.url;\nobj.require("react");\nexport const b = 1;'), [])

    def test_escaped_literal(self):
        self.assertEqual(self.scan(r'import("\u0072eact");'), [(1, "react")])

    def test_cli_exit_and_path(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "engine.mjs"
            path.write_text('\nimport("react");', encoding="utf-8")
            out = StringIO()
            with redirect_stdout(out):
                self.assertEqual(main([str(path)]), 1)
            self.assertIn(f"{path}:2:", out.getvalue())
            path.write_text('export const x = 1;', encoding="utf-8")
            with redirect_stdout(StringIO()):
                self.assertEqual(main([str(path)]), 0)

    def test_real_engine_if_present(self):
        root = Path(__file__).resolve().parents[2]
        engine = root / "packages/visual/skin/engine.mjs"
        if not engine.is_file():
            self.skipTest("real source checkout unavailable")
        self.assertEqual(inspect(engine), [])


if __name__ == "__main__":
    unittest.main()
