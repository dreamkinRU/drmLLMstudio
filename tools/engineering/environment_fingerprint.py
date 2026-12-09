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

def collect(repo):
    repo=Path(repo).resolve()
    locks={}
    for name in ("Cargo.lock","package-lock.json","rust-toolchain.toml","rust-toolchain"):
        p=repo/name
        if p.is_file() and not p.is_symlink():
            locks[name]=hashlib.sha256(p.read_bytes()).hexdigest()
    data={"schema":1,"system":platform.system(),"release":platform.release(),
          "machine":platform.machine(),"python":platform.python_version(),
          "rustc":version("rustc",["-Vv"],repo),"cargo":version("cargo",["-V"],repo),
          "node":version("node",["--version"],repo),"locks":locks}
    return {"manifest":data,"fingerprint":digest(data),
            "warning":"Partial identity only: SDK, compiler flags, runner image and nested lockfiles are not captured."}

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("repo",type=Path)
    print(json.dumps(collect(p.parse_args().repo),indent=2))
