import copy
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from native_abi_manifest import (native_paths,parse_cmake,summarize_dumpbin,
    validate_manifest,source_manifest,checksum)

SHA="a"*40
DIG="b"*64

class NativeAbiManifestTests(unittest.TestCase):
    def manifest(self):
        return {
            "schema":1,"status":"OBSERVATION_ONLY_ABI_NOT_PROVEN",
            "backend":"cpu","source_sha":SHA,"run_id":"111","run_attempt":"1",
            "dumpbin_sha256":DIG,
            "libraries":[{
                "relative_path":"lib/llama.lib","bytes":3,
                "sha256":DIG,"object_summary":{
                    "machine":["x64"],"default_libraries":["libcmt"],
                    "symbol_count":1,"symbol_set_sha256":DIG,
                    "raw_introspection_sha256":DIG,
                    "headers_status":"OBSERVED","link_members_status":"OBSERVED",
                    "headers_exit_code":0,"link_members_exit_code":0,
                    "headers_output_bytes":64,"link_members_output_bytes":64,
                    "headers_output_sha256":DIG},
                "link_member_listing_sha256":DIG,"symbols_exhaustive":False}],
            "libraries_count":1,"libraries_total_bytes":3,
            "headers_observed_count":1,"link_members_observed_count":1,
            "cmake_caches":[{"relative_path":"cmake/CMakeCache.txt",
                            "sha256":DIG,
                            "abi_options":{"GGML_VULKAN":"OFF"}}],
            "all_compile_commands_observed":False,
            "all_linker_commands_observed":False,
            "complete_symbol_and_crt_verification":False,
            "independent_producer_verified":False,
            "abi_equivalence_verified":False,
            "compiled_bytes_transferred":False,
            "compiled_bytes_restored":False,
            "compiled_bytes_executed":False,
            "production_cache_authorized":False,
            "cross_revision_compiled_restore_authorized":False
        }

    def check(self,m):
        return validate_manifest(m,mode="cpu",sha=SHA,run_id="111")

    def test_only_observation_not_approval(self):
        result=self.check(self.manifest())
        self.assertEqual(result["status"],"ABI_OBSERVATION_ONLY")
        self.assertFalse(result["abi_equivalence_verified"])
        self.assertFalse(result["production_cache_authorized"])

    def test_reject_abi_escalation_and_unknown_fields(self):
        for flag in ("abi_equivalence_verified","production_cache_authorized",
                     "compiled_bytes_restored","compiled_bytes_executed",
                     "all_linker_commands_observed","independent_producer_verified"):
            with self.subTest(flag=flag):
                m=self.manifest()
                m[flag]=True
                with self.assertRaisesRegex(ValueError,"trust escalation"):
                    self.check(m)
        m=self.manifest()
        m["authorizes_native_cache"]=True
        with self.assertRaisesRegex(ValueError,"schema"):
            self.check(m)

    def test_reject_tampered_files_and_source_replay(self):
        for key,value in (("source_sha","c"*40),("run_id","222"),
                          ("backend","vulkan")):
            m=self.manifest()
            m[key]=value
            with self.assertRaisesRegex(ValueError,"provenance"):
                self.check(m)
        for key,value in (("sha256","bad"),("bytes",-3),
                          ("relative_path","../../evil.lib")):
            m=self.manifest()
            m["libraries"][0][key]=value
            with self.assertRaises(ValueError):
                self.check(m)
        m=self.manifest()
        m["libraries"].append(copy.deepcopy(m["libraries"][0]))
        m["libraries_count"]=2
        m["libraries_total_bytes"]=6
        with self.assertRaisesRegex(ValueError,"duplicate"):
            self.check(m)
        m=self.manifest()
        m["libraries_total_bytes"]=999
        with self.assertRaisesRegex(ValueError,"byte count"):
            self.check(m)

    def test_dumpbin_nonzero_is_unverified_and_never_abi_approval(self):
        from native_abi_manifest import run_analysis
        from types import SimpleNamespace
        with patch("native_abi_manifest.subprocess.run",
                   return_value=SimpleNamespace(returncode=1,stdout=b"bad object")):
            result=run_analysis(["dumpbin.exe","/HEADERS","bad.lib"],cwd=Path("."))
        self.assertEqual(result["status"],"UNAVAILABLE")
        self.assertEqual(result["exit_code"],1)
        self.assertEqual(result["text"],"")
        m=self.manifest()
        m["libraries"][0]["object_summary"]["headers_status"]="UNAVAILABLE"
        m["libraries"][0]["object_summary"]["headers_exit_code"]=1
        m["headers_observed_count"]=0
        self.assertFalse(self.check(m)["production_cache_authorized"])
        m["libraries"][0]["object_summary"]["headers_status"]="OBSERVED"
        with self.assertRaisesRegex(ValueError,"cannot be marked OBSERVED"):
            self.check(m)

    def test_no_cmake_or_crt_metadata_fails(self):
        m=self.manifest()
        m["cmake_caches"]=[]
        with self.assertRaisesRegex(ValueError,"CMake"):
            self.check(m)
        m=self.manifest()
        m["libraries"][0]["object_summary"].pop("default_libraries")
        with self.assertRaisesRegex(ValueError,"symbols/CRT"):
            self.check(m)

    def test_parse_cmake_redacts_sensitive_values(self):
        src="""// comment
GGML_VULKAN:BOOL=ON
CMAKE_MSVC_RUNTIME_LIBRARY:STRING=MultiThreaded
CMAKE_CXX_FLAGS:STRING=/DSECRET_PATH=C:/abc/private
NOT_RELEVANT:STRING=token
"""
        x=parse_cmake(src)
        self.assertEqual(x["GGML_VULKAN"],"ON")
        self.assertEqual(x["CMAKE_MSVC_RUNTIME_LIBRARY"],"MultiThreaded")
        self.assertTrue(x["CMAKE_CXX_FLAGS"].startswith("SHA256:"))
        self.assertNotIn("NOT_RELEVANT",x)
        with self.assertRaisesRegex(ValueError,"no ABI"):
            parse_cmake("NONE:STRING=1")

    def test_parse_dumpbin_not_claim_exhaustive_symbols(self):
        p=summarize_dumpbin("8664 machine (x64)\\n /DEFAULTLIB:LIBCMT\\n /DEFAULTLIB:msvcrt\\n")
        self.assertIn("libcmt",p["default_libraries"])
        self.assertIn("msvcrt",p["default_libraries"])
        self.assertEqual(len(p["raw_introspection_sha256"]),64)

    def test_real_cargo_directory_and_missing_output(self):
        with tempfile.TemporaryDirectory() as td:
            root=Path(td)/"target/release/build/llama-cpp-sys-2/a1b2c3d4e5f60708/out"
            root.mkdir(parents=True)
            lib=root/"lib/llama.lib"
            lib.parent.mkdir()
            lib.write_bytes(b"native")
            r,paths,bytes_total=native_paths(Path(td)/"target")
            self.assertEqual(paths,[lib])
            self.assertEqual(bytes_total,6)
            # Cargo may place COFF libraries directly in out/.
            direct=root/"direct.lib"
            direct.write_bytes(b"coff")
            self.assertEqual(len(native_paths(Path(td)/"target")[1]),2)
            # Additional cargo build-script hash namespaces are included
            # rather than silently selecting just one possible producer.
            another=root.parent.parent/"e1f2a3b4c5d60708/out"
            another.mkdir(parents=True)
            another.joinpath("other.a").write_bytes(b"other")
            base,all_paths,all_bytes=native_paths(Path(td)/"target")
            self.assertEqual(len(all_paths),3)
            self.assertEqual(all_bytes,15)
            self.assertEqual(base.name,"llama-cpp-sys-2")
            outsider=root.parent.parent/"not_a_cargo_hash/out"
            outsider.mkdir(parents=True)
            outsider.joinpath("danger.lib").write_bytes(b"unsafe")
            # An unexpected Cargo hash must fail closed, not be silently skipped.
            with self.assertRaisesRegex(ValueError,"unexpected native Cargo output path"):
                native_paths(Path(td)/"target")

    def test_requires_off_flags_sha_tool(self):
        with tempfile.TemporaryDirectory() as td:
            target=Path(td)/"target"
            (target/"release").mkdir(parents=True)
            dump=Path(td)/"dumpbin.exe"
            dump.write_bytes(b"tool")
            with patch.dict(os.environ,{"GGML_CCACHE":"ON","GGML_NATIVE":"OFF",
                                         "CANDIDATE_SHA":SHA}):
                with self.assertRaisesRegex(ValueError,"compiler cache"):
                    source_manifest(target,"cpu",SHA,"111","1",dump)
            with patch.dict(os.environ,{"GGML_CCACHE":"OFF","GGML_NATIVE":"OFF",
                                         "CANDIDATE_SHA":"c"*40}):
                with self.assertRaisesRegex(ValueError,"checkout"):
                    source_manifest(target,"cpu",SHA,"111","1",dump)

if __name__=="__main__":
    unittest.main()
