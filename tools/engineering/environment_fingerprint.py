"""Record a bounded, non-secret environment identity; not a restorable image."""
import argparse
import hashlib
import json
import platform
import shutil
import subprocess
from pathlib import Path

def digest(data):
    return hashlib.sha256(json.dumps(data,sort_keys=True,separators=(",",":"),ensure_ascii=True).encode()).hexdigest()

def version(name,args,cwd=None):
    exe=shutil.which(name)
    if not exe:
        return None
    try:
        result=subprocess.run([exe,*args],cwd=cwd,capture_output=True,text=True,errors="replace",timeout=10,check=True)
        return result.stdout.strip()[:4096] or None
    except (OSError,subprocess.SubprocessError):
        return None

def declared_hash(repo,name):
    if not isinstance(name,str) or not name or "\\" in name or ":" in name:
        raise ValueError("invalid declared path")
    parts=name.split("/")
    if any(part in ("",".","..") for part in parts):
        raise ValueError("invalid declared path")
    p=repo
    for part in parts:
        p=p/part
        if p.is_symlink():
            raise ValueError("symlink input")
    if not p.is_file():
        raise ValueError("missing declared input")
    return hashlib.sha256(p.read_bytes()).hexdigest()

def collect(repo,*,required_inputs=(),build_profile=None):
    repo=Path(repo).resolve()
    locks={}
    for name in ("Cargo.lock","package-lock.json","rust-toolchain.toml","rust-toolchain"):
        p=repo/name
        if p.is_file() and not p.is_symlink():
            locks[name]=hashlib.sha256(p.read_bytes()).hexdigest()
    declared={name:declared_hash(repo,name) for name in sorted(set(required_inputs))}
    if build_profile is not None and (not isinstance(build_profile,str) or not build_profile or len(build_profile)>128):
        raise ValueError("invalid build profile")
    data={"schema":2,"declared_inputs":declared,"build_profile":build_profile,"system":platform.system(),"release":platform.release(),
          "machine":platform.machine(),"python":platform.python_version(),
          "rustc":version("rustc",["-Vv"],repo),"cargo":version("cargo",["-V"],repo),
          "node":version("node",["--version"],repo),"locks":locks}
    return {"manifest":data,"fingerprint":digest(data),
            "warning":"Partial identity only: SDK, compiler flags, runner image and undeclared inputs are not captured."}

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("repo",type=Path)
    p.add_argument("--required-input",action="append",default=[])
    p.add_argument("--build-profile")
    args=p.parse_args()
    print(json.dumps(collect(args.repo,required_inputs=args.required_input,build_profile=args.build_profile),indent=2))
