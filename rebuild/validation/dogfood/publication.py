"""Local publication locking and durability for campaign evidence."""
from contextlib import contextmanager
from contextvars import ContextVar
import ctypes
import errno
import fcntl
from functools import wraps
import os

_locked = ContextVar("locked_publication_directories", default=frozenset())


def sync_directory(path):
    descriptor = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(descriptor)
    finally:
        os.close(descriptor)


class PublicationDurabilityError(OSError):
    """The destination is visible; its directory entry could not be synchronized."""

    def __init__(self, destination, cause):
        self.destination = destination
        self.publication = {"path": str(destination), "effect": "published",
                            "directory_sync": "unconfirmed"}
        super().__init__(f"publication is visible at {destination}; directory synchronization failed: {cause}")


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
