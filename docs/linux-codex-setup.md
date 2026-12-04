# Linux and Codex setup

## Install from a Linux release archive

Find the archive for your architecture (`uname -m`) on the
[GitHub Releases page](https://github.com/minjungw00/Volicord/releases). Download it,
`validation-evidence.tar.gz` and `SHA256SUMS` into the same directory. Run
`sha256sum --check SHA256SUMS` there and continue when both archives verify.

```sh
archive=volicord-0.1.1-x86_64-linux.tar.gz
mkdir -p "$HOME/.local/opt"
tar -xzf "$archive" -C "$HOME/.local/opt"
export PATH="$HOME/.local/opt/${archive%.tar.gz}/bin:$PATH"
volicord doctor check
```

Use the filename you downloaded. Keep `volicord`, `volicord-mcp` and
`volicord-viewer` together in the extracted `bin/`. Add its absolute path to
your shell startup file to use the same release in new terminals. The archive
also includes third-party notices and a release manifest. Git, Rust, Cargo, a
C compiler and Python are unnecessary for archive installation. To activate
Codex integration inside a Git worktree, provide `git` on `PATH`.

## Install from source

From the repository root, use the Linux source installer:

```text
./install.sh
```

The local installer requires Cargo/Rust, a native C compiler (for bundled SQLite and QuickJS), and Python 3.11 or newer. It preserves
Cargo build streams and artifact identities under ignored `.local/builds/`
and installs the executable paths returned by that build, including custom Cargo
targets.

The installer builds and installs `volicord`, `volicord-viewer`, and
`volicord-mcp` under `$HOME/.local/bin` by default. It initializes only the
current runtime at `$XDG_DATA_HOME/volicord` or
`$HOME/.local/share/volicord`. `--prefix` and `--runtime-dir` accept explicit
absolute alternatives. The installer does not look for or interpret any other
runtime.

General diagrams use the locally embedded ELK 0.11.1 / rquickjs 0.11.0 engine.
Installed reads, later new publications and native exports require no Node, npm,
Graphviz executable, CDN or development source files. Engine code and conservative
text metrics are in the Viewer executable; the browser receives the same derived SVG
as a script-free export. The installer verifies pinned distribution/license bytes
before building and installs upstream notices plus an engine/executable identity
manifest under `<prefix>/share/volicord/licenses/diagram-layout/`.
The Viewer also bundles a Hangul font fallback for live and offline reading. Its
license and provenance are under `<prefix>/share/volicord/licenses/reader-font/`.
Uninstall removes the executables and owned notices while preserving unrelated
files and canonical data.

Installation does not register a user-global MCP server. Explicitly authorize
each repository that should expose Volicord to Codex:

```text
volicord --repository /absolute/repository codex enable
```

## Repository workflow CLI

Run `init` in a checkout when creating a new Project. Ordinary commands use
that checkout's binding to resolve the Project. `--repository /absolute/path`
selects another checkout and `--project PROJECT_ID` selects a Project directly.

```text
volicord init "Project name"
volicord status
volicord analyze
volicord recall
volicord questions
volicord decisions
volicord document preview handoff-resume
volicord viewer open
volicord context export --output /absolute/project.volicord.json
volicord privacy status
volicord doctor check
volicord doctor repair
volicord doctor reindex
```

To restore an existing Project, import its bundle and bind the new checkout.
Use the Project ID shown by `context import` and keep the same Runtime Home for
all three commands. Run them from the new checkout or pass the same
`--repository /absolute/checkout` option.

```text
volicord context import --input /absolute/project.volicord.json
volicord --project PROJECT_ID bind
volicord recall
```

When Codex reports that a checkout has no Project binding, choose whether to
create a Project or connect one you already have. If another Project already
owns the checkout, use an unbound checkout to connect the restored Project.

`analyze` records local structure and coverage. To create a guided repository
explanation for the Viewer, ask Codex to write one after enabling integration.

The supported production background semantic provider identity is
`openai-codex`. It reuses the installed Codex CLI login and requires an
explicit model plus exact Project source scopes:

```text
volicord advanced records source --host codex --session <SESSION> --text "enable bounded background semantics"
volicord privacy enable openai-codex <MODEL> --source <USER_SOURCE_ID> --scope src/bounded.rs
```

Provider opt-in is not transmission approval. Each source-bearing operation
still requires the exact Guarded confirmation shown for that operation. The
adapter reads neither credential files nor tokens; an unavailable executable or
Codex login yields `provider_unavailable`, and the Codex CLI transport reports
provider-side deletion as unsupported. `VOLICORD_CODEX_EXECUTABLE` may select an
explicit Codex CLI path for a controlled installation; it does not carry or
authorize credentials.

Output is human-readable by default. Add `--json` for automation and
`--locale ko` for bundled Korean fixed strings. Use `volicord --help` and
command-level `--help` to discover options and examples. Canonical audit,
Candidate inspection, explicit Checkpoint recording, and the Guarded CLI
fallback are grouped under `volicord advanced`.

`--runtime /absolute/runtime` or `VOLICORD_RUNTIME_DIR` selects the Runtime Home
recorded for that repository. Enable canonicalizes the repository, locates the
installed sibling `volicord-mcp`, and owns only
`mcp_servers.volicord`, one `hooks.SessionStart` matcher group for
`startup|resume|clear|compact`, and `.codex/volicord-integration.json` in the
repository-local `.codex/config.toml` layer. The MCP server is enabled and
required, so a broken installation fails Codex startup or resume.

Codex loads this project layer only after the user trusts the repository. Review
and trust the exact command hook through Codex `/hooks`; Volicord never marks a
repository or hook trusted. The CLI and IDE extension share these Codex config
layers, so no plugin or AGENTS.md change is needed.

The SessionStart context resolves the repository and performs bounded Recall
before project work, or establishes a Goal and repository baseline for a new
Project. It does not require every task to create a Question. After inspecting
the repository and applicable accepted contracts and Decisions, the agent
classifies an outcome in this order: already settled by inspectable authority,
a delegated implementation choice, exploratory uncertainty, or an unresolved
material user-owned outcome. Facts are researched, delegated details remain
agent-owned, and exploratory uncertainty may use research, a bounded prototype,
deferment, or a revisit basis. Only the final class stops before the outcome is
chosen or implemented and uses the existing Inquiry and Decision path.

Materiality follows consequence and ownership. Before asking, the agent
identifies every independently material user-owned dimension. A recommendation
or preferred implementation is not user authority and cannot silently resolve
another material dimension. Independently material dimensions require explicit
authority; genuinely coupled dimensions may share one Question only when its
alternatives disclose the material consequences across every coupled dimension.
Trivial implementation details do not become Questions. Once the branch is
resolved, ordinary repository edits require no approval ceremony.

Call `materiality_review` with `action=draft` before recording or revising the
review. That response contains each discovery-owned choice and a catalog of the
same closed judgment schemas used by host validation: exact required,
allowed, and forbidden fields; fixed enum values; server-derived Goal and
Source identities; both learning-value shapes; both learning-participation
shapes; and the current record/revise request identity. Choose a semantic
variant for each returned choice and assemble the request from its prefilled
fields. A validation-error round trip is not required to discover the payload
shape, and placeholder semantic values should not be submitted.

The same draft exposes `authority_learning_routing`. A request to learn,
compare, reason first, or select an implementation approach for learning does
not by itself make the underlying product outcome user-owned. Active,
deliberation-worthy learning on agent-owned or explicitly delegated authority
uses `learning_deliberation`; its selection is non-Decision implementation
basis. A genuinely user-owned material outcome still uses Question and an
explicit current-host Decision. Follow the workflow warning and do not use
Candidate Question or `decision_record` merely to persist a learner selection.

For Git worktrees, files newly created by Volicord are added only to that
worktree's repository-local Git exclusions. A tracked `.codex/config.toml` or
ownership manifest is a conflict. An untracked local config can be merged when
it has no `mcp_servers.volicord` entry or Volicord hook; unrelated settings and
hooks are preserved.

Remove only Volicord-owned repository activation with:

```text
volicord --repository /absolute/repository codex disable
```

Disable rejects changed ownership state instead of guessing, removes its exact
MCP table, SessionStart matcher group, manifest, and local exclusion block, and
preserves every unrelated config or hook. It does not delete Runtime Home or
canonical Project data.

If an earlier Git worktree registration used a path-based exclusion claim, run
`codex disable` in the registered worktree before enabling it again. This lets
Volicord verify the old claim against the original ownership manifest and remove
only its exclusions. A new registration uses the Git worktree's stable identity.

The host reports connection failure separately from Project capability
degradation. On stdin EOF or Codex restart, the stdio adapter exits without a
background daemon or child process.

Portable conflict handling uses the canonical three-way comparison and merge
owner through these CLI commands:

```text
volicord context compare --input INCOMING_BUNDLE [--base COMMON_BASE_BUNDLE]
volicord context merge --input INCOMING_BUNDLE [--base COMMON_BASE_BUNDLE]
volicord context resolve --input INCOMING_BUNDLE --conflict-set CONFLICT_SET --revision REVISION --source USER_SOURCE --mode MODE [--base COMMON_BASE_BUNDLE] [--merged-bundle EXPLICIT_MERGED_BUNDLE]
```

`MODE` is `choose-local`, `choose-incoming`, `context-branch`, or
`explicit-merged`; the last mode requires `--merged-bundle`. `compare` returns
the conflict-set identity/revision, base/local/incoming history bases, affected
record identities, consequences, uncertainty, automatic-resolution eligibility,
and Source availability. Every explicit resolution requires a current-host user
`Source` from the same Project. `merge` is only the no-judgment automatic path;
unresolved semantic conflicts remain unchanged.

Disable repository integrations before uninstalling their binaries. Uninstall
removes only the three executables:

```text
install.sh --runtime-dir /absolute/runtime --uninstall
```

Uninstall deliberately preserves repository config, the runtime, and canonical user data at the
displayed path. Re-running the install command reinstalls the executables and
reuses only that current-product runtime. Delete user data only through an
explicit, separately reviewed action.

On Linux, direct `volicord-mcp` startup publishes minimal local lifecycle registration
under the selected Runtime's `observations/mcp`. EOF records shutdown and restart
creates a new process instance. Registration errors are stderr-only and do not
prevent MCP use or grant trust. This is operational observation outside canonical
memory. The optional foreground candidate-bound resource observer, retention limits
and start/attach/stop procedures are documented in
[resource observation](../validation/dogfood/resource-observation.md).

For measured shell use, take the CLI path from the repository ownership manifest
and use `'/installed/bin/volicord' --runtime '/selected/runtime' --repository
'/selected/repository'` for every operation, including explanation prepare/record.
SessionStart supplies this quoted route; it cannot inspect a later tool shell.
Parent PATH, a successful MCP connection, and `--help` do not prove CLI readiness.
Run `validation/linux-codex-integration/launch_readiness.py` in that actual
tool-shell channel with `--binary`, `--runtime`, `--repository`, `--cli-sha256`
and `--mcp-sha256` from the selected candidate artifacts. It compares installed
integration and executable bytes and performs scoped read-only `status` against
an existing Project. Retain its output privately with the execution result.
Bare-name realpath/hash drift is disclosed; no global PATH or shell file is changed.
A local login/non-login reproduction supplies support only, not another host's proof.

The host tool shell must permit writes to the exact selected Runtime as well as the
repository. SQLite opening and operational coordination need a writable Runtime even
for a scoped read. Before a smoke check, generate integration with the candidate's
`codex enable` (campaigns use `activate-all`) and inspect the actual config/hook with
`launch_readiness.py --inspect` plus the same route/hash arguments. Inspection starts
no Product process and grants no trust. Any host workspace-trust prerequisite remains
user-owned; hook-specific approval follows availability of the actual hook content.

For the VS Code extension, use the trusted repository's `.codex/config.toml` and
merge only the selected absolute Runtime into `[sandbox_workspace_write].writable_roots`
while using workspace-write. Preserve existing entries and settings; inspect the
proposed exact root before applying it. The CLI and IDE share config layers, as
[official config basics](https://learn.chatgpt.com/docs/config-file/config-basic) and
[the writable-roots reference](https://learn.chatgpt.com/docs/config-file/config-reference)
describe. `codex --add-dir /absolute/runtime` applies to that CLI invocation and does
not configure the VS Code extension. A config file is no proof of effective permission
or trust. A read-only or managed-policy restriction remains a precise Runtime-access
blocker; broad roots, disabled sandboxing and elevated-only success cannot resolve a
default-sandbox readiness claim.

For repeatable observations, supply `--context /private/current-context.json` to the
same readiness owner in the actual tool shell. The closed context contains
`candidate_head`, `execution_channel` (`vscode_tool_shell`, `codex_cli_tool_shell`, or
`local_subprocess`), `host_version`, `sandbox_mode` (`workspace-write` or `read-only`),
`sandbox_permissions` (`use_default` or `require_escalated`), absolute `writable_roots`,
`workspace_trust` and `hook_trust` (`user_confirmed` or `unverified`), and
`permission_basis` (the retained actual effective-policy observation's identity).
The steward records these observed conditions, never invents them from successful
installation, and retains their raw host evidence privately. Context is cooperative
operator metadata, not host authentication. No context means local execution only
and no automatic reuse. Do not label a local subprocess as a VS Code tool shell.

Retain readiness stdout and its existing numeric execution result with
`exit_code`, `termination`, and `stdout_sha256`. An unchanged preparation supplies
those files through `--reuse-output` and `--reuse-execution`, with current `--context`.
The owner verifies executable bytes, route, relevant integration/permission config,
Runtime/store access identities and host conditions before reusing the scoped status
and bounded Runtime-write observation. It reports `checked`, `reused`, and `unverified`
separately. Changed relevant scope runs only this local smoke; invalid or incomplete
submitted evidence is rejected. It never executes installation, Final, rehearsal,
provider or V11. Ordinary task bytes, campaign labels, unrelated config and bare PATH
drift do not invalidate a matching observation. Existing observations without the new
context are still inspectable with their raw host evidence; they are not retroactively
assigned a fabricated automatic-reuse scope. A steward can retain an independent
same-context review rather than launch redundant setup chats.

Readiness proves the recorded channel/scope at its observation. Actual SessionStart
and MCP connection still need raw host evidence and each measured session's activation;
current locks, conflicting Runtime use and later Product health remain independently
subject to Product checks. Resource observation is optional: no observer, PID lookup,
EOF confirmation, expectation switching or registry cleanup is required for an
unselected campaign. Previously adopted Purpose retains its actual Context/Source
provenance; setup success establishes no new user authority or measured onboarding.

`project_resolve` and `recall` in activation guidance are MCP tools. Use their host
MCP interface; CLI commands retain their own command groups (such as `status`,
`recall`, and `work explain`). The installed prefix applies to CLI commands only.

For an explicit Work explanation, use MCP `work_explanation` with `generate`,
discover relevant permitted Sources through `work_source`, read them with
`work_explanation` `read_source`, and submit host-authored prose with `record`
and the exact request/evidence bindings. Missing host access or interpretation
authority remains a blocker. Prepare, read and GET do not generate or transmit;
there is no automatic generation or server-side model dispatch. Background
transmission still requires separate exact authorization. SessionStart guidance
must remain strictly below 4,096 UTF-8 bytes after excluding the CLI route line.

For new Repository or Work articles, follow the preparation's reader questions
and investigate permitted originals before drafting. Connect repository purpose
to actual use and resume flows; for Work, explain the actual activity and finding
before supporting mechanisms. An investigation, failed attempt or no-change Work
must not acquire an invented implementation or execution. Organize paragraphs by
reasoning unit, explain terms at first use, and use grounded captions to explain
what a figure helps answer. Keep material conditions near claims and capture
details in supporting provenance. Independently compose names and summaries from
their own Goal/progress plans. A new preparation policy does not refresh an old
publication: current explanation requires explicit investigation and new recording.

Ordinary Work now has an explicit host production handoff: `work_explanation
produce` (requested language/scope and initiation/progress/boundary/refinement),
then Source reads, host-authored compose/record and status. Start with useful names
and summaries, update meaningful progress and assess needed boundary articles.
Unchanged current bases skip without renewal. Status/failure intent survives restart;
retry produce and read Sources in the new request. This reconciles the earlier
“no automatic generation” wording: no hidden server/read/write dispatch is permitted,
but authorized ordinary host authorship is required. It creates no Learning/provider
grant or per-turn/per-Checkpoint quota.
