"""Experimental Win32 DACL transaction backend for exclusively owned staging.

Uses handle-based GetSecurityInfo/SetSecurityInfo and full DACL byte snapshots.
Must be invoked with the SAME AppContainer SID that the native launcher uses.
Not integrated with sandboxrs-windows build_state/profile lifecycle yet.
No recursive grants; caller explicitly enumerates every file/directory handle.
"""
from __future__ import annotations

from dataclasses import dataclass
import ctypes as C
import os
from pathlib import Path, PureWindowsPath
from windows_staging import FileIdentity, _WindowsAPI, _local_absolute

_SE_FILE_OBJECT = 1
_DACL_SECURITY_INFORMATION = 4
_PROTECTED_DACL_SECURITY_INFORMATION = 0x80000000
_UNPROTECTED_DACL_SECURITY_INFORMATION = 0x20000000
_SE_DACL_PROTECTED = 0x1000
_READ_CONTROL = 0x20000
_WRITE_DAC = 0x40000
_FILE_READ_ATTRIBUTES = 0x80
_GRANT_ACCESS = 1
_TRUSTEE_IS_SID = 0
_TRUSTEE_IS_UNKNOWN = 0
_FILE_GENERIC_READ = 0x120089
_FILE_GENERIC_EXECUTE = 0x1200A0
_FILE_GENERIC_WRITE = 0x120116


@dataclass(frozen=True)
class DescriptorSnapshot:
    identity: object
    dacl: bytes
    protected: bool


def validate_appcontainer_sid(value):
    """Reject broad and malformed principals before invoking Win32."""
    import re
    # A named AppContainer SID is S-1-15-2 followed by eight 32-bit
    # hash components. S-1-15-2-1 and -2 are broad package principals.
    if not isinstance(value, str) or re.fullmatch(
        r"S-1-15-2-(?:0|[1-9][0-9]*)(?:-(?:0|[1-9][0-9]*)){7}", value,
    ) is None:
        raise ValueError("specific named AppContainer SID required")
    fields = value.split('-')[4:]
    if len(fields) != 8 or any(int(part) > 0xFFFFFFFF for part in fields):
        raise ValueError("invalid AppContainer SID subauthority")
    return value


def validate_acl_scope(root, targets):
    """Portable pre-Win32 containment check, not proof of stage ownership.

    Reject broad/ancestor/ADS targets before opening security descriptors.
    Every target must be an enumerated file beneath the stage or exactly ro/rw.
    The stage root itself is not granted to avoid propagating broad ACLs.
    """
    if not isinstance(targets, dict) or not targets:
        raise ValueError("invalid ACL target inventory")
    stage = PureWindowsPath(str(root))
    if not stage.is_absolute() or not stage.drive or str(stage).startswith('\\'):
        raise ValueError("local Windows stage root required")
    if len(stage.parts) < 3 or not stage.name.lower().startswith('drm-'):
        raise ValueError("dedicated DRM stage required")
    if any(part in ('.', '..') for part in stage.parts):
        raise ValueError("noncanonical stage")
    seen_paths = set()
    for key, entry in targets.items():
        if not isinstance(key, str) or not key or not isinstance(entry, tuple) or len(entry) != 2:
            raise ValueError("invalid ACL target")
        path, is_dir = entry
        candidate = PureWindowsPath(str(path))
        if not isinstance(is_dir, bool) or not candidate.is_absolute() or any(
            part in ('.', '..') for part in candidate.parts
        ) or ':' in candidate.name:
            raise ValueError("invalid ACL target path")
        relative = candidate.relative_to(stage) if candidate.is_relative_to(stage) else None
        if relative is None or len(relative.parts) not in (1, 2):
            raise ValueError("ACL target outside owned stage")
        if is_dir and (relative.parts not in [('ro',), ('rw',)]):
            raise ValueError("unexpected ACL directory")
        if not is_dir and (len(relative.parts) != 2 or relative.parts[0].lower() != 'ro'):
            raise ValueError("unexpected ACL file")
        identity = str(candidate).casefold()
        if identity in seen_paths:
            raise ValueError("duplicate or aliased ACL path")
        seen_paths.add(identity)
    return stage


def validate_acl_identity_binding(targets, expected, observed):
    """Require exact stage-pinned identities before a single ACL mutation.

    Names/paths alone are insufficient: every target must refer to the same
    volume and 128-bit file ID that the owning staging scope retained.
    No caller-controlled fallback to identity-less ACL grants is permitted.
    """
    if (not isinstance(targets, dict) or not targets
            or not isinstance(expected, dict) or not isinstance(observed, dict)
            or set(expected) != set(targets) or set(observed) != set(targets)):
        raise ValueError('incomplete ACL identity binding')
    identities = []
    for key in targets:
        identity = expected[key]
        if (not isinstance(identity, FileIdentity)
                or len(identity.file_id) != 16 or identity.volume < 0
                or identity != observed[key]):
            raise ValueError(f'ACL file identity mismatch: {key}')
        identities.append(identity)
    if len(set(identities)) != len(identities):
        raise ValueError('aliased ACL file identities')
    return True


class WindowsAclBackend:
    """Handle-owned DACL backend implementing acl_transaction.grant_transaction.

    Call only on a fresh isolated staging root; do not grant ancestor/system ACLs.
    Caller must quarantine root if RollbackFailed is raised.
    """

    def __init__(self, targets: dict[str, tuple[Path, bool]], *, root=None, expected_identities=None):
        if os.name != "nt":
            raise OSError("native Windows security descriptors required")
        if root is None:
            raise ValueError("owned stage root is required")
        validate_acl_scope(root, targets)
        if not isinstance(expected_identities, dict) or set(expected_identities) != set(targets):
            raise ValueError("exact pinned ACL identities required")
        self.expected_identities = expected_identities.copy()
        self.api = _WindowsAPI()
        self.targets = {name: (_local_absolute(path), is_dir) for name, (path, is_dir) in targets.items()}
        self.opened = {}
        self._closed = False
        from ctypes import wintypes as W
        self.W = W
        adv = C.WinDLL("advapi32", use_last_error=True)
        k32 = C.WinDLL("kernel32", use_last_error=True)
        self.get_info = adv.GetSecurityInfo
        self.get_info.argtypes = [W.HANDLE, W.DWORD, W.DWORD, C.POINTER(C.c_void_p),
                                  C.POINTER(C.c_void_p), C.POINTER(C.c_void_p),
                                  C.POINTER(C.c_void_p), C.POINTER(C.c_void_p)]
        self.get_info.restype = W.DWORD
        self.set_info = adv.SetSecurityInfo
        self.set_info.argtypes = [W.HANDLE, W.DWORD, W.DWORD, C.c_void_p,
                                  C.c_void_p, C.c_void_p, C.c_void_p]
        self.set_info.restype = W.DWORD
        self.get_control = adv.GetSecurityDescriptorControl
        self.get_control.argtypes = [C.c_void_p, C.POINTER(W.WORD), C.POINTER(W.DWORD)]
        self.get_control.restype = W.BOOL
        self.get_acl_info = adv.GetAclInformation
        self.get_acl_info.argtypes = [C.c_void_p, C.c_void_p, W.DWORD, W.DWORD]
        self.get_acl_info.restype = W.BOOL
        self.convert_sid = adv.ConvertStringSidToSidW
        self.convert_sid.argtypes = [W.LPCWSTR, C.POINTER(C.c_void_p)]
        self.convert_sid.restype = W.BOOL
        self.set_entries = adv.SetEntriesInAclW
        self.set_entries.restype = W.DWORD
        self.local_free = k32.LocalFree
        self.local_free.argtypes = [C.c_void_p]
        self.local_free.restype = C.c_void_p
        class ACLSize(C.Structure):
            _fields_ = [("AceCount", W.DWORD), ("AclBytesInUse", W.DWORD), ("AclBytesFree", W.DWORD)]
        self.ACLSize = ACLSize
        class Trustee(C.Structure):
            _fields_ = [("pMultipleTrustee", C.c_void_p), ("MultipleTrusteeOperation", W.DWORD),
                        ("TrusteeForm", W.DWORD), ("TrusteeType", W.DWORD), ("ptstrName", C.c_void_p)]
        class Entry(C.Structure):
            _fields_ = [("grfAccessPermissions", W.DWORD), ("grfAccessMode", W.DWORD),
                        ("grfInheritance", W.DWORD), ("Trustee", Trustee)]
        self.Trustee = Trustee
        self.Entry = Entry

    def __enter__(self):
        try:
            for name, (path, is_dir) in self.targets.items():
                self.opened[name] = self.api.open(path, is_dir,
                    _READ_CONTROL | _WRITE_DAC | _FILE_READ_ATTRIBUTES)
            validate_acl_identity_binding(
                self.targets, self.expected_identities,
                {name: pair[1] for name, pair in self.opened.items()},
            )
            return self
        except BaseException:
            self.close()
            raise

    def close(self):
        if self._closed:
            return
        self._closed = True
        for handle, _ in reversed(list(self.opened.values())):
            self.api.close(handle)
        self.opened.clear()

    def __exit__(self, _typ, _value, _tb):
        self.close()

    def _dacl(self, name):
        handle, identity = self.opened[name]
        dacl = C.c_void_p()
        descriptor = C.c_void_p()
        rc = self.get_info(handle, _SE_FILE_OBJECT, _DACL_SECURITY_INFORMATION,
                           None, None, C.byref(dacl), None, C.byref(descriptor))
        if rc:
            raise OSError(rc, "GetSecurityInfo failed")
        try:
            if not dacl.value:
                raise PermissionError("NULL DACL is prohibited")
            info = self.ACLSize()
            if not self.get_acl_info(dacl, C.byref(info), C.sizeof(info), 2):
                raise C.WinError(C.get_last_error())
            if info.AclBytesInUse < 8 or info.AclBytesInUse > 1_048_576:
                raise ValueError("invalid ACL size")
            control = self.W.WORD()
            revision = self.W.DWORD()
            if not self.get_control(descriptor, C.byref(control), C.byref(revision)):
                raise C.WinError(C.get_last_error())
            return DescriptorSnapshot(identity, C.string_at(dacl, info.AclBytesInUse),
                                      bool(control.value & _SE_DACL_PROTECTED))
        finally:
            self.local_free(descriptor)

    def snapshot(self, name):
        return self._dacl(name)

    def _set(self, name, acl, protected):
        handle, _ = self.opened[name]
        flags = _DACL_SECURITY_INFORMATION | (
            _PROTECTED_DACL_SECURITY_INFORMATION if protected
            else _UNPROTECTED_DACL_SECURITY_INFORMATION)
        rc = self.set_info(handle, _SE_FILE_OBJECT, flags, None, None, acl, None)
        if rc:
            raise OSError(rc, "SetSecurityInfo failed")

    def grant(self, name, appcontainer_sid):
        # Never accept broad SIDs, SDDL or generic user SID from test input.
        appcontainer_sid = validate_appcontainer_sid(appcontainer_sid)
        initial = self.snapshot(name)
        sid = C.c_void_p()
        if not self.convert_sid(appcontainer_sid, C.byref(sid)):
            raise C.WinError(C.get_last_error())
        new_acl = C.c_void_p()
        old_acl = C.create_string_buffer(initial.dacl)
        try:
            permissions = _FILE_GENERIC_READ | _FILE_GENERIC_EXECUTE
            if name == "rw":
                permissions |= _FILE_GENERIC_WRITE
            # No implicit recursive grant; every child is enumerated by caller.
            trustee = self.Trustee(None, 0, _TRUSTEE_IS_SID, _TRUSTEE_IS_UNKNOWN, sid)
            entry = self.Entry(permissions, _GRANT_ACCESS, 0, trustee)
            self.set_entries.argtypes = [self.W.ULONG, C.POINTER(self.Entry), C.c_void_p,
                                         C.POINTER(C.c_void_p)]
            rc = self.set_entries(1, C.byref(entry), old_acl, C.byref(new_acl))
            if rc:
                raise OSError(rc, "SetEntriesInAclW failed")
            self._set(name, new_acl, initial.protected)
        finally:
            if new_acl.value:
                self.local_free(new_acl)
            self.local_free(sid)

    def restore(self, name, snapshot):
        if self.opened[name][1] != snapshot.identity:
            raise ValueError("ACL file identity changed")
        original = C.create_string_buffer(snapshot.dacl)
        self._set(name, original, snapshot.protected)
