"""Windows *pre-launch* file/directory pinning, not an execution permit.

All ancestor directory handles and staged component handles are held until exit.
FILE_SHARE_READ excludes ordinary new write/delete opens. It cannot revoke
pre-existing hostile handles or prove what an independent DLL loader will map.
This code must not be used as evidence of completed production isolation.
"""
from __future__ import annotations

from contextlib import contextmanager, ExitStack
from dataclasses import dataclass
import ctypes as C
import hashlib
import os
from pathlib import Path
import stat

_READ = 0x80000000
_READ_CONTROL = 0x00020000
_SHARE_READ = 1
_SHARE_WRITE = 2
_OPEN_EXISTING = 3
_OPEN_REPARSE_POINT = 0x00200000
_BACKUP_SEMANTICS = 0x02000000
_REPARSE = 0x400
_DIRECTORY = 0x10
_FILE_ID_INFO = 18


@dataclass(frozen=True)
class FileIdentity:
    volume: int
    file_id: bytes


@dataclass(frozen=True)
class PinnedInventory:
    """Live identity evidence; valid only while pin_inventory's context is open."""
    component_identities: tuple[FileIdentity, ...]
    acl_identities: tuple[tuple[str, FileIdentity], ...]

    def identities_for_acl(self) -> dict[str, FileIdentity]:
        return dict(self.acl_identities)


class _WindowsAPI:
    """One internal Win32 binding; never instantiate on another platform."""
    def __init__(self):
        if os.name != "nt":
            raise OSError("Windows native file handles required")
        from ctypes import wintypes as W
        self.W = W
        self.dll = C.WinDLL("kernel32", use_last_error=True)
        self.create = self.dll.CreateFileW
        self.create.argtypes = [W.LPCWSTR, W.DWORD, W.DWORD, C.c_void_p,
                                W.DWORD, W.DWORD, W.HANDLE]
        self.create.restype = W.HANDLE
        self.close = self.dll.CloseHandle
        self.close.argtypes = [W.HANDLE]
        self.close.restype = W.BOOL
        self.query = self.dll.GetFileInformationByHandleEx
        self.query.argtypes = [W.HANDLE, C.c_int, C.c_void_p, W.DWORD]
        self.query.restype = W.BOOL
        self.final = self.dll.GetFinalPathNameByHandleW
        self.final.argtypes = [W.HANDLE, W.LPWSTR, W.DWORD, W.DWORD]
        self.final.restype = W.DWORD
        class Id(C.Structure):
            _fields_ = [("volume", C.c_uint64), ("file_id", C.c_ubyte * 16)]
        class Basic(C.Structure):
            _fields_ = [("created", C.c_int64), ("accessed", C.c_int64),
                        ("written", C.c_int64), ("changed", C.c_int64),
                        ("attributes", W.DWORD)]
        self.Id = Id
        self.Basic = Basic

    def _checked(self, ok):
        if not ok:
            raise C.WinError(C.get_last_error())

    def open(self, path: Path, directory: bool, access: int = _READ,
             share: int = _SHARE_READ):
        flags = _OPEN_REPARSE_POINT | (_BACKUP_SEMANTICS if directory else 0)
        h = self.create(str(path), access, share, None, _OPEN_EXISTING, flags, None)
        if h == C.c_void_p(-1).value or h is None:
            raise C.WinError(C.get_last_error())
        try:
            basic = self.Basic()
            self._checked(self.query(h, 0, C.byref(basic), C.sizeof(basic)))
            if basic.attributes & _REPARSE:
                raise ValueError("reparse point rejected after opening")
            if bool(basic.attributes & _DIRECTORY) != directory:
                raise ValueError("unexpected object type")
            count = self.final(h, None, 0, 0)
            if count == 0 or count > 32767:
                raise OSError("final path unavailable")
            buffer = C.create_unicode_buffer(count + 1)
            n = self.final(h, buffer, len(buffer), 0)
            if n == 0 or n >= len(buffer):
                raise OSError("final path changed")
            actual = buffer.value
            if actual.startswith('\\\\?\\UNC\\'):
                raise ValueError("UNC staging unsupported")
            if not actual.startswith('\\\\?\\'):
                raise ValueError("unexpected final path syntax")
            canonical = actual[4:]
            if os.path.normcase(os.path.normpath(canonical)) != os.path.normcase(os.path.normpath(str(path))):
                raise ValueError("opened object path mismatch")
            fid = self.Id()
            self._checked(self.query(h, _FILE_ID_INFO, C.byref(fid), C.sizeof(fid)))
            return h, FileIdentity(fid.volume, bytes(fid.file_id))
        except BaseException:
            self.close(h)
            raise


def _local_absolute(path) -> Path:
    if os.name != "nt":
        raise OSError("Windows staging required")
    p = Path(path)
    if not p.is_absolute() or str(p).startswith('\\\\'):
        raise ValueError("local absolute Windows path required")
    if any(part in (".", "..") for part in p.parts):
        raise ValueError("noncanonical staging path")
    return p


@contextmanager
def _pin_file(api: _WindowsAPI, path: Path, component):
    if component.name != path.name or component.bytes <= 0 or len(component.sha256) != 64:
        raise ValueError("invalid component expectation")
    handle, identity = api.open(path, directory=False)
    import msvcrt
    try:
        fd = msvcrt.open_osfhandle(handle, os.O_RDONLY | os.O_BINARY)
    except BaseException:
        api.close(handle)
        raise
    # CRT owns handle from here through scope exit.
    with os.fdopen(fd, "rb") as stream:
        info = os.fstat(stream.fileno())
        if not stat.S_ISREG(info.st_mode) or info.st_size != component.bytes:
            raise ValueError("component size/type mismatch")
        if hashlib.file_digest(stream, "sha256").hexdigest() != component.sha256:
            raise ValueError("component digest mismatch")
        yield identity


@contextmanager
def pin_component(path, expected):
    """One guarded component. Prefer pin_inventory to pin parent directories."""
    path = _local_absolute(path)
    api = _WindowsAPI()
    with _pin_file(api, path, expected) as identity:
        yield identity


@contextmanager
def pin_inventory(root, components, *, with_acl_identities=False):
    """Hold parent directories plus RO component handles throughout caller scope.

    This is still NOT a launch permit: caller must own the staging root and
    establish verified Windows ACLs and loader dependency identity separately.
    """
    root = _local_absolute(root)
    components = tuple(components)
    names = [c.name for c in components]
    if not names or len({n.casefold() for n in names}) != len(names):
        raise ValueError("invalid inventory")
    if any(Path(n).name != n or '/' in n or '\\' in n or ':' in n or n in (".", "..") for n in names):
        raise ValueError("invalid component name")
    api = _WindowsAPI()
    with ExitStack() as stack:
        # Pin every ancestor including the volume root, then the owned stage.
        directories = list(reversed((root, *root.parents)))
        directory_ids = []
        for path in directories:
            handle, identity = api.open(path, directory=True)
            stack.callback(api.close, handle)
            directory_ids.append(identity)
        if len(set(directory_ids)) != len(directory_ids):
            raise ValueError("aliased directory identity")
        actual = {p.name.casefold() for p in root.iterdir()}
        if actual != {"ro", "rw"}:
            raise ValueError("staging root has unexpected entries")
        ro = root / "ro"
        rw = root / "rw"
        for path in (ro, rw):
            # rw must allow child-created outputs while the directory remains pinned.
            # Never grant FILE_SHARE_DELETE, so ordinary rename remains excluded.
            sharing = _SHARE_READ | _SHARE_WRITE if path == rw else _SHARE_READ
            handle, identity = api.open(path, directory=True, share=sharing)
            stack.callback(api.close, handle)
            if identity in directory_ids:
                raise ValueError("aliased staging directory")
            directory_ids.append(identity)
        if {p.name.casefold() for p in ro.iterdir()} != {n.casefold() for n in names}:
            raise ValueError("unexpected component inventory")
        identities = [stack.enter_context(_pin_file(api, ro / c.name, c)) for c in components]
        if len(set(identities)) != len(identities) or any(x in directory_ids for x in identities):
            raise ValueError("aliased component identity")
        if with_acl_identities:
            evidence = (("ro", directory_ids[-2]), ("rw", directory_ids[-1]))
            yield PinnedInventory(tuple(identities), evidence + tuple(
                (component.name, identity) for component, identity in zip(components, identities)
            ))
        else:
            yield tuple(identities)
