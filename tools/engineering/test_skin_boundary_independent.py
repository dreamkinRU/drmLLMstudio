"""Independent executable fixtures for skin_boundary (development-w1 D1-32).

These tests were written by a session that is not the original D1-03 author.
They do NOT accept or close D1-03: independent review D1-13 is NOT_RUN, so a
separate independent reviewer is still required. They only pin the current
lexical contract, including its documented limitations:

- nonliteral import()/require() (variables, template interpolations) are
  reported conservatively as unresolved (None) and therefore forbidden;
- computed aliases and code inside template interpolations are out of scope;
- transitive dependencies are not resolved.
"""
from pathlib import Path
import tempfile
import unittest

from skin_boundary import dependencies, inspect


class TestSkinBoundaryIndependent(unittest.TestCase):
    def scan(self, source):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "engine.mjs"
            path.write_text(source, encoding="utf-8")
            return inspect(path)

    def test_positive_static_default_and_named(self):
        self.assertEqual(self.scan('import React from "react";\nimport { useEffect } from "react-dom";'),
                         [(1, "react"), (2, "react-dom")])

    def test_positive_multiline_named_with_alias(self):
        self.assertEqual(self.scan('import {\n  useEffect,\n  useState as state\n} from "react";'),
                         [(1, "react")])

    def test_positive_reexports(self):
        self.assertEqual(self.scan('export { x } from "react-dom";\nexport * as ns from "@tauri-apps/api";\nexport * from "tauri";'),
                         [(1, "react-dom"), (2, "@tauri-apps/api"), (3, "tauri")])

    def test_positive_side_effect_and_dynamic(self):
        self.assertEqual(self.scan('import "tauri";\nimport("react");\nrequire("react-dom/client");'),
                         [(1, "tauri"), (2, "react"), (3, "react-dom/client")])

    def test_positive_forbidden_path_shapes(self):
        self.assertEqual(self.scan('import config from "@/desktop/config";\nimport "desktop/x";\nimport "../apps/desktop/src/main.tsx";\nimport "..\\\\apps\\\\desktop\\\\x";'),
                         [(1, "@/desktop/config"), (2, "desktop/x"), (3, "../apps/desktop/src/main.tsx"), (4, "..\\apps\\desktop\\x")])

    def test_positive_escaped_unicode_specifier(self):
        self.assertEqual(self.scan(r'import("\u0072eact");'), [(1, "react")])

    def test_positive_line_numbers(self):
        self.assertEqual(self.scan('\n\nimport "react";'), [(3, "react")])

    def test_negative_comments_and_strings(self):
        self.assertEqual(self.scan('// import "react";\n/* require("react"); */\nconst s = \'import React from "react"\';\nconst t = `export * from "tauri"`;\n'), [])

    def test_negative_meta_property_and_local_paths(self):
        self.assertEqual(self.scan('const a = import.meta.url;\nobj.require("react");\nimport "./theme.mjs";\nimport "../util.mjs";\nexport { a };'),
                         [])

    def test_limitation_nonliteral_calls_are_unresolved(self):
        source = 'const m = "react";\nimport(m);\nrequire(name);\nimport(`./themes/${name}.mjs`);\n'
        self.assertEqual(list(dependencies(source)), [(None, 2), (None, 3), (None, 4)])
        self.assertEqual(self.scan(source), [(2, None), (3, None), (4, None)])


if __name__ == "__main__":
    unittest.main()
