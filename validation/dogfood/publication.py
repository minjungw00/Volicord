"""Local publication locking and durability for campaign evidence."""
from contextlib import contextmanager
from contextvars import ContextVar
import ctypes
import errno
import fcntl
from functools import wraps
from dataclasses import dataclass
import os
from pathlib import Path
import shutil
import tempfile

from evidence_paths import safe_path, verify_file_binding

_locked = ContextVar("locked_publication_directories", default=frozenset())


def sync_directory(path):
    descriptor = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(descriptor)
    finally:
        os.close(descriptor)


class PublicationDurabilityError(OSError):
    """The destination is visible; its directory entry could not be synchronized."""

    def __init__(self, destination, cause, *, effect="published"):
        self.destination = destination
        self.publication = {"path": str(destination), "effect": effect,
                            "directory_sync": "unconfirmed"}
        super().__init__(f"publication at {destination} is {effect}; directory synchronization failed: {cause}")


def rename_directory_no_replace(source, destination):
    """Publish a staged directory with the kernel's exclusive destination check."""
    libc = ctypes.CDLL(None, use_errno=True)
    try:
        rename = libc.renameat2
    except AttributeError as error:
        raise OSError(errno.ENOTSUP, "exclusive directory publication is unavailable") from error
    rename.argtypes = (ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint)
    rename.restype = ctypes.c_int
    at_fdcwd = -100
    rename_noreplace = 1
    source_bytes, destination_bytes = os.fsencode(source), os.fsencode(destination)
    if b"\0" in source_bytes or b"\0" in destination_bytes:
        raise ValueError("publication paths cannot contain NUL bytes")
    if rename(at_fdcwd, source_bytes, at_fdcwd, destination_bytes, rename_noreplace):
        error = ctypes.get_errno()
        raise OSError(error, os.strerror(error), destination)


@contextmanager
def directory_lock(path):
    """Serialize writers on the directory inode; process exit releases the lock."""
    key = (os.getpid(), path.resolve())
    held = _locked.get()
    if key in held:
        yield
        return
    descriptor = os.open(key[1], os.O_RDONLY | os.O_DIRECTORY)
    try:
        fcntl.flock(descriptor, fcntl.LOCK_EX)
        token = _locked.set(held | {key})
        try:
            yield
        finally:
            _locked.reset(token)
    finally:
        os.close(descriptor)


def serialized_mutation(function):
    @wraps(function)
    def locked(root, *args, **kwargs):
        with directory_lock(root):
            return function(root, *args, **kwargs)
    return locked


@dataclass(frozen=True)
class SealedFile:
    path: Path
    binding: dict
    maximum: int


def ensure_directory(path):
    """Make this directory and its path back to the mount root durable."""
    missing = []
    current = path
    while not current.is_dir():
        if current.exists() or current.is_symlink():
            raise NotADirectoryError(current)
        missing.append(current)
        current = current.parent
    for directory in reversed(missing):
        directory.mkdir(exist_ok=True)
        sync_directory(directory.parent)
    # A previous attempt may have created the existing prefix and failed to
    # sync its parent. Durability cannot be inferred from existence alone.
    current = current.resolve()
    device = current.stat().st_dev
    while current != current.parent and current.parent.stat().st_dev == device:
        current = current.parent
        sync_directory(current)


def publish_directory(destination, files):
    """Publish bytes or staged files at a new immutable destination."""
    destination = destination.absolute()
    ensure_directory(destination.parent)
    descriptor = os.open(destination.parent, os.O_RDONLY | os.O_DIRECTORY | os.O_CLOEXEC)
    try:
        _publish_pinned_directory(descriptor, destination, files)
    finally:
        os.close(descriptor)


@contextmanager
def publish_file(destination):
    """Stage and verify a private file before linking it at a new destination."""
    destination = destination.absolute()
    descriptor = os.open(destination.parent, os.O_RDONLY | os.O_DIRECTORY | os.O_CLOEXEC)
    try:
        parent = Path('/proc/self/fd') / str(descriptor)
        with tempfile.TemporaryDirectory(prefix=".publication-", dir=parent) as scratch:
            staged = Path(scratch) / destination.name
            yield staged
            staged.chmod(0o600)
            with staged.open("rb") as stream:
                os.fsync(stream.fileno())
            _require_named_directory(descriptor, destination.parent)
            os.link(staged, parent / destination.name)
            try:
                _confirm_publication_directory(descriptor, destination.parent)
            except OSError as error:
                raise PublicationDurabilityError(destination, error) from error
    finally:
        os.close(descriptor)


def _require_named_directory(descriptor, path):
    if not os.path.samestat(os.fstat(descriptor), path.stat()):
        raise OSError(errno.ESTALE, 'publication parent moved', path)


def _publish_pinned_directory(descriptor, destination, files):
    # Path-based staging helpers are anchored in the open directory, including
    # cleanup after the directory is renamed. Publication uses Linux renameat2.
    parent = Path('/proc/self/fd') / str(descriptor)
    pinned_destination = parent / destination.name
    _require_named_directory(descriptor, destination.parent)
    if pinned_destination.exists() or pinned_destination.is_symlink():
        raise ValueError("review destination is immutable and already exists")
    stage = Path(tempfile.mkdtemp(prefix=".qualitative-review-", dir=parent))
    try:
        for name, data in sorted(files.items()):
            path = safe_path(stage, name)
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as out:
                if isinstance(data, SealedFile):
                    try:
                        verify_file_binding(data.path, data.binding, data.maximum, output=out)
                    except ValueError as error:
                        raise ValueError(f"sealed publication input changed: {name}") from error
                elif isinstance(data, Path):
                    with data.open("rb") as source:
                        shutil.copyfileobj(source, out)
                else:
                    out.write(data)
                out.flush()
                os.fchmod(out.fileno(), 0o600 if name == "draft.json" else 0o400)
                os.fsync(out.fileno())
        for directory, _, _ in os.walk(stage, topdown=False):
            sync_directory(Path(directory))
        try:
            _require_named_directory(descriptor, destination.parent)
            rename_directory_no_replace(stage, pinned_destination)
        except FileExistsError as error:
            raise ValueError("review destination is immutable and already exists") from error
        stage = None
        try:
            _confirm_publication_directory(descriptor, destination.parent)
        except OSError as error:
            raise PublicationDurabilityError(destination, error) from error
    finally:
        if stage is not None:
            shutil.rmtree(stage)


def _confirm_publication_directory(descriptor, path):
    os.fsync(descriptor)
    _require_named_directory(descriptor, path)
