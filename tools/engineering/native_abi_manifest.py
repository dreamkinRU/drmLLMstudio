"""Read-only, fail-closed Windows native ABI observations for llama.cpp.

Collect only metadata and cryptographic hashes; never execute or restore
compiled artifacts. Absence of tool outputs means UNKNOWN, not ABI compatible.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

SHA40=re.compile(r"[0-9a-f]{40}\Z")
HEX64=re.compile(r"[0-9a-f]{64}\Z")
KINDS={".lib",".a",".rlib"}
ABI_FLAGS=("GGML_","LLAMA_","CMAKE_","BUILD_SHARED_LIBS","MSVC_RUNTIME_LIBRARY",
           "CMAKE_MSVC_RUNTIME_LIBRARY")
TOOL_NAMES=("dumpbin.exe","lib.exe")
MAX_NATIVE_FILES=512
MAX_NATIVE_BYTES=1_500_000_000
MAX_TOOL_OUTPUT=4_000_000

def require(test,reason):
    if not test:
        raise ValueError(reason)

def file_sha(path):
    h=hashlib.sha256()
    with Path(path).open("rb") as f:
        for chunk in iter(lambda:f.read(1024*1024),b""):
            h.update(chunk)
    return h.hexdigest()

def checksum(value):
    return hashlib.sha256(json.dumps(value,sort_keys=True,separators=(",",":")).encode()).hexdigest()

def native_paths(target):
    release=Path(target)/"release"
    require(release.is_dir() and not release.is_symlink(),"release target missing or symlinked")
    # Cargo can create multiple build-script hash directories (including
    # non-producing ones) for the *same crate*. Inventory the entire crate
    # namespace, never select one hash and silently omit another.
    root=release/"build"/"llama-cpp-sys-2"
    require(root.is_dir() and not root.is_symlink(),
            "missing native crate output namespace")
    paths=sorted(p for p in root.glob("*/out/**/*") if p.suffix.lower() in KINDS)
    require(0<len(paths)<=MAX_NATIVE_FILES,"invalid native binary inventory count")
    total=0
    for p in paths:
        rel=p.relative_to(root)
        require(len(rel.parts)>=3 and re.fullmatch(r"[0-9a-f]{8,32}",rel.parts[0])
                and rel.parts[1]=="out","unexpected native Cargo output path")
        require(p.is_file() and not p.is_symlink()
                and all(not parent.is_symlink() for parent in p.parents
                        if parent!=root and parent.is_relative_to(root)),
                "native file symlink or missing")
        require(p.resolve().is_relative_to(root.resolve()),"native output escapes root")
        total+=p.stat().st_size
    require(0<total<=MAX_NATIVE_BYTES,"native inventory exceeds size bound")
    return root,paths,total

def parse_cmake(text):
    """Whitelist non-sensitive ABI options, hash raw cache without publishing paths."""
    out={}
    for line in text.splitlines():
        if line.startswith(("//","#")) or "=" not in line or ":" not in line.split("=",1)[0]:
            continue
        left,value=line.split("=",1)
        key,kind=left.split(":",1)
        if key.startswith(ABI_FLAGS) and kind in ("BOOL","STRING","INTERNAL","UNINITIALIZED"):
            require(len(value)<=4000,"oversized CMake value")
            # Whitelist fixed booleans and non-sensitive compiler/runtime terms only.
            if re.fullmatch(r"[A-Za-z0-9_.+\-;]{1,256}",value):
                out[key]=value
            else:
                out[key]="SHA256:"+hashlib.sha256(value.encode()).hexdigest()
    require(out,"no ABI-related CMakeCache entries")
    return out

def cmake_caches(root):
    caches=sorted(root.rglob("CMakeCache.txt"))
    require(0<len(caches)<=32,"CMakeCache inventory missing/ambiguous")
    records=[]
    for p in caches:
        require(p.is_file() and not p.is_symlink() and p.stat().st_size<=5_000_000,
                "unsafe CMake cache")
        body=p.read_text(encoding="utf-8",errors="replace")
        records.append({"relative_path":p.relative_to(root).as_posix(),
                        "sha256":file_sha(p),"abi_options":parse_cmake(body)})
    return records

def run_analysis(command,*,cwd):
    """Observe dumpbin; failures are explicit UNVERIFIED, never a compatibility pass."""
    try:
        p=subprocess.run(command,cwd=cwd,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,
                         timeout=90,check=False)
        output=p.stdout or b""
        exit_code=p.returncode
    except subprocess.TimeoutExpired as e:
        output=e.stdout or b""
        exit_code=None
    ok=(exit_code==0 and 0<len(output)<=MAX_TOOL_OUTPUT)
    return {"status":"OBSERVED" if ok else "UNAVAILABLE",
            "exit_code":exit_code,"output_bytes":len(output),
            "output_sha256":hashlib.sha256(output).hexdigest(),
            "text":output.decode("utf-8",errors="replace") if ok else ""}

def summarize_dumpbin(text):
    """Extract PE/COFF machine, exported symbols and default library/CRT directives."""
    machines=sorted(set(x.lower() for x in re.findall(
        r"(?im)^\s*(?:machine\s*\(([^)]+)\)|\s*([0-9a-f]{4}) machine \([^)]+\))",text)
        for x in x if x))
    defaults=sorted(set(x.casefold() for x in re.findall(
        r'(?i)/DEFAULTLIB:(?:"([^"]+)"|([A-Za-z0-9_.+\-]+))',text)
        for x in x if x))
    nodes=sorted(set(re.findall(r"(?m)^\s*[0-9A-Fa-f]+\s+([A-Za-z_?@][A-Za-z_0-9?@$]*)\s*$",text)))
    return {"machine":machines,"default_libraries":defaults,
            "symbol_count":len(nodes),"symbol_set_sha256":checksum(nodes),
            "raw_introspection_sha256":hashlib.sha256(text.encode()).hexdigest()}

def analyze_one(p,root,tool):
    # dumpbin /HEADERS /DIRECTIVES includes COFF machine and CRT directives.
    headers=run_analysis([str(tool),"/NOLOGO","/HEADERS","/DIRECTIVES",str(p)],cwd=root)
    symbols=run_analysis([str(tool),"/NOLOGO","/LINKERMEMBER:1",str(p)],cwd=root)
    h=summarize_dumpbin(headers["text"])
    member_summary=summarize_dumpbin(symbols["text"])
    h["symbol_count"]=member_summary["symbol_count"]
    h["symbol_set_sha256"]=member_summary["symbol_set_sha256"]
    h["headers_status"]=headers["status"]
    h["link_members_status"]=symbols["status"]
    h["headers_exit_code"]=headers["exit_code"]
    h["link_members_exit_code"]=symbols["exit_code"]
    h["headers_output_sha256"]=headers["output_sha256"]
    h["headers_output_bytes"]=headers["output_bytes"]
    h["link_members_output_bytes"]=symbols["output_bytes"]
    # A complete symbol count or CRT ABI proof is explicitly NOT asserted.
    return {"relative_path":p.relative_to(root).as_posix(),"bytes":p.stat().st_size,
            "sha256":file_sha(p),"object_summary":h,
            "link_member_listing_sha256":symbols["output_sha256"],
            "symbols_exhaustive":False}

def source_manifest(target,mode,sha,run_id,attempt,tool):
    require(mode in ("cpu","vulkan") and isinstance(sha,str) and SHA40.fullmatch(sha),
            "backend or source invalid")
    require(all(str(x).isdigit() and int(x)>0 for x in (run_id,attempt)),
            "run binding invalid")
    require(os.environ.get("GGML_CCACHE")=="OFF" and os.environ.get("GGML_NATIVE")=="OFF",
            "unsafe compiler cache flags")
    require(os.environ.get("CANDIDATE_SHA")==sha,"checkout SHA not bound")
    tool=Path(tool)
    require(tool.is_file() and not tool.is_symlink() and tool.name.lower()=="dumpbin.exe",
            "pinned MSVC dumpbin required")
    root,paths,total=native_paths(target)
    libs=[analyze_one(p,root,tool) for p in paths]
    caches=cmake_caches(root)
    return {"schema":1,"status":"OBSERVATION_ONLY_ABI_NOT_PROVEN",
            "backend":mode,"source_sha":sha,"run_id":str(run_id),"run_attempt":str(attempt),
            "dumpbin_sha256":file_sha(tool),
            "libraries":libs,"libraries_count":len(libs),"libraries_total_bytes":total,
            "headers_observed_count":sum(x["object_summary"]["headers_status"]=="OBSERVED" for x in libs),
            "link_members_observed_count":sum(x["object_summary"]["link_members_status"]=="OBSERVED" for x in libs),
            "cmake_caches":caches,
            "all_compile_commands_observed":False,"all_linker_commands_observed":False,
            "complete_symbol_and_crt_verification":False,
            "independent_producer_verified":False,
            "abi_equivalence_verified":False,
            "compiled_bytes_transferred":False,
            "compiled_bytes_restored":False,"compiled_bytes_executed":False,
            "production_cache_authorized":False,
            "cross_revision_compiled_restore_authorized":False}

def validate_manifest(m,*,mode,sha,run_id):
    require(isinstance(m,dict) and set(m)=={
        "schema","status","backend","source_sha","run_id","run_attempt",
        "dumpbin_sha256","libraries","libraries_count","libraries_total_bytes",
        "headers_observed_count","link_members_observed_count",
        "cmake_caches","all_compile_commands_observed","all_linker_commands_observed",
        "complete_symbol_and_crt_verification","independent_producer_verified",
        "abi_equivalence_verified","compiled_bytes_transferred",
        "compiled_bytes_restored","compiled_bytes_executed",
        "production_cache_authorized","cross_revision_compiled_restore_authorized"},
        "ABI schema missing or unknown properties")
    require(m["schema"]==1 and m["status"]=="OBSERVATION_ONLY_ABI_NOT_PROVEN"
            and m["backend"]==mode and m["source_sha"]==sha
            and m["run_id"]==str(run_id) and SHA40.fullmatch(sha),
            "ABI provenance mismatch")
    for f in ("all_compile_commands_observed","all_linker_commands_observed",
              "complete_symbol_and_crt_verification","independent_producer_verified",
              "abi_equivalence_verified","compiled_bytes_transferred",
              "compiled_bytes_restored","compiled_bytes_executed",
              "production_cache_authorized","cross_revision_compiled_restore_authorized"):
        require(m[f] is False,"ABI trust escalation: "+f)
    require(isinstance(m["dumpbin_sha256"],str) and HEX64.fullmatch(m["dumpbin_sha256"]),
            "dumpbin provenance missing")
    libs=m["libraries"]
    require(isinstance(libs,list) and 0<len(libs)<=MAX_NATIVE_FILES
            and m["libraries_count"]==len(libs),"invalid native inventory")
    require(len({x["relative_path"] for x in libs})==len(libs),"duplicate libraries")
    total=0
    for x in libs:
        require(isinstance(x,dict) and set(x)=={
            "relative_path","bytes","sha256","object_summary",
            "link_member_listing_sha256","symbols_exhaustive"},"invalid native record")
        path=Path(x["relative_path"])
        require(not path.is_absolute() and ".." not in path.parts
                and path.suffix.lower() in KINDS,"unsafe library path")
        require(type(x["bytes"]) is int and x["bytes"]>0
                and isinstance(x["sha256"],str) and HEX64.fullmatch(x["sha256"])
                and isinstance(x["link_member_listing_sha256"],str)
                and HEX64.fullmatch(x["link_member_listing_sha256"])
                and x["symbols_exhaustive"] is False,"invalid native record digest")
        summary=x["object_summary"]
        require(isinstance(summary,dict)
                and isinstance(summary.get("machine"),list)
                and isinstance(summary.get("default_libraries"),list)
                and type(summary.get("symbol_count")) is int
                and summary["symbol_count"]>=0
                and isinstance(summary.get("symbol_set_sha256"),str)
                and HEX64.fullmatch(summary["symbol_set_sha256"])
                and isinstance(summary.get("raw_introspection_sha256"),str)
                and HEX64.fullmatch(summary["raw_introspection_sha256"]),
                "missing symbols/CRT observation")
        for key in ("headers_status","link_members_status"):
            require(summary.get(key) in ("OBSERVED","UNAVAILABLE"),
                    "missing COFF introspection coverage: "+key)
        for key in ("headers_exit_code","link_members_exit_code"):
            require(summary.get(key) is None or
                    (type(summary.get(key)) is int and summary[key]>=0),
                    "invalid dumpbin exit status")
        for key in ("headers_output_bytes","link_members_output_bytes"):
            require(type(summary.get(key)) is int and summary[key]>=0,
                    "invalid introspection length")
        require(isinstance(summary.get("headers_output_sha256"),str)
                and HEX64.fullmatch(summary["headers_output_sha256"]),
                "missing COFF output digest")
        for prefix in ("headers","link_members"):
            if summary[prefix+"_status"]=="OBSERVED":
                require(summary[prefix+"_exit_code"]==0 and
                        0<summary[prefix+"_output_bytes"]<=MAX_TOOL_OUTPUT,
                        "unverified introspection cannot be marked OBSERVED")
        total+=x["bytes"]
    require(m["libraries_total_bytes"]==total and total<=MAX_NATIVE_BYTES,
            "native inventory byte count mismatch")
    for field,key in (("headers_observed_count","headers_status"),
                      ("link_members_observed_count","link_members_status")):
        require(type(m.get(field)) is int
                and m[field]==sum(x["object_summary"][key]=="OBSERVED" for x in libs),
                "introspection coverage count mismatch")
    require(isinstance(m["cmake_caches"],list) and m["cmake_caches"],
            "missing CMake provenance")
    for c in m["cmake_caches"]:
        require(isinstance(c,dict) and set(c)=={"relative_path","sha256","abi_options"}
                and HEX64.fullmatch(c["sha256"])
                and isinstance(c["abi_options"],dict) and c["abi_options"],
                "incomplete CMake record")
    return {"status":"ABI_OBSERVATION_ONLY","libraries":len(libs),
            "abi_equivalence_verified":False,"production_cache_authorized":False}

def main(argv=None):
    p=argparse.ArgumentParser()
    p.add_argument("--target",type=Path,required=True)
    p.add_argument("--mode",choices=("cpu","vulkan"),required=True)
    p.add_argument("--source-sha",required=True)
    p.add_argument("--run-id",required=True)
    p.add_argument("--run-attempt",required=True)
    p.add_argument("--dumpbin",type=Path,required=True)
    p.add_argument("--output",type=Path,required=True)
    a=p.parse_args(argv)
    m=source_manifest(a.target,a.mode,a.source_sha,a.run_id,a.run_attempt,a.dumpbin)
    validate_manifest(m,mode=a.mode,sha=a.source_sha,run_id=a.run_id)
    a.output.parent.mkdir(parents=True,exist_ok=True)
    a.output.write_text(json.dumps(m,indent=2,sort_keys=True)+"\n",encoding="utf-8")
    print(json.dumps({"status":m["status"],"backend":a.mode,
         "libraries_count":m["libraries_count"],
         "headers_observed_count":m["headers_observed_count"],
         "link_members_observed_count":m["link_members_observed_count"],
         "cmake_caches":len(m["cmake_caches"]),
         "production_cache_authorized":False}))

if __name__=="__main__":
    try:
        main()
    except Exception as e:
        print("FAIL CLOSED: "+str(e),file=sys.stderr)
        sys.exit(1)
