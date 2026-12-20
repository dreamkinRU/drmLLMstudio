from pathlib import Path
import tempfile
import unittest
from contextlib import redirect_stdout
from io import StringIO

from desktop_ownership import violations, main


class TestDesktopOwnership(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def test_all_owned_areas_and_extensions(self):
        for area, target in (("chat", "../main"), ("models", "../main.tsx"),
                             ("platform", "../main.js"), ("visual", "../main.jsx")):
            self.write(f"{area}/owned.ts", f'import x from "{target}";')
        self.assertEqual(len(violations(self.root)), 4)

    def test_nested_normalized_multiline(self):
        self.write("visual/nested/thing.tsx", 'const x = 1;\nimport {\n  a, b\n} from "../../visual/../main.tsx";')
        self.assertEqual(violations(self.root), [("visual/nested/thing.tsx", 2, "../../visual/../main.tsx", "main ownership")])

    def test_tauri_models_visual_only(self):
        for area in ("models", "visual", "platform", "chat"):
            self.write(f"{area}/x.ts", 'import { invoke } from "@tauri-apps/api/core";')
        self.assertEqual([x[0] for x in violations(self.root)], ["models/x.ts", "visual/x.ts"])

    def test_reexports_and_dynamic_literals(self):
        self.write("visual/x.ts", 'export { x } from "../main";\nimport("@tauri-apps/api");\nrequire("../main.tsx");')
        self.assertEqual(len(violations(self.root)), 3)

    def test_false_positives(self):
        self.write("chat/x.ts", '// import x from "../main";\n/* require("../main.tsx") */\nconst q = "import x from \'../main\'";\nimport x from "./main-helper";\nimport y from "./main";\nexport { x };')
        self.write("visual/node_modules/x.ts", 'import "../main";')
        self.write("main.tsx", 'import "./visual/x";')
        self.assertEqual(violations(self.root), [])

    def test_cli_reports_line(self):
        self.write("visual/x.tsx", '\nimport "../main";')
        out = StringIO()
        with redirect_stdout(out):
            self.assertEqual(main([str(self.root)]), 1)
        self.assertIn("visual/x.tsx:2:", out.getvalue())

    def test_regex_literal_is_not_import(self):
        self.write("visual/check.ts", 'const example = /import "@tauri-apps"/;\n')
        self.assertEqual(violations(self.root), [])

    def test_jsx_text_is_not_import(self):
        self.write("visual/check.tsx", 'const example = <p>import "@tauri-apps"</p>;\n')
        self.assertEqual(violations(self.root), [])

    def test_named_import_with_keyword_alias_detected(self):
        self.write("visual/check.ts", 'import { export as value } from "../main";\n')
        self.assertEqual(violations(self.root), [("visual/check.ts", 1, "../main", "main ownership")])

    def test_multiline_named_import_keyword_alias_line(self):
        self.write("models/check.ts", 'import {\n  import as value\n} from "@tauri-apps/api/core";\n')
        self.assertEqual(violations(self.root), [("models/check.ts", 1, "@tauri-apps/api/core", "Tauri ownership")])

    def test_empty_valid_directory(self):
        self.assertEqual(violations(self.root), [])
        with redirect_stdout(StringIO()):
            self.assertEqual(main([str(self.root)]), 0)


if __name__ == "__main__":
    unittest.main()
