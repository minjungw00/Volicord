"""Own Linux command groups until cleanup and process evidence are complete."""

from array import array
from contextlib import contextmanager
from contextvars import ContextVar
from dataclasses import dataclass
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shlex
import selectors
import signal
import subprocess
import termios
import threading
import time

from execution_evidence import command_outcome


class TerminationSignal(SystemExit):
    def __init__(self, number):
        super().__init__(128 + number)
        self.signal_number = number


def interrupted_by_signal(number, _frame):
    raise TerminationSignal(number)


def requested_signal(error):
    if isinstance(error, KeyboardInterrupt):
        return int(signal.SIGINT)
    if isinstance(error, TerminationSignal):
        return error.signal_number
    return None


def install_cli_termination_handler():
    signal.signal(signal.SIGTERM, interrupted_by_signal)


class Interruption:
    def __init__(self):
        self.error = None
        self.signal_number = None

    def remember(self, number, _frame):
        if self.error is None:
            self.signal_number = number
            self.error = KeyboardInterrupt() if number == signal.SIGINT else TerminationSignal(number)

    def check(self):
        if self.error is not None:
            raise self.error


_interruption = ContextVar("validation_process_interruption", default=None)


@contextmanager
def defer_interruptions():
    """Deliver owned CLI signals after cleanup, without changing child signal masks."""
    current = _interruption.get()
    if current is not None:
        yield current
        return
    current = Interruption()
    token = _interruption.set(current)
    handlers = {}
    try:
        if threading.current_thread() is threading.main_thread():
            for number in (signal.SIGINT, signal.SIGTERM, signal.SIGALRM):
                handler = signal.getsignal(number)
                if handler in (signal.default_int_handler, interrupted_by_signal):
                    handlers[number] = handler
                    signal.signal(number, current.remember)
        yield current
    finally:
        previous_mask = signal.pthread_sigmask(signal.SIG_BLOCK, handlers) if handlers else None
        try:
            for number, handler in handlers.items():
                signal.signal(number, handler)
        finally:
            _interruption.reset(token)
            if previous_mask is not None:
                signal.pthread_sigmask(signal.SIG_SETMASK, previous_mask)
    current.check()


def process_group_active(pid):
    # Reparented zombies cannot execute or keep streams open.
    uncertain = False
    try:
        for entry in Path("/proc").iterdir():
            if not entry.name.isdecimal():
                continue
            try:
                fields = (entry / "stat").read_text(errors="replace").rsplit(")", 1)[1].split()
                if int(fields[2]) == pid and fields[0] not in {"Z", "X"}:
                    return True
            except (FileNotFoundError, ProcessLookupError):
                continue
            except (OSError, ValueError, IndexError):
                uncertain = True
    except OSError:
        uncertain = True
    if not uncertain:
        return False
    try:
        os.killpg(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        # The group exists even when this check cannot signal it.
        pass
    return True


def cleanup_process_group(process, grace_seconds=1.0, kill_seconds=1.0):
    """Bound TERM, KILL and reaping, including when the group leader has exited."""
    sent, errors = [], []
    for number, seconds in ((signal.SIGTERM, grace_seconds), (signal.SIGKILL, kill_seconds)):
        try:
            active = process_group_active(process.pid)
        except OSError as error:
            errors.append(type(error).__name__)
            active = True
        if not active:
            break
        try:
            os.killpg(process.pid, number)
            sent.append(int(number))
        except ProcessLookupError:
            break
        except (OSError, ValueError, IndexError) as error:
            errors.append(type(error).__name__)
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            process.poll()
            try:
                if not process_group_active(process.pid):
                    break
            except (OSError, ValueError, IndexError) as error:
                errors.append(type(error).__name__)
                break
            time.sleep(min(0.01, max(0, deadline - time.monotonic())))
    try:
        process.wait(timeout=kill_seconds)
        complete = not process_group_active(process.pid)
    except (subprocess.TimeoutExpired, OSError, ValueError, IndexError) as error:
        errors.append(type(error).__name__)
        complete = False
    return {"complete": complete and not errors, "signals_sent": sent, "error_kinds": errors[:8]}


def start_process_group(argv, **kwargs):
    """Start a child whose dedicated group can be cleaned independently."""
    return subprocess.Popen(argv, start_new_session=True, **kwargs)


@contextmanager
def starting_process_group(argv, *, cleanup_grace_seconds, **kwargs):
    """Own a group until its caller finishes setting up the live session."""
    process = None
    try:
        with defer_interruptions() as interruption:
            interruption.check()
            process = start_process_group(argv, **kwargs)
            interruption.check()
            yield process
            interruption.check()
    except BaseException:
        if process is not None:
            with defer_interruptions():
                try:
                    cleanup_process_group(process, cleanup_grace_seconds, cleanup_grace_seconds)
                finally:
                    for stream in (process.stdin, process.stdout, process.stderr):
                        if stream is not None:
                            stream.close()
        raise


def wait_for_command(process, timeout, interruption):
    deadline = None if timeout is None else time.monotonic() + timeout
    while True:
        interruption.check()
        remaining = 0.05 if deadline is None else deadline - time.monotonic()
        try:
            process.wait(timeout=max(0, min(remaining, 0.05)))
            return
        except subprocess.TimeoutExpired:
            if remaining <= 0:
                raise


def relay_stdout_until_exit(process, forward, *, timeout=None, interruption=None):
    """Relay a child's pipe without letting an inherited writer hold up cleanup."""
    if process.stdout is None:
        raise ValueError("stdout relay requires a pipe")
    descriptor = process.stdout.fileno()
    deadline = time.monotonic() + timeout if timeout is not None else None
    with selectors.DefaultSelector() as selector:
        selector.register(descriptor, selectors.EVENT_READ)
        while process.poll() is None:
            if interruption is not None:
                interruption.check()
            remaining = deadline - time.monotonic() if deadline is not None else 0.05
            if remaining <= 0:
                raise subprocess.TimeoutExpired(process.args, timeout)
            if selector.select(timeout=min(0.05, remaining)):
                chunk = os.read(descriptor, 64 * 1024)
                if not chunk:
                    if interruption is not None:
                        wait_for_command(process, remaining if deadline is not None else None, interruption)
                        return process.returncode
                    return process.wait(timeout=remaining if deadline is not None else None)
                forward(chunk)

    # The main child is reaped. Drain the queued prefix once; the enclosing
    # command owner will handle any descendants that still hold the pipe.
    queued = array("i", [0])
    fcntl.ioctl(descriptor, termios.FIONREAD, queued, True)
    remaining = queued[0]
    while remaining:
        chunk = os.read(descriptor, min(remaining, 64 * 1024))
        if not chunk:
            break
        forward(chunk)
        remaining -= len(chunk)
    return process.returncode


@dataclass(frozen=True)
class CommandCompletion:
    returncode: int | None
    timed_out: bool
    interruption: BaseException | None
    cleanup: dict


def capture_command(argv, *, cwd, env, stdout, stderr, timeout, cleanup_grace_seconds, interruption,
                    stdin=subprocess.DEVNULL):
    """Run with caller-owned sinks and return only after group cleanup."""
    interruption.check()
    process = start_process_group(argv, cwd=cwd, env=env, stdin=stdin, stdout=stdout, stderr=stderr)
    timed_out, interrupted = False, None
    try:
        wait_for_command(process, timeout, interruption)
    except subprocess.TimeoutExpired:
        timed_out = True
    except BaseException as error:
        interrupted = error
    finally:
        cleanup = cleanup_process_group(process, cleanup_grace_seconds, cleanup_grace_seconds)
    return CommandCompletion(process.returncode, timed_out, interrupted or interruption.error, cleanup)


class Recorder:
    def __init__(self, root):
        self.root = root
        self.sequence = 0
        self.recorded_result = None

    def run(self, label, argv, env, *, cwd, timeout=300, cleanup_grace_seconds=1.0):
        self.recorded_result = None
        self.sequence += 1
        directory = self.root / "operations" / f"{self.sequence:03d}-{label}"
        directory.mkdir(parents=True)
        metadata = {"schema_version": 1, "argv": argv, "command": shlex.join(argv),
                    "working_directory": str(cwd), "started_at_unix_micros": time.time_ns() // 1_000}
        started = time.monotonic_ns()
        (directory / "command.json").write_text(json.dumps(metadata, indent=2, sort_keys=True) + "\n",
                                                encoding="utf-8")
        stdout_path, stderr_path = directory / "stdout.log", directory / "stderr.log"
        completion = spawn_error = None
        result = None

        def retain(value):
            (directory / "result.json").write_text(json.dumps(value, indent=2, sort_keys=True) + "\n",
                                                  encoding="utf-8")
            self.recorded_result = value

        try:
            with defer_interruptions() as interruption:
                with stdout_path.open("wb") as stdout, stderr_path.open("wb") as stderr:
                    try:
                        completion = capture_command(argv, cwd=cwd, env=env, stdout=stdout, stderr=stderr,
                                                     timeout=timeout, cleanup_grace_seconds=cleanup_grace_seconds,
                                                     interruption=interruption)
                    except (KeyboardInterrupt, TerminationSignal) as error:
                        if error is not interruption.error:
                            raise
                    except OSError as error:
                        spawn_error = f"{type(error).__name__}: {error}"
                        stderr.write((spawn_error + "\n").encode())
                interrupted = (completion.interruption if completion else None) or interruption.error
                code = completion.returncode if completion else None
                exit_code = code if code is not None and code >= 0 else None
                termination = {"kind": "signal", "number": -code} if code is not None and code < 0 else None
                cleanup = completion.cleanup if completion else None
                stop_cause = None
                if completion and completion.timed_out:
                    stop_cause = {"kind": "timeout", "timeout_seconds": timeout}
                elif interrupted is not None:
                    stop_cause = {"kind": "interruption", "exception_kind": type(interrupted).__name__}
                ended_at = time.time_ns() // 1_000
                duration = round((time.monotonic_ns() - started) / 1_000_000, 3)
                bindings = binding_error = None
                if spawn_error or (cleanup and cleanup["complete"]):
                    try:
                        bindings = {"stdout": stream_binding(stdout_path), "stderr": stream_binding(stderr_path)}
                    except OSError as error:
                        binding_error = {"kind": type(error).__name__, "errno": error.errno}
                result = {
                    **metadata, "ended_at_unix_micros": ended_at, "duration_ms": duration,
                    "exit_code": exit_code, "termination": termination, "stop_cause": stop_cause,
                    "cleanup": cleanup, "spawn_error": spawn_error, "stdout": str(stdout_path),
                    "stderr": str(stderr_path), "stream_bindings": bindings,
                    "stream_binding_error": binding_error, "outcome": command_outcome(
                        exit_code, cleanup, spawned=spawn_error is None, terminated=termination is not None,
                        stopped=stop_cause is not None, streams_bound=bindings is not None),
                }
                retain(result)
                if interrupted is not None:
                    raise interrupted
                interruption.check()
        except (KeyboardInterrupt, TerminationSignal) as error:
            if result is not None and result["stop_cause"] is None:
                result.update(outcome="terminated", stop_cause={
                    "kind": "interruption", "exception_kind": type(error).__name__})
                retain(result)
            raise
        return result


def stream_binding(path: Path) -> dict[str, str | int]:
    """Hash captured bytes after the writer's process group has been cleaned up."""
    with path.open("rb") as stream:
        before = os.fstat(stream.fileno())
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
        after = os.fstat(stream.fileno())
    if ((before.st_size, before.st_mtime_ns, before.st_ctime_ns)
            != (after.st_size, after.st_mtime_ns, after.st_ctime_ns)):
        raise OSError("captured stream changed during binding")
    return {"bytes": after.st_size, "sha256": digest}
