"""Exact ordered command contract for the maintained Final aggregate."""

FINAL_COMMANDS: tuple[tuple[str, ...], ...] = (
    (
        "cargo",
        "metadata",
        "--manifest-path",
        "rebuild/Cargo.toml",
        "--no-deps",
        "--format-version",
        "1",
    ),
    (
        "cargo",
        "fmt",
        "--manifest-path",
        "rebuild/Cargo.toml",
        "--all",
        "--",
        "--check",
    ),
    (
        "cargo",
        "clippy",
        "--manifest-path",
        "rebuild/Cargo.toml",
        "--workspace",
        "--all-targets",
        "--all-features",
        "--",
        "-D",
        "warnings",
    ),
    (
        "cargo",
        "test",
        "--manifest-path",
        "rebuild/Cargo.toml",
        "--workspace",
        "--all-targets",
        "--all-features",
    ),
)


FINAL_COMMAND_LABELS = tuple("cargo_" + argv[1] for argv in FINAL_COMMANDS)
