"""Local publication locking and durability for campaign evidence."""
from contextlib import contextmanager
from contextvars import ContextVar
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
