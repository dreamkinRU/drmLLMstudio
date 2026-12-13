"""CI-only, rollback-aware source injection into the disposable pinned upstream.

The transform is not a production updater and is never applied to GitHub. All
preconditions are checked before the first write. If a later local write fails,
restore the exact original bytes; unresolved rollback quarantines the checkout.
"""
from pathlib import Path
import hashlib
import os
import stat
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
PIN = "81e14e5567fab1b88236e0b89c6741e8aa5f8f58"
PRODUCTION_BLOB = "190aa4f73b02e65b7d517c71ec8ed05aed49363c"
MARKER = 'mod drm_production_launcher;'
EXTENSION = '''\n#[cfg(windows)]\nmod drm_native_file_identity;\n#[cfg(windows)]\nmod drm_native_acl_transaction;\n#[cfg(all(windows, feature = "drm-native-fixture"))]
pub(crate) mod drm_production_stdio_acceptance;\n'''
PUBLIC = '''\n#[cfg(all(windows, feature = "drm-native-fixture"))]
pub fn drm_production_stdio_acceptance(
    root: &std::path::Path, worker: [u8; 32], model: [u8; 32]
) -> Result<(), String> {
    backend::appcontainer::drm_production_stdio_acceptance::run(root, worker, model)
}\n'''
BIN = '''\n[[bin]]
name = "drm-production-stdio-acceptance"
path = "src/bin/drm-production-stdio-acceptance.rs"
required-features = ["drm-native-fixture"]
'''


class InjectionRollbackFailed(RuntimeError):
    """The disposable checkout must be discarded; its state is untrusted."""


def _git_blob_sha(data: bytes) -> str:
    header = f"blob {len(data)}\0".encode("ascii")
    return hashlib.sha1(header + data).hexdigest()


def _identity(path: Path) -> tuple[int, int]:
    """Best-effort local rename guard; not an OS-atomic deletion capability."""
    info = path.stat(follow_symlinks=False)
    if not stat.S_ISREG(info.st_mode):
        raise ValueError(f'not a regular owned source: {path}')
    return info.st_dev, info.st_ino


def _replace_atomic(path: Path, content: bytes) -> tuple[int, int]:
    """Replace an existing regular source file, preserving its mode."""
    fd, temporary = tempfile.mkstemp(prefix='.drm-r1-', dir=path.parent)
    try:
        with os.fdopen(fd, 'wb') as stream:
            stream.write(content)
            stream.flush()
            os.fsync(stream.fileno())
        os.chmod(temporary, stat.S_IMODE(path.stat().st_mode))
        os.replace(temporary, path)
        return _identity(path)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def _create_exclusive(path: Path, content: bytes) -> tuple[int, int]:
    """Keep the identity of our new file, including after an I/O failure.

    Never unlink a third-party replacement merely because its bytes match.
    This is still a disposable-CI best effort, not a race-free Win32 delete.
    """
    owned = None
    try:
        with path.open('xb') as stream:
            info = os.fstat(stream.fileno())
            owned = (info.st_dev, info.st_ino)
            stream.write(content)
            stream.flush()
            os.fsync(stream.fileno())
        if _identity(path) != owned:
            raise InjectionRollbackFailed('created source replaced during write; discard checkout')
        return owned
    except BaseException:
        if owned is not None:
            try:
                if _identity(path) != owned:
                    raise ValueError('created source replaced before cleanup')
                path.unlink()
            except BaseException as cleanup_error:
                raise InjectionRollbackFailed(
                    'new CI source ownership unresolved; discard checkout'
                ) from cleanup_error
        raise


def _text_replace_once(data: bytes, old: str, new: str, path: Path) -> bytes:
    original = data.decode('utf-8')
    if original.count(old) != 1 or new in original:
        raise ValueError(f'incompatible or previously patched upstream: {path}')
    return original.replace(old, new).encode('utf-8')


def prepare(root: Path, source: Path = HERE, *, expected_launcher_blob=PRODUCTION_BLOB):
    """Apply one reversible CI transform; no GitHub writes and no OS ACLs."""
    root = Path(root)
    source = Path(source)
    module = root / 'src/backend/appcontainer/mod.rs'
    lib = root / 'src/lib.rs'
    cargo = root / 'Cargo.toml'
    checked = root / 'src/backend/appcontainer/drm_production_launcher.rs'
    dest = root / 'src/backend/appcontainer/drm_production_stdio_acceptance.rs'
    binary = root / 'src/bin/drm-production-stdio-acceptance.rs'
    reviewed = source / 'production_stdio_acceptance.rs'
    reviewed_bin = source / 'production_stdio_acceptance_bin.rs'
    native_identity = source / 'native_file_identity.rs'
    native_output = root / 'src/backend/appcontainer/drm_native_file_identity.rs'
    acl_source = source / 'native_acl_transaction.rs'
    acl_output = root / 'src/backend/appcontainer/drm_native_acl_transaction.rs'

    # Preflight all paths (including symlinks) before altering the checkout.
    for path in (module, lib, cargo, checked):
        if not path.is_file() or path.is_symlink():
            raise ValueError(f'missing or redirected source: {path}')
    for path in (reviewed, reviewed_bin, native_identity, acl_source):
        if not path.is_file() or path.is_symlink():
            raise ValueError(f'missing reviewed acceptance source: {path}')
    if _git_blob_sha(checked.read_bytes()) != expected_launcher_blob:
        raise ValueError('production launcher source was modified')
    if (dest.exists() or dest.is_symlink() or binary.exists() or binary.is_symlink()
            or native_output.exists() or native_output.is_symlink()
            or acl_output.exists() or acl_output.is_symlink()):
        raise ValueError('preexisting acceptance source is forbidden')
    if binary.parent.exists() and (not binary.parent.is_dir() or binary.parent.is_symlink()):
        raise ValueError('unsafe binary output directory')

    orig_module, orig_lib, orig_cargo = (x.read_bytes() for x in (module, lib, cargo))
    orig_launcher = checked.read_bytes()
    if b'pub fn drm_native_fixture()' not in orig_lib:
        raise ValueError('native fixture not prepared')
    if b'[dependencies.drm-llm]' not in orig_cargo:
        raise ValueError('drm-llm dependency absent')
    replacement_module = _text_replace_once(orig_module, MARKER,
                                            MARKER + EXTENSION, module)
    # Keep one final LF: injected text precedes the upstream trailing LF.
    replacement_module = replacement_module.rstrip(b'\r\n') + b'\n'
    if PUBLIC.encode() in orig_lib or BIN.encode() in orig_cargo:
        raise ValueError('duplicate fixture injection')
    # Hash-locked Rust source transform: retain verified component handles, pin
    # directory identities and independently recheck immediately before spawn.
    launcher_pinned = _text_replace_once(
        orig_launcher,
        "    let _model_guard = verify_digest(&model, model_sha256)?;",
        "    let _model_guard = verify_digest(&model, model_sha256)?;\n"
        "    let _file_pin = super::drm_native_file_identity::PinnedLaunchFiles::verify(\n"
        "        root, &worker, &model, &_worker_guard, &_model_guard)?;",
        checked,
    )
    # Capture DACLs before upstream build_state mutates any staging object.
    launcher_pinned = _text_replace_once(
        launcher_pinned,
        "    let state = build_state(identity, &plan).map_err(err)?;",
        "    if cancelled() { return Err(\"exchange cancelled or expired\".into()); }\n"
        "    let mut _acl_snapshot = super::drm_native_acl_transaction::NativeAclTransaction::capture(\n"
        "        root, &_file_pin)?;\n"
        "    let _acl_sid = _acl_snapshot.bind_profile(identity)?;\n"
        "    _acl_snapshot.arm()?;\n"
        "    let state = match build_state(identity, &plan) {\n"
        "        Ok(state) => state,\n"
        "        Err(error) => {\n"
        "            _acl_snapshot.restore_or_abort();\n"
        "            return Err(err(error));\n"
        "        }\n"
        "    };",
        checked,
    )
    launcher_pinned = _text_replace_once(
        launcher_pinned,
        "    drop(live_child);\n    drop(sandbox);\n    let deleted = profile.delete().map_err(err);",
        "    drop(live_child);\n"
        "    let pin_status = _file_pin.check();\n"
        "    _acl_snapshot.restore_or_abort();\n"
        "    if let Err(error) = pin_status.and_then(|_| _file_pin.check()) {\n"
        "        eprintln!(\"RO/staging identity changed after scope: {error}\");\n"
        "        std::process::abort();\n"
        "    }\n"
        "    drop(sandbox);\n"
        "    let deleted = profile.delete().map_err(err);",
        checked,
    )
    launcher_pinned = _text_replace_once(
        launcher_pinned,
        "        let child = spawn::spawn(&sandbox, worker.into(), Vec::new(), true,",
        "        _file_pin.check()?;\n"
        "        _acl_snapshot.verify_profile_grants(&_acl_sid)?;\n"
        "        let child = spawn::spawn(&sandbox, worker.into(), Vec::new(), true,",
        checked,
    )
    # Fixture-only sibling access; original production source remains private.
    launcher_pinned = _text_replace_once(
        launcher_pinned,
        "fn verify_digest(path: &Path, expected: [u8; 32])",
        "pub(super) fn verify_digest(path: &Path, expected: [u8; 32])",
        checked,
    )
    plans = [
        (module, orig_module, replacement_module),
        (lib, orig_lib, orig_lib + PUBLIC.encode()),
        (cargo, orig_cargo, orig_cargo + BIN.encode()),
        (checked, orig_launcher, launcher_pinned),
        (native_output, None, native_identity.read_bytes()),
        (acl_output, None, acl_source.read_bytes()),
        (dest, None, reviewed.read_bytes()),
        (binary, None, reviewed_bin.read_bytes()),
    ]
    for path, _old, content in plans:
        if not content:
            raise ValueError(f'empty injected source: {path}')

    added_bin_dir = not binary.parent.exists()
    attempted = []
    created_files = {}
    written_sources = {}
    try:
        if added_bin_dir:
            binary.parent.mkdir()  # do not silently reuse an unexpected directory
        for path, old, content in plans:
            attempted.append((path, old, content))
            if old is None:
                created_files[path] = _create_exclusive(path, content)
            else:
                if path.read_bytes() != old:
                    raise ValueError(f'upstream changed during injection: {path}')
                written_sources[path] = _replace_atomic(path, content)
        # Recheck both the bytes and the *created object*, not just its name.
        # A concurrent same-byte replacement must never be accepted as ours.
        for path, old, content in plans:
            identity = created_files[path] if old is None else written_sources[path]
            if _identity(path) != identity or path.read_bytes() != content:
                raise ValueError(f'CI source replaced during injection: {path}')
    except BaseException as original_error:
        failures = []
        for path, old, content in reversed(attempted):
            try:
                if old is None:
                    if path.exists() or path.is_symlink():
                        if (path not in created_files or path.is_symlink()
                                or _identity(path) != created_files[path]
                                or path.read_bytes() != content):
                            raise ValueError('unowned or changed source before rollback')
                        path.unlink()
                else:
                    current = path.read_bytes()
                    if current == old:
                        continue
                    if (current != content or path not in written_sources
                            or _identity(path) != written_sources[path]):
                        raise ValueError('written source ownership changed before rollback')
                    _replace_atomic(path, old)
            except BaseException as rollback_error:
                failures.append((path, rollback_error))
        if added_bin_dir:
            try:
                binary.parent.rmdir()  # only when empty
            except BaseException as rollback_error:
                failures.append((binary.parent, rollback_error))
        if failures:
            raise InjectionRollbackFailed(
                'CI source injection rollback unresolved; discard disposable upstream checkout'
            ) from failures[0][1]
        raise original_error


def main():
    if os.environ.get('GITHUB_ACTIONS') != 'true':
        raise RuntimeError('preparation allowed only in disposable CI')
    root = HERE / 'upstream'
    actual = subprocess.check_output(['git', '-C', str(root), 'rev-parse', 'HEAD'], text=True).strip()
    if actual != PIN:
        raise RuntimeError('unexpected upstream commit')
    prepare(root)
    subprocess.run(['git', '-C', str(root), 'diff', '--check'], check=True)


if __name__ == '__main__':
    main()
