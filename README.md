# Volicord

Volicord helps you understand a repository, retain the evidence and reasons
behind your work, and recover that context in another session. The first
supported environment is Linux with the Codex CLI or IDE extension.

## Install on Linux

Download the archive for your architecture from
[GitHub Releases](https://github.com/minjungw00/Volicord/releases) and follow the
[archive installation instructions](docs/linux-codex-setup.md#install-from-a-linux-release-archive).
The archive includes the CLI, Viewer and Codex MCP server and requires no build tools.

To build from source, run `./install.sh` from this repository. The source
installer requires Rust and Cargo, a C compiler, and Python 3.11 or newer.
[Source installation and Codex setup](docs/linux-codex-setup.md)

## Start in a repository

```sh
volicord init "My project"
volicord analyze
volicord status
volicord recall
volicord viewer open
```

Run `volicord codex enable` to set up the integration for that repository.
Review its project and SessionStart hook trust in Codex. Enable the integration
only in repositories you intend to use with Volicord.

The local Runtime Home stores Project context and retained evidence. To select
an explicit location, pass `--runtime /absolute/path` or set
`VOLICORD_RUNTIME_DIR`. A new Runtime starts with clean initialization.
Uninstalling the executables preserves Runtime data.

## Read and share context

The Viewer shows Project and Work descriptions, Decisions and Learning,
verification, and underlying evidence. Open the Viewer on loopback for live
reading, or export a self-contained HTML copy with
`volicord viewer export --output /absolute/viewer.html`. Use
`volicord document preview handoff-resume` for a handoff document, or
`volicord context export --output /absolute/project.volicord.json` for a
portable context bundle. [Viewer](crates/volicord-viewer/README.md)

Analysis can run locally. A background semantic provider requires Project
opt-in and explicit confirmation for the exact source transmission.
[Privacy and provider boundary](docs/design/privacy-and-provider-boundary.md)

## Develop and validate

The root Cargo workspace builds all three executables. Run
`cargo test --locked --workspace --all-targets --all-features` for the Rust
suite. [Validation and release evidence](validation/README.md)
