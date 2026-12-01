"""Process facts and verdicts used by capture, qualification and portable readers."""

PROCESS_OUTCOMES = ("succeeded", "failed", "terminated", "spawn_failed", "build_boundary_refused")


def valid_cleanup(cleanup):
    return (isinstance(cleanup, dict) and set(cleanup) == {"complete", "signals_sent", "error_kinds"}
            and type(cleanup["complete"]) is bool
            and isinstance(cleanup["signals_sent"], list)
            and all(type(number) is int and number in (9, 15) for number in cleanup["signals_sent"])
            and isinstance(cleanup["error_kinds"], list)
            and all(isinstance(kind, str) and kind.isidentifier() for kind in cleanup["error_kinds"]))


def cooperative_cleanup(cleanup):
    return (valid_cleanup(cleanup) and cleanup["complete"]
            and not cleanup["signals_sent"] and not cleanup["error_kinds"])


def clean_process_exit(exit_code, cleanup):
    return type(exit_code) is int and exit_code == 0 and cooperative_cleanup(cleanup)


def command_outcome(exit_code, cleanup, *, spawned=True, terminated=False, stopped=False, streams_bound=True):
    """Derive the command verdict from observed facts even when the child exits zero."""
    if not spawned:
        return "spawn_failed"
    if terminated or stopped:
        return "terminated"
    return "succeeded" if streams_bound and clean_process_exit(exit_code, cleanup) else "failed"


def nonnegative_integer(value):
    return value if type(value) is int and value >= 0 else None


def process_view(execution, *, spawn_failed=None):
    """Project raw observations into the path-free receipt used by gate stages."""
    termination = execution.get("termination")
    stop = execution.get("stop_cause")
    cleanup = execution.get("cleanup")
    outcome = execution.get("outcome")
    return {
        "exit_code": nonnegative_integer(execution.get("exit_code")),
        "wrapper_exit_code": nonnegative_integer(execution.get("wrapper_exit_code")),
        "outcome": outcome if outcome in PROCESS_OUTCOMES else None,
        "termination_signal": nonnegative_integer(termination.get("number")) if isinstance(termination, dict) else None,
        "stop_signal": nonnegative_integer(stop.get("signal")) if isinstance(stop, dict) else None,
        "terminated": termination is not None,
        "stopped": stop is not None,
        "spawn_failed": execution.get("spawn_error") is not None if spawn_failed is None else spawn_failed,
        "cleanup": cleanup if valid_cleanup(cleanup) else None,
    }


def valid_process_view(observed):
    return (isinstance(observed, dict) and set(observed) == set(process_view({}))
            and all(observed[key] is None or nonnegative_integer(observed[key]) is not None
                    for key in ("exit_code", "wrapper_exit_code", "termination_signal", "stop_signal"))
            and observed["outcome"] in (None, *PROCESS_OUTCOMES)
            and all(type(observed[key]) is bool for key in ("terminated", "stopped", "spawn_failed"))
            and (observed["cleanup"] is None or valid_cleanup(observed["cleanup"])))


def process_passed(observed):
    return (valid_process_view(observed)
            and observed["outcome"] == "succeeded"
            and observed["wrapper_exit_code"] == 0
            and observed["termination_signal"] is None and observed["stop_signal"] is None
            and command_outcome(observed["exit_code"], observed["cleanup"],
                                spawned=not observed["spawn_failed"], terminated=observed["terminated"],
                                stopped=observed["stopped"]) == "succeeded")


def portable_process_view(execution):
    return process_view(execution, spawn_failed=execution["spawn"]["status"] == "failed")


def command_passed(execution):
    return process_passed(process_view(execution))
