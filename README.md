# Volicord

Volicord helps you understand a repository, retain the evidence and reasons
behind your work, and recover that context in another session. The first
supported environment is Linux with the Codex CLI or IDE extension.

## Install on Linux

### Install from a release archive

Download the Linux archive for your architecture (`uname -m`),
`validation-evidence.tar.gz`, and `SHA256SUMS` into the same directory. The
archive contains the CLI, Viewer, and Codex MCP server. You can install it
without Git, Rust, Cargo, a C compiler, or Python.
[GitHub Releases](https://github.com/minjungw00/Volicord/releases)

In the download directory, verify both archives and continue when both checks pass.

```sh
sha256sum --check SHA256SUMS
```

Use the filename of the Linux archive you downloaded in the first line.

```sh
archive=volicord-0.1.0-x86_64-linux.tar.gz
mkdir -p "$HOME/.local/opt"
tar -xzf "$archive" -C "$HOME/.local/opt"
export PATH="$HOME/.local/opt/${archive%.tar.gz}/bin:$PATH"
volicord doctor check
```

Keep the three executables together in the extracted `bin/` directory. To use
this installation in new terminals, add that directory to `PATH` in your
shell startup file.

### Build from source

The source installer requires Rust and Cargo, a C compiler, and Python 3.11
or newer. Run these commands from the Volicord source checkout.

```sh
./install.sh
export PATH="$HOME/.local/bin:$PATH"
volicord doctor check
```

For custom install paths and Codex trust settings, see the
[Linux and Codex setup guide](docs/linux-codex-setup.md).

## Start in a repository

From the checkout you want to track, initialize a new Project and run the local
analysis. Use `status` and the Viewer to read the results, and `recall` when
resuming work.

```sh
volicord init "My project"
volicord analyze
volicord status
volicord recall
volicord viewer open
```

`analyze` records structural findings and coverage. With Codex integration
enabled, ask Codex to write a repository explanation when you want a guided
reading in the Viewer.

Run `volicord codex enable` to set up the integration for that repository.
In a Git worktree, this command requires `git` on `PATH`. Review its project and
SessionStart hook trust in Codex. Enable the integration only in repositories
you intend to use with Volicord.

The local Runtime Home stores Project context and retained evidence. To select
an explicit location, pass `--runtime /absolute/path` or set
`VOLICORD_RUNTIME_DIR`. Uninstalling the executables preserves Runtime data.

## Read and share context

The Viewer shows Project and Work descriptions, Decisions and Learning,
verification, and underlying evidence. Open the Viewer on loopback for live
reading, or export a self-contained HTML copy with
`volicord viewer export --output /absolute/viewer.html`. Use
`volicord document preview handoff-resume` for a handoff document, or
`volicord context export --output /absolute/project.volicord.json` for a
portable context bundle. [Viewer](crates/volicord-viewer/README.md)

To restore a Project from a bundle, run these commands in the new checkout.
Use the Project ID printed by the import and the same Runtime Home throughout.

```sh
volicord context import --input /absolute/project.volicord.json
volicord --project PROJECT_ID bind
volicord recall
```

Analysis can run locally. A background semantic provider requires Project
opt-in and explicit confirmation for the exact source transmission.
[Privacy and provider boundary](docs/design/privacy-and-provider-boundary.md)

## Develop and validate

The root Cargo workspace builds all three executables. Run
`cargo test --locked --workspace --all-targets --all-features` for the Rust
suite. [Validation and release evidence](validation/README.md)
