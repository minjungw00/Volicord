mod exclusion;
mod transaction;

use crate::{cli::usage, Error, RuntimeLayout};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    ffi::OsStr,
    fs,
    io::Read,
    os::unix::{ffi::OsStrExt, fs::PermissionsExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use toml_edit::{value, ArrayOfTables, DocumentMut, InlineTable, Item, Table};
#[cfg(test)]
use transaction::pending_path;
use transaction::{
    inspect_shared_pending_path, integration_pending_path, FileChange, FileState,
    GitRecoveryBinding, IntegrationFiles,
};
use volicord_local_platform::{
    read_regular_file_bounded, GitWorktreeLayout, ProcessCompletion, ProcessRequest,
    ProcessStreamCompleteness, ProcessTermination, ProcessTreeCleanup,
};

const MANIFEST_KIND: &str = "volicord_codex_repository_integration";
const MANIFEST_NAME: &str = "volicord-integration.json";
const CONFIG_NAME: &str = "config.toml";
const SESSION_MATCHER: &str = "^(startup|resume|clear|compact)$";

// Shared with rollout validation. Binding is SHA-256(canonical cwd UTF-8, NUL,
// host session ID UTF-8); it is correlation evidence, not authentication.
const ACTIVATION_IDENTITY: &str = include_str!("session_start_identity.txt");

fn activation_context(
    cwd: &Path,
    session_id: &str,
    runtime: &Path,
    executable: &Path,
    repository: &Path,
) -> String {
    let mut binding = Sha256::new();
    binding.update(cwd.to_string_lossy().as_bytes());
    binding.update([0]);
    binding.update(session_id.as_bytes());
    let identity = ACTIVATION_IDENTITY
        .trim_end()
        .replace("{binding}", &format!("{:x}", binding.finalize()));
    let continuation = crate::operations::WORK_AUTHORITY_CONTINUATION;
    let route = format!(
        "{} --runtime {} --repository {}",
        shell_quote(executable),
        shell_quote(runtime),
        shell_quote(repository)
    );
    let schema_route = shell_quote(&executable.with_file_name("volicord-mcp"));
    format!("{identity}\nCLI route: {route}. Use this prefix for CLI operations; bare-name PATH is not candidate identity. If host tool fields are unknown, read exact tools/list metadata with {schema_route} --tool-schema TOOL; inspect required schema subtrees locally, without invoking tools or opening a Runtime.\nStart project work with project_resolve using the MCP tool; for implementation follow workflow.required_next_action until blocks_ordinary_work is false. Recall is not completion. Authorized explanation-only: no new Goal/Discovery/Decision/Checkpoint; ordinary blockers remain. MCP work_explanation produce. Handoff: editions/status and repository_understanding reading_focus=repository_explanation per language; authorized refresh/readback. Permitted Sources: work_source / work_explanation read_source; author/record exact bindings. CLI work explain prepare/record --work ID; decision explain prepare/record --decision ID. Prepare/read/GET never generate or transmit; no server-side model dispatch or generation quota. Missing host access/authority blocks. Complete requested tests/build/lint/verification to termination before completion; report blockers. Inspect/explain-only needs no execution. {continuation} Learning: assess the full request. Explicit bounded requests to reason together about important trade-offs need no keyword; bind exact Source/statement and matching Learning/Preference Context. Routine dimensions need no Deliberation/Question/Decision. Code/tests/docs or result reports alone stay inactive. Clear answer: call decision_record promptly: existing valid presentation_receipt_id, exact revision, exact current user_turn (caller-supplied current-host response); verbatim user_rationale. No repeat confirmation of unchanged Questions. Explanation is not a Decision; clarify ambiguity. Changed revisions or stale/invalid receipts require current presentation. Never infer a Decision from recommendation or silence; stronger confirmation only for existing high-risk effects. Research/prototype: scratch/read-only; preserve Goal/Discovery/baseline; no repository writes or rebasing blocked work. Never infer user authority from agent recommendation or transmit sources without separate exact provider authorization. Verified completion/pause: rerun relevant bounded verification after the final meaningful mutation. Pre-mutation success, inspection, prior Checkpoint or prose cannot certify later changes. Checks: work source run --check-input (coverage and sandbox permissions), then work check/MCP work_source record_check; link retries to the exact prior Checkpoint/Source across environments. Use standalone bounded verification for terminal evidence; mixed/ambiguous compound diagnostics cannot be sole terminal evidence. Forward the unmodified tool result for each check and poll in separate calls. Keep exact transient invocation and numeric exit/termination observable for the same execution through polling. Record only observed outcomes; retain no raw arguments. Read-only/explanation-only/no-write continuation needs no post-mutation verification. No-write research/prototype: completed bounded scratch experiment with exact invocation/numeric exit/termination. Diagnostics may precede it; then only read-only inspection/reporting until Checkpoint. Later substantive diagnostics need a new bounded completed experiment. Checkpoint: no changed paths and terminal experiment evidence, never a superseded run. Preserve failed/indeterminate experiments; prose/output or arbitrary command success cannot certify repository validation. Refactor: compatibility surfaces linked to focused verification; inspect relevant overrides/default propagation. Off-project: no ceremony.")
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct OwnershipManifest {
    kind: String,
    schema_version: u32,
    repository: PathBuf,
    runtime: PathBuf,
    volicord: PathBuf,
    volicord_mcp: PathBuf,
    config_created: bool,
    excluded_paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    exclusion_edit: Option<ExclusionEdit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    git_owner: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct ExclusionEdit {
    created_file: bool,
    separator_prefix_sha256: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionStartInput {
    hook_event_name: String,
    session_id: String,
    cwd: PathBuf,
    source: String,
    model: String,
    permission_mode: String,
    transcript_path: Option<String>,
}

pub(crate) enum ExclusionAction<'a> {
    Inspect,
    Release(&'a Path),
    RecoverShared(&'a str),
}

pub(crate) fn execute(
    runtime: RuntimeLayout,
    action: &str,
    repository: &Path,
    exclusion_action: ExclusionAction<'_>,
    input: &mut dyn Read,
) -> Result<Option<Value>, Error> {
    match action {
        "enable" => {
            let executable = env::current_exe().map_err(|error| {
                Error::with_source("cannot locate the installed volicord executable", error)
            })?;
            enable(repository, runtime.root(), &executable, &user_state_home()?).map(Some)
        }
        "disable" => disable(repository, &user_state_home()?).map(Some),
        "exclusions" => {
            let state_home = match exclusion_action {
                ExclusionAction::Inspect => user_state_home().ok(),
                _ => Some(user_state_home()?),
            };
            exclusions(repository, state_home.as_deref(), exclusion_action).map(Some)
        }
        "hook" => session_start(repository, runtime.root(), input),
        _ => Err(usage("codex requires enable, disable, or exclusions")),
    }
}

fn user_state_home() -> Result<PathBuf, Error> {
    if let Some(path) = env::var_os("XDG_STATE_HOME").filter(|path| !path.is_empty()) {
        return Ok(path.into());
    }
    env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".local/state"))
        .ok_or_else(|| Error::new("set XDG_STATE_HOME or HOME for Codex recovery"))
}

fn enable(
    repository: &Path,
    runtime: &Path,
    executable: &Path,
    state_home: &Path,
) -> Result<Value, Error> {
    let repository = canonical_repository(repository)?;
    let runtime = absolute_runtime(runtime)?;
    let volicord = canonical_executable(executable, "volicord")?;
    let sibling = volicord
        .parent()
        .ok_or_else(|| Error::new("installed volicord executable has no parent directory"))?
        .join("volicord-mcp");
    let volicord_mcp = canonical_executable(&sibling, "volicord-mcp sibling")?;
    let codex_dir = repository.join(".codex");
    let config_path = codex_dir.join(CONFIG_NAME);
    let hooks_path = codex_dir.join("hooks.json");
    let manifest_path = codex_dir.join(MANIFEST_NAME);
    let lock = lock_repository(&repository)?;
    reject_symlink(&codex_dir, "repository .codex directory")?;
    reject_symlink(&config_path, "repository Codex config")?;
    reject_symlink(&hooks_path, "repository Codex hooks file")?;
    reject_symlink(&manifest_path, "Volicord Codex ownership manifest")?;

    let git = GitRepository::inspect(&repository)?;
    let _git_lock = git.as_ref().map(GitRepository::lock).transpose()?;
    if let Some(git) = &git {
        for path in [
            format!(".codex/{CONFIG_NAME}"),
            ".codex/hooks.json".into(),
            format!(".codex/{MANIFEST_NAME}"),
        ] {
            if git.is_tracked(&path)? {
                return Err(conflict(format!("{path} is tracked by the repository")));
            }
        }
    }

    let git_binding = git.as_ref().map(|git| &git.binding);
    let pending = integration_pending_path(state_home, &repository, git_binding)?;
    let files = IntegrationFiles {
        repository: &repository,
        repository_lock: &lock,
        git: git_binding,
        config: &config_path,
        manifest: &manifest_path,
        pending: &pending,
        exclude: git.as_ref().map(|git| git.exclude.as_path()),
    };
    let recovered = files.recover(|_| Ok(()))?;
    let manifest_before = FileState::read(&manifest_path)?;
    let existing_manifest = read_manifest(manifest_before.as_ref())?;
    let config_before = FileState::read(&config_path)?;
    let config_existed = config_before.is_some();
    let mut document = parse_config(config_before.as_ref().map_or("", |state| &state.text))?;
    if hooks_are_disabled(&document) {
        return Err(conflict(
            "repository Codex config explicitly disables lifecycle hooks",
        ));
    }

    if let Some(previous) = existing_manifest.as_ref() {
        validate_manifest(previous, &repository, git_binding)?;
        if previous.git_owner.is_none() && !previous.excluded_paths.is_empty() {
            return Err(conflict(
                "older Git exclusion ownership is still active; run codex disable in this worktree before enabling integration",
            ));
        }
        ensure_owned_state(&document, previous)?;
        remove_owned_state(&mut document, previous)?;
    } else if has_volicord_state(&document) {
        return Err(conflict(
            "repository Codex config already contains an unowned Volicord MCP entry or SessionStart hook",
        ));
    }

    let config_created = existing_manifest
        .as_ref()
        .map_or(!config_existed, |previous| previous.config_created);
    let hook_command = hook_command(&volicord, &runtime, &repository);
    insert_owned_state(&mut document, &volicord_mcp, &runtime, &hook_command)?;

    let excluded_paths = if git.is_some() {
        let mut paths = vec![format!("/.codex/{MANIFEST_NAME}")];
        if config_created {
            paths.insert(0, format!("/.codex/{CONFIG_NAME}"));
        }
        paths
    } else {
        Vec::new()
    };
    let exclusion_update = git
        .as_ref()
        .map(|git| {
            exclusion::update(
                &git.exclude,
                &git.worktree_claims()?,
                &repository,
                existing_manifest.as_ref(),
                &excluded_paths,
            )
        })
        .transpose()?;
    let manifest = OwnershipManifest {
        kind: MANIFEST_KIND.into(),
        schema_version: 1,
        repository: repository.clone(),
        runtime: runtime.clone(),
        volicord: volicord.clone(),
        volicord_mcp: volicord_mcp.clone(),
        config_created,
        excluded_paths,
        exclusion_edit: None,
        git_owner: git_binding.map(GitRecoveryBinding::exclusion_owner),
    };

    let mut encoded = serde_json::to_string_pretty(&manifest)
        .map_err(|error| Error::with_source("cannot render Codex ownership manifest", error))?;
    encoded.push('\n');
    fs::create_dir_all(&codex_dir)
        .map_err(|error| Error::with_source("cannot create repository .codex directory", error))?;
    files.commit(
        FileChange::new(config_before, Some(document.to_string())),
        FileChange::new(manifest_before, Some(encoded)),
        exclusion_update,
    )?;

    Ok(json!({
        "operation":"codex_enable",
        "repository":repository,
        "config":config_path,
        "mcp_server":"volicord",
        "mcp_executable":volicord_mcp,
        "runtime":runtime,
        "session_start_matcher":SESSION_MATCHER,
        "project_trust":"user_controlled",
        "recovered":recovered,
    }))
}

fn disable(repository: &Path, state_home: &Path) -> Result<Value, Error> {
    let repository = canonical_repository(repository)?;
    let codex_dir = repository.join(".codex");
    let config_path = codex_dir.join(CONFIG_NAME);
    let manifest_path = codex_dir.join(MANIFEST_NAME);
    let lock = lock_repository(&repository)?;
    reject_symlink(&codex_dir, "repository .codex directory")?;
    reject_symlink(&config_path, "repository Codex config")?;
    reject_symlink(&manifest_path, "Volicord Codex ownership manifest")?;
    let git = GitRepository::inspect(&repository)?;
    let _git_lock = git.as_ref().map(GitRepository::lock).transpose()?;
    let git_binding = git.as_ref().map(|git| &git.binding);
    let pending = integration_pending_path(state_home, &repository, git_binding)?;
    let files = IntegrationFiles {
        repository: &repository,
        repository_lock: &lock,
        git: git_binding,
        config: &config_path,
        manifest: &manifest_path,
        pending: &pending,
        exclude: git.as_ref().map(|git| git.exclude.as_path()),
    };
    let recovered = files.recover(|path| {
        if let Some(git) = &git {
            for (candidate, name) in [(&config_path, CONFIG_NAME), (&manifest_path, MANIFEST_NAME)]
            {
                if path == candidate && git.is_tracked(&format!(".codex/{name}"))? {
                    return Err(conflict(format!(
                        "pending Codex file became tracked: {name}"
                    )));
                }
            }
        }
        Ok(())
    })?;
    let manifest_before = FileState::read(&manifest_path)?;
    let config_before = FileState::read(&config_path)?;
    let Some(manifest) = read_manifest(manifest_before.as_ref())? else {
        if let Some(state) = &config_before {
            if has_volicord_state(&parse_config(&state.text)?) {
                return Err(conflict(
                    "repository Codex config contains Volicord state without an ownership manifest",
                ));
            }
        }
        let exclusion = git
            .as_ref()
            .map(|git| {
                exclusion::update(
                    &git.exclude,
                    &git.worktree_claims()?,
                    &repository,
                    None,
                    &[],
                )
            })
            .transpose()?;
        let changed = recovered || exclusion.as_ref().is_some_and(FileChange::has_effect);
        files.commit(
            FileChange::unchanged(config_before),
            FileChange::unchanged(None),
            exclusion,
        )?;
        return Ok(
            json!({"operation":"codex_disable","repository":repository,"changed":changed,"recovered":recovered}),
        );
    };
    validate_manifest(&manifest, &repository, git_binding)?;
    if let Some(git) = &git {
        for path in [
            format!(".codex/{CONFIG_NAME}"),
            format!(".codex/{MANIFEST_NAME}"),
        ] {
            if git.is_tracked(&path)? {
                return Err(conflict(format!(
                    "{path} became tracked after Volicord enabled it"
                )));
            }
        }
    }
    let config = config_before
        .as_ref()
        .ok_or_else(|| Error::new("owned repository Codex config is unavailable"))?;
    let mut document = parse_config(&config.text)?;
    ensure_owned_state(&document, &manifest)?;
    remove_owned_state(&mut document, &manifest)?;
    let exclusion_update = git
        .as_ref()
        .map(|git| {
            exclusion::update(
                &git.exclude,
                &git.worktree_claims()?,
                &repository,
                Some(&manifest),
                &[],
            )
        })
        .transpose()?;

    let config_after = if manifest.config_created && document.iter().next().is_none() {
        None
    } else {
        Some(document.to_string())
    };
    files.commit(
        FileChange::new(config_before, config_after),
        FileChange::new(manifest_before, None),
        exclusion_update,
    )?;
    if manifest.config_created {
        let _ = fs::remove_dir(&codex_dir);
    }
    Ok(
        json!({"operation":"codex_disable","repository":repository,"changed":true,"recovered":recovered}),
    )
}

fn exclusions(
    repository: &Path,
    state_home: Option<&Path>,
    action: ExclusionAction<'_>,
) -> Result<Value, Error> {
    let repository = canonical_repository(repository)?;
    let lock = lock_repository(&repository)?;
    let git = GitRepository::inspect(&repository)?
        .ok_or_else(|| conflict("exclusion inspection requires a Git worktree"))?;
    let _git_lock = git.lock()?;
    let worktrees = git.worktree_claims()?;
    let config_path = repository.join(".codex").join(CONFIG_NAME);
    let manifest_path = repository.join(".codex").join(MANIFEST_NAME);
    let mut changed = false;
    let mut recovered = false;
    let mut outcome = None;
    let read_only = matches!(&action, ExclusionAction::Inspect);
    match action {
        ExclusionAction::Inspect => {}
        ExclusionAction::Release(previous_path) => {
            let owner = exclusion::validate_release_path(&worktrees, previous_path)?;
            let change = exclusion::release_path_claim(&git.exclude, &owner)?;
            if let Some(root) = git.legacy_path_owners(&worktrees)?.get(&owner) {
                return Err(conflict(format!(
                    "exclusion is owned by registered worktree {}. Run codex enable or disable there",
                    root.display(),
                )));
            }
            let state_home =
                state_home.ok_or_else(|| conflict("Codex recovery state is unavailable"))?;
            let pending = inspect_shared_pending_path(state_home, &repository, &git.binding)?;
            if git
                .integration_files(&lock, &config_path, &manifest_path, &pending)
                .inspect_shared(&worktrees)?
                .is_some()
            {
                return Err(conflict(
                    "a shared change is pending. Inspect codex exclusions before releasing a claim",
                ));
            }
            let pending = integration_pending_path(state_home, &repository, Some(&git.binding))?;
            changed = change.has_effect();
            git.integration_files(&lock, &config_path, &manifest_path, &pending)
                .commit_exclusions(change)?;
        }
        ExclusionAction::RecoverShared(digest) => {
            let state_home =
                state_home.ok_or_else(|| conflict("Codex recovery state is unavailable"))?;
            let pending = inspect_shared_pending_path(state_home, &repository, &git.binding)?;
            let result = git
                .integration_files(&lock, &config_path, &manifest_path, &pending)
                .recover_shared(digest, &worktrees)?;
            changed = result.changed;
            recovered = result.recovered;
            outcome = Some(result);
        }
    }
    let shared_recovery = state_home.map_or_else(
        || json!({"state": "unavailable"}),
        |state_home| match inspect_shared_pending_path(state_home, &repository, &git.binding)
            .and_then(|pending| {
                git.integration_files(&lock, &config_path, &manifest_path, &pending)
                    .inspect_shared(&worktrees)
            }) {
            Ok(inspection) => json!(inspection),
            Err(error) => json!({"state": "unavailable", "diagnostic": error.to_string()}),
        },
    );
    let inspection = exclusion::inspect(&git.exclude, &worktrees);
    let (unresolved, unattributed, inspection_diagnostic) = match inspection {
        Ok(inspection) => (
            inspection.unresolved_path_claims,
            inspection.unattributed_patterns,
            None,
        ),
        Err(error) if read_only || changed || outcome.is_some() => {
            (Vec::new(), Vec::new(), Some(error.to_string()))
        }
        Err(error) => return Err(error),
    };
    let unattributed_next_step = (!unattributed.is_empty()).then_some(
        "Use the original ownership manifest with codex disable in its worktree to verify the owner and original exclusion edit",
    );
    let mut unresolved_path_claims = Vec::new();
    let mut moved_path_claims = Vec::new();
    let mut unverified_path_claims = Vec::new();
    let mut ownership_diagnostic = None;
    if !unresolved.is_empty() {
        match git.legacy_path_owners(&worktrees) {
            Ok(owners) => {
                for claim in unresolved {
                    if let Some(root) = owners.get(&claim.path_sha256) {
                        moved_path_claims.push(json!({
                            "claim": claim,
                            "registered_worktree": root,
                            "next_step": "Run codex enable or disable in the registered worktree",
                        }));
                    } else {
                        unresolved_path_claims.push(claim);
                    }
                }
            }
            Err(error) => {
                unverified_path_claims = unresolved;
                ownership_diagnostic = Some(error.to_string());
            }
        }
    }
    Ok(json!({
        "operation": "codex_exclusions",
        "repository": repository,
        "unresolved_path_claims": unresolved_path_claims,
        "moved_path_claims": moved_path_claims,
        "unverified_path_claims": unverified_path_claims,
        "ownership_diagnostic": ownership_diagnostic,
        "unattributed_patterns": unattributed,
        "unattributed_next_step": unattributed_next_step,
        "shared_recovery": shared_recovery,
        "recovery_outcome": outcome,
        "inspection_diagnostic": inspection_diagnostic,
        "changed": changed,
        "recovered": recovered,
    }))
}

fn session_start(
    repository: &Path,
    runtime: &Path,
    input: &mut dyn Read,
) -> Result<Option<Value>, Error> {
    if !repository.is_absolute() {
        return Err(Error::new("authorized repository path must be absolute"));
    }
    let event: SessionStartInput = serde_json::from_reader(input)
        .map_err(|error| Error::with_source("cannot parse Codex SessionStart input", error))?;
    if event.hook_event_name != "SessionStart"
        || event.session_id.trim().is_empty()
        || event.session_id.contains('\0')
        || !matches!(
            event.source.as_str(),
            "startup" | "resume" | "clear" | "compact"
        )
    {
        return Err(Error::new("unexpected Codex SessionStart event"));
    }
    let _official_fields = (
        &event.session_id,
        &event.model,
        &event.permission_mode,
        &event.transcript_path,
    );
    let Ok(cwd) = fs::canonicalize(&event.cwd) else {
        return Ok(None);
    };
    if cwd != repository && !cwd.starts_with(repository) {
        return Ok(None);
    }
    Ok(Some(json!({
        "hookSpecificOutput": {
            "hookEventName": "SessionStart",
            "additionalContext": activation_context(&cwd, &event.session_id, runtime, &env::current_exe().map_err(|e| Error::with_source("cannot locate installed CLI", e))?, repository),
        }
    })))
}

fn canonical_repository(repository: &Path) -> Result<PathBuf, Error> {
    if !repository.is_absolute() {
        return Err(Error::new("repository path must be absolute"));
    }
    let canonical = fs::canonicalize(repository)
        .map_err(|error| Error::with_source("cannot canonicalize repository path", error))?;
    if !canonical.is_dir() {
        return Err(Error::new("repository path must identify a directory"));
    }
    Ok(canonical)
}

fn absolute_runtime(runtime: &Path) -> Result<PathBuf, Error> {
    if !runtime.is_absolute() {
        return Err(Error::new("runtime root must be absolute"));
    }
    Ok(runtime.to_path_buf())
}

fn canonical_executable(path: &Path, label: &str) -> Result<PathBuf, Error> {
    let canonical = fs::canonicalize(path)
        .map_err(|error| Error::with_source(format!("cannot locate installed {label}"), error))?;
    let metadata = fs::metadata(&canonical)
        .map_err(|error| Error::with_source(format!("cannot inspect installed {label}"), error))?;
    if !metadata.is_file() {
        return Err(Error::new(format!("installed {label} is not a file")));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o111 == 0 {
            return Err(Error::new(format!("installed {label} is not executable")));
        }
    }
    Ok(canonical)
}

fn hook_command(volicord: &Path, runtime: &Path, repository: &Path) -> String {
    format!(
        "{} --runtime {} --repository {} codex hook",
        shell_quote(volicord),
        shell_quote(runtime),
        shell_quote(repository)
    )
}

pub(crate) fn shell_quote(path: &Path) -> String {
    let value = path.to_string_lossy();
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn parse_config(source: &str) -> Result<DocumentMut, Error> {
    source
        .parse::<DocumentMut>()
        .map_err(|error| Error::with_source("repository Codex config is not valid TOML", error))
}

fn insert_owned_state(
    document: &mut DocumentMut,
    mcp: &Path,
    runtime: &Path,
    command: &str,
) -> Result<(), Error> {
    let servers = table_mut(document, "mcp_servers")?;
    if servers.contains_key("volicord") {
        return Err(conflict("Volicord MCP table already exists"));
    }
    let mut server = Table::new();
    server["command"] = value(mcp.to_string_lossy().to_string());
    server["enabled"] = value(true);
    server["required"] = value(true);
    let mut environment = InlineTable::new();
    environment.insert(
        "VOLICORD_RUNTIME_DIR",
        toml_edit::Value::from(runtime.to_string_lossy().to_string()),
    );
    server["env"] = Item::Value(toml_edit::Value::InlineTable(environment));
    servers["volicord"] = Item::Table(server);

    let hooks = table_mut(document, "hooks")?;
    let groups = hooks
        .entry("SessionStart")
        .or_insert(Item::ArrayOfTables(ArrayOfTables::new()))
        .as_array_of_tables_mut()
        .ok_or_else(|| conflict("hooks.SessionStart is not an array of matcher tables"))?;
    let mut group = Table::new();
    group["matcher"] = value(SESSION_MATCHER);
    let mut handlers = ArrayOfTables::new();
    let mut handler = Table::new();
    handler["type"] = value("command");
    handler["command"] = value(command);
    handler["timeout"] = value(5);
    handler["statusMessage"] = value("Activating Volicord repository context");
    handler["additionalContextLimit"] = value(2000);
    handlers.push(handler);
    group["hooks"] = Item::ArrayOfTables(handlers);
    groups.push(group);
    Ok(())
}

fn ensure_owned_state(document: &DocumentMut, manifest: &OwnershipManifest) -> Result<(), Error> {
    let command = hook_command(&manifest.volicord, &manifest.runtime, &manifest.repository);
    if !mcp_matches(document, &manifest.volicord_mcp, &manifest.runtime) {
        return Err(conflict(
            "owned Volicord MCP configuration was changed or removed",
        ));
    }
    if find_hook(document, &command)?.is_none() {
        return Err(conflict(
            "owned Volicord SessionStart hook was changed or removed",
        ));
    }
    Ok(())
}

fn remove_owned_state(
    document: &mut DocumentMut,
    manifest: &OwnershipManifest,
) -> Result<(), Error> {
    let command = hook_command(&manifest.volicord, &manifest.runtime, &manifest.repository);
    let index = find_hook(document, &command)?
        .ok_or_else(|| conflict("owned Volicord SessionStart hook is unavailable"))?;
    let servers = document
        .get_mut("mcp_servers")
        .and_then(Item::as_table_mut)
        .ok_or_else(|| conflict("owned mcp_servers table is unavailable"))?;
    servers.remove("volicord");
    if servers.is_empty() {
        document.remove("mcp_servers");
    }
    let hooks = document["hooks"]
        .as_table_mut()
        .ok_or_else(|| conflict("owned hooks table is unavailable"))?;
    let groups = hooks["SessionStart"]
        .as_array_of_tables_mut()
        .ok_or_else(|| conflict("owned SessionStart matcher list is unavailable"))?;
    groups.remove(index);
    if groups.is_empty() {
        hooks.remove("SessionStart");
    }
    if hooks.is_empty() {
        document.remove("hooks");
    }
    Ok(())
}

fn has_volicord_state(document: &DocumentMut) -> bool {
    document
        .get("mcp_servers")
        .and_then(Item::as_table)
        .is_some_and(|table| table.contains_key("volicord"))
        || document
            .get("hooks")
            .and_then(Item::as_table)
            .and_then(|hooks| hooks.get("SessionStart"))
            .and_then(Item::as_array_of_tables)
            .is_some_and(|groups| {
                groups.iter().any(|group| {
                    group
                        .get("hooks")
                        .and_then(Item::as_array_of_tables)
                        .is_some_and(|handlers| {
                            handlers.iter().any(|handler| {
                                handler
                                    .get("command")
                                    .and_then(Item::as_str)
                                    .is_some_and(|command| command.contains(" codex hook "))
                            })
                        })
                })
            })
}

fn hooks_are_disabled(document: &DocumentMut) -> bool {
    document
        .get("features")
        .and_then(Item::as_table)
        .is_some_and(|features| {
            features.get("hooks").and_then(Item::as_bool) == Some(false)
                || features.get("codex_hooks").and_then(Item::as_bool) == Some(false)
        })
}

fn mcp_matches(document: &DocumentMut, mcp: &Path, runtime: &Path) -> bool {
    let Some(server) = document
        .get("mcp_servers")
        .and_then(Item::as_table)
        .and_then(|servers| servers.get("volicord"))
        .and_then(Item::as_table)
    else {
        return false;
    };
    if server.len() != 4
        || server.get("command").and_then(Item::as_str) != Some(&*mcp.to_string_lossy())
        || server.get("enabled").and_then(Item::as_bool) != Some(true)
        || server.get("required").and_then(Item::as_bool) != Some(true)
    {
        return false;
    }
    let Some(environment) = server.get("env").and_then(Item::as_inline_table) else {
        return false;
    };
    environment.len() == 1
        && environment
            .get("VOLICORD_RUNTIME_DIR")
            .and_then(toml_edit::Value::as_str)
            == Some(&*runtime.to_string_lossy())
}

fn find_hook(document: &DocumentMut, command: &str) -> Result<Option<usize>, Error> {
    let Some(groups) = document
        .get("hooks")
        .and_then(Item::as_table)
        .and_then(|hooks| hooks.get("SessionStart"))
        .map(|item| {
            item.as_array_of_tables()
                .ok_or_else(|| conflict("hooks.SessionStart is not an array of matcher tables"))
        })
        .transpose()?
    else {
        return Ok(None);
    };
    let matches = groups
        .iter()
        .enumerate()
        .filter_map(|(index, group)| hook_group_matches(group, command).then_some(index))
        .collect::<Vec<_>>();
    if matches.len() > 1 {
        return Err(conflict(
            "duplicate owned Volicord SessionStart hooks are present",
        ));
    }
    Ok(matches.first().copied())
}

fn hook_group_matches(group: &Table, command: &str) -> bool {
    if group.len() != 2 || group.get("matcher").and_then(Item::as_str) != Some(SESSION_MATCHER) {
        return false;
    }
    let Some(handlers) = group.get("hooks").and_then(Item::as_array_of_tables) else {
        return false;
    };
    let Some(handler) = handlers.get(0) else {
        return false;
    };
    handlers.len() == 1
        && handler.len() == 5
        && handler.get("type").and_then(Item::as_str) == Some("command")
        && handler.get("command").and_then(Item::as_str) == Some(command)
        && handler.get("timeout").and_then(Item::as_integer) == Some(5)
        && handler.get("statusMessage").and_then(Item::as_str)
            == Some("Activating Volicord repository context")
        && handler
            .get("additionalContextLimit")
            .and_then(Item::as_integer)
            == Some(2000)
}

fn table_mut<'a>(document: &'a mut DocumentMut, name: &str) -> Result<&'a mut Table, Error> {
    if !document.contains_key(name) {
        document[name] = Item::Table(Table::new());
    }
    document[name]
        .as_table_mut()
        .ok_or_else(|| conflict(format!("{name} is not a TOML table")))
}

fn read_manifest(state: Option<&FileState>) -> Result<Option<OwnershipManifest>, Error> {
    state
        .map(|state| {
            serde_json::from_str(&state.text)
                .map_err(|error| Error::with_source("Codex ownership manifest is invalid", error))
        })
        .transpose()
}

fn validate_manifest(
    manifest: &OwnershipManifest,
    repository: &Path,
    git: Option<&GitRecoveryBinding>,
) -> Result<(), Error> {
    let scope_matches = match manifest.git_owner.as_deref() {
        Some(owner) => git.is_some_and(|binding| binding.exclusion_owner() == owner),
        None => {
            manifest.repository == repository
                || (git.is_some() && !manifest.excluded_paths.is_empty())
        }
    };
    if manifest.kind != MANIFEST_KIND
        || manifest.schema_version != 1
        || !manifest.repository.is_absolute()
        || !scope_matches
        || !manifest.runtime.is_absolute()
        || !manifest.volicord.is_absolute()
        || !manifest.volicord_mcp.is_absolute()
    {
        return Err(conflict(
            "Codex ownership manifest does not match this repository",
        ));
    }
    Ok(())
}

fn reject_symlink(path: &Path, label: &str) -> Result<(), Error> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            Err(conflict(format!("{label} is a symbolic link")))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(Error::with_source(format!("cannot inspect {label}"), error)),
    }
}

fn lock_repository(repository: &Path) -> Result<fs::File, Error> {
    let deadline = Instant::now() + Duration::from_millis(500);
    loop {
        match volicord_local_platform::try_lock_directory(repository) {
            Ok(lock) => return Ok(lock),
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => {
                return Err(Error::with_source(
                    "cannot acquire repository Codex integration lock",
                    error,
                ))
            }
        }
    }
}

fn conflict(detail: impl Into<String>) -> Error {
    Error::new(format!("Codex integration conflict: {}", detail.into()))
}

struct GitRepository {
    root: PathBuf,
    exclude: PathBuf,
    binding: GitRecoveryBinding,
}

impl GitRepository {
    fn integration_files<'a>(
        &'a self,
        repository_lock: &'a fs::File,
        config: &'a Path,
        manifest: &'a Path,
        pending: &'a Path,
    ) -> IntegrationFiles<'a> {
        IntegrationFiles {
            repository: &self.root,
            repository_lock,
            git: Some(&self.binding),
            config,
            manifest,
            pending,
            exclude: Some(&self.exclude),
        }
    }

    fn lock(&self) -> Result<Option<fs::File>, Error> {
        let common = self.binding.common_path();
        if common == self.root {
            return Ok(None);
        }
        lock_repository(common).map(Some)
    }

    fn inspect(repository: &Path) -> Result<Option<Self>, Error> {
        let resolve = |path: &Path| {
            GitWorktreeLayout::resolve(path).map_err(|error| {
                Error::with_source("cannot resolve Git worktree for Codex integration", error)
            })
        };
        let Some(layout) = resolve(repository)? else {
            for ancestor in repository.ancestors().skip(1) {
                let Some(layout) = resolve(ancestor)? else {
                    continue;
                };
                if has_git_controls(&layout)? {
                    return Err(conflict(
                        "repository path must be the canonical Git worktree root",
                    ));
                }
            }
            return Ok(None);
        };
        layout.check_status_controls().map_err(|error| {
            Error::with_source(
                "Git worktree controls are unavailable for Codex integration",
                error,
            )
        })?;
        let (exit_code, top) = git(repository, &["rev-parse", "--show-toplevel"])?;
        if exit_code != 0 {
            return Err(conflict("Git could not identify the worktree root"));
        }
        let root_text = std::str::from_utf8(&top)
            .map_err(|error| Error::with_source("Git repository root is not UTF-8", error))?;
        let root = fs::canonicalize(root_text.strip_suffix('\n').unwrap_or(root_text)).map_err(
            |error| Error::with_source("cannot canonicalize Git repository root", error),
        )?;
        if root != repository {
            return Err(Error::new(
                "repository path must be the canonical Git worktree root",
            ));
        }
        let exclude = layout.common_dir().join("info/exclude");
        Ok(Some(Self {
            root,
            exclude,
            binding: GitRecoveryBinding::read(&layout)?,
        }))
    }

    fn is_tracked(&self, relative: &str) -> Result<bool, Error> {
        match git(&self.root, &["ls-files", "--error-unmatch", "--", relative])?.0 {
            0 => Ok(true),
            1 => Ok(false),
            _ => Err(Error::new(
                "Git could not verify whether a Codex integration file is tracked",
            )),
        }
    }

    fn worktree_claims(&self) -> Result<exclusion::WorktreeClaims, Error> {
        let (exit, output) = git(&self.root, &["worktree", "list", "--porcelain", "-z"])?;
        if exit != 0 || !output.ends_with(&[0, 0]) {
            return Err(conflict(
                "cannot establish Git worktree registrations for exclusions",
            ));
        }
        // rev-parse already verified the active root. Git can list its
        // metadata directory instead when the main worktree uses a gitfile.
        let mut registered_paths = BTreeSet::from([exclusion::path_owner(&self.root)]);
        let mut registered_roots = BTreeSet::from([self.root.clone()]);
        let mut unidentified_primary = false;
        let fields = output.split(|byte| *byte == 0).collect::<Vec<_>>();
        for record in fields
            .split(|field| field.is_empty())
            .filter(|record| !record.is_empty())
        {
            let raw = record[0]
                .strip_prefix(b"worktree ")
                .ok_or_else(|| conflict("cannot read Git worktree registration"))?;
            let path = Path::new(OsStr::from_bytes(raw));
            if !path.is_absolute() {
                return Err(conflict("registered Git worktree path is not absolute"));
            }
            registered_paths.insert(exclusion::path_owner(path));
            if let Ok(canonical) = fs::canonicalize(path) {
                registered_paths.insert(exclusion::path_owner(&canonical));
            }
            if path == self.binding.common_path() {
                unidentified_primary = !self.binding.is_primary();
            } else if !record.contains(&b"bare".as_slice()) {
                registered_roots.insert(path.to_owned());
            }
        }
        let registered_owners = self
            .binding
            .registered_exclusion_owners()?
            .into_iter()
            .collect::<BTreeSet<_>>();
        let current = self.binding.exclusion_owner();
        if !registered_owners.contains(&current) {
            return Err(conflict(
                "requested Git worktree control directory is missing from the exclusion inventory",
            ));
        }
        Ok(exclusion::WorktreeClaims {
            current,
            registered_paths,
            registered_owners,
            registered_roots,
            unidentified_primary,
        })
    }

    fn legacy_path_owners(
        &self,
        worktrees: &exclusion::WorktreeClaims,
    ) -> Result<BTreeMap<String, PathBuf>, Error> {
        if worktrees.unidentified_primary {
            let (exit, output) = git(
                &self.root,
                &["config", "--local", "--bool", "--get", "core.bare"],
            )?;
            if exit != 0 || output != b"true\n" {
                return Err(conflict(
                    "inspect and release this exclusion from the primary worktree",
                ));
            }
        }
        let mut owners = BTreeMap::new();
        for registered in &worktrees.registered_roots {
            let root = fs::canonicalize(registered).map_err(|error| {
                Error::with_source(
                    format!(
                        "cannot verify registered Git worktree {}",
                        registered.display()
                    ),
                    error,
                )
            })?;
            let layout = GitWorktreeLayout::resolve(&root)
                .map_err(|error| {
                    Error::with_source("cannot verify a registered worktree's Git layout", error)
                })?
                .ok_or_else(|| conflict("cannot verify a registered worktree's Git layout"))?;
            let binding = GitRecoveryBinding::read(&layout)?;
            if !self.binding.shares_common_with(&binding)
                || !worktrees
                    .registered_owners
                    .contains(&binding.exclusion_owner())
            {
                return Err(conflict(
                    "a worktree registration changed while inspecting exclusions",
                ));
            }
            let codex = root.join(".codex");
            let path = codex.join(MANIFEST_NAME);
            reject_symlink(&codex, "registered worktree Codex directory")?;
            reject_symlink(&path, "registered worktree Codex ownership manifest")?;
            if let Some(manifest) = read_manifest(FileState::read(&path)?.as_ref())? {
                validate_manifest(&manifest, &root, Some(&binding))?;
                if manifest.git_owner.is_none() && !manifest.excluded_paths.is_empty() {
                    owners
                        .entry(exclusion::path_owner(&manifest.repository))
                        .or_insert(root);
                }
            }
        }
        Ok(owners)
    }
}

fn has_git_controls(layout: &GitWorktreeLayout) -> Result<bool, Error> {
    for path in [
        layout.git_dir().join("HEAD"),
        layout.common_dir().join("objects"),
    ] {
        match fs::symlink_metadata(path) {
            Ok(_) => return Ok(true),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(Error::with_source(
                    "cannot inspect ancestor Git controls",
                    error,
                ))
            }
        }
    }
    Ok(false)
}

fn git(repository: &Path, args: &[&str]) -> Result<(i32, Vec<u8>), Error> {
    let capture = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .map_err(|error| Error::with_source("cannot create private Codex Git capture", error))?;
    let output = ProcessRequest::new(
        "git",
        capture.path().join("stdout"),
        capture.path().join("stderr"),
        Duration::from_secs(2),
        Duration::from_secs(1),
    )
    .env_remove("GIT_DIR")
    .env_remove("GIT_WORK_TREE")
    .env_remove("GIT_COMMON_DIR")
    .env_remove("GIT_INDEX_FILE")
    .env_remove("GIT_CONFIG")
    .env_remove("GIT_CONFIG_PARAMETERS")
    .env_remove("GIT_CEILING_DIRECTORIES")
    .env("GIT_CONFIG_COUNT", "0")
    .env("GIT_OPTIONAL_LOCKS", "0")
    .env("GIT_TERMINAL_PROMPT", "0")
    .args(["--no-pager", "--literal-pathspecs"])
    .args(args)
    .current_dir(repository)
    .run()
    .map_err(|error| {
        let message = match error.spawn_error_kind() {
            Some(std::io::ErrorKind::NotFound) => "git was not found on PATH for Codex integration",
            Some(std::io::ErrorKind::PermissionDenied) => {
                "permission denied while starting git for Codex integration"
            }
            _ => "cannot execute Git for Codex integration",
        };
        Error::with_source(message, error)
    })?;
    if let Some(trigger) = output.stop_trigger() {
        return Err(conflict(format!("Git inspection stopped: {trigger:?}")));
    }
    if output.stdout().completeness() != ProcessStreamCompleteness::Complete
        || output.stderr().completeness() != ProcessStreamCompleteness::Complete
        || matches!(output.cleanup(), ProcessTreeCleanup::Incomplete { .. })
    {
        return Err(conflict("Git inspection did not complete cleanly"));
    }
    let ProcessCompletion::Exited(ProcessTermination::ExitCode(code)) = output.completion() else {
        return Err(conflict("Git inspection did not report a normal exit"));
    };
    let stdout = read_regular_file_bounded(output.stdout().path(), 1 << 20)
        .map_err(|error| Error::with_source("cannot read Codex Git inspection output", error))?;
    Ok((*code, stdout))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use tempfile::TempDir;

    fn executable_pair(root: &Path) -> (PathBuf, PathBuf) {
        let bin = root.join("bin");
        fs::create_dir(&bin).expect("bin");
        let cli = bin.join("volicord");
        let mcp = bin.join("volicord-mcp");
        for path in [&cli, &mcp] {
            fs::write(path, b"#!/bin/sh\nexit 0\n").expect("binary fixture");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("mode");
            }
        }
        (cli, mcp)
    }

    fn git_repository(root: &Path, name: &str) -> PathBuf {
        let repository = root.join(name);
        fs::create_dir(&repository).expect("repository");
        let status = Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(&repository)
            .status()
            .expect("git init");
        assert!(status.success());
        repository
    }

    #[test]
    fn empty_ancestor_git_directory_does_not_shadow_plain_codex_setup(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let temporary = TempDir::new()?;
        fs::create_dir(temporary.path().join(".git"))?;
        let plain = temporary.path().join("plain");
        fs::create_dir(&plain)?;
        let (cli, _) = executable_pair(temporary.path());
        let runtime = temporary.path().join("runtime");
        let state = temporary.path().join("state");
        enable(&plain, &runtime, &cli, &state)?;
        assert!(plain.join(".codex/config.toml").is_file());
        disable(&plain, &state)?;
        let worktree = git_repository(temporary.path(), "worktree");
        let nested = worktree.join("nested");
        fs::create_dir(&nested)?;
        assert!(enable(&nested, &runtime, &cli, &state)
            .unwrap_err()
            .to_string()
            .contains("canonical Git worktree root"));
        assert!(!nested.join(".codex").exists());
        Ok(())
    }

    #[test]
    fn linked_worktrees_keep_each_exclusion_claim_until_its_owner_is_disabled(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let temporary = TempDir::new()?;
        let repository = git_repository(temporary.path(), "repository");
        let (cli, _) = executable_pair(temporary.path());
        let runtime = temporary.path().join("runtime");
        let state = temporary.path().join("state");
        assert!(Command::new("git")
            .current_dir(&repository)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "--allow-empty",
                "-qm",
                "fixture",
            ])
            .status()?
            .success());
        let linked = temporary.path().join("linked");
        assert!(Command::new("git")
            .current_dir(&repository)
            .args(["worktree", "add", "-q", "-b", "linked"])
            .arg(&linked)
            .status()?
            .success());
        let exclusion = repository.join(".git/info/exclude");
        let original = b"# existing exclusion without a newline";
        let primary_git = GitRepository::inspect(&repository)?.ok_or("primary Git worktree")?;
        let linked_git = GitRepository::inspect(&linked)?.ok_or("linked Git worktree")?;
        let shared_pending =
            integration_pending_path(&state, &repository, Some(&primary_git.binding))?;
        assert_eq!(
            shared_pending,
            integration_pending_path(&state, &linked, Some(&linked_git.binding))?
        );
        fs::write(&shared_pending, b"interrupted repository fixture")?;
        fs::set_permissions(&shared_pending, fs::Permissions::from_mode(0o600))?;
        assert!(enable(&linked, &runtime, &cli, &state).is_err());
        assert!(!linked.join(".codex").exists());
        assert_eq!(
            fs::read(&shared_pending)?,
            b"interrupted repository fixture"
        );
        fs::remove_file(shared_pending)?;
        for first_to_disable in [&repository, &linked] {
            fs::write(&exclusion, original)?;
            enable(&repository, &runtime, &cli, &state)?;
            enable(&linked, &runtime, &cli, &state)?;
            disable(first_to_disable, &state)?;
            let remaining = if first_to_disable == &repository {
                &linked
            } else {
                &repository
            };
            assert!(remaining.join(".codex/config.toml").is_file());
            assert!(Command::new("git")
                .current_dir(remaining)
                .args(["check-ignore", "-q", "--", ".codex/config.toml"])
                .status()?
                .success());
            disable(remaining, &state)?;
            assert_eq!(fs::read(&exclusion)?, original);
        }

        enable(&repository, &runtime, &cli, &state)?;
        let owner_manifest = repository.join(".codex").join(MANIFEST_NAME);
        let mut prior: OwnershipManifest = serde_json::from_slice(&fs::read(&owner_manifest)?)?;
        prior.git_owner = None;
        prior.exclusion_edit = Some(ExclusionEdit {
            created_file: false,
            separator_prefix_sha256: Some(format!("{:x}", Sha256::digest(original))),
        });
        fs::write(&owner_manifest, serde_json::to_vec(&prior)?)?;
        fs::write(
            &exclusion,
            format!(
                "{}\n# BEGIN Volicord Codex integration\n{}\n# END Volicord Codex integration\n",
                std::str::from_utf8(original)?,
                prior.excluded_paths.join("\n")
            ),
        )?;
        let prior_exclusion = fs::read(&exclusion)?;
        assert!(enable(&repository, &runtime, &cli, &state)
            .unwrap_err()
            .to_string()
            .contains("run codex disable in this worktree before enabling integration"));
        assert_eq!(fs::read(&exclusion)?, prior_exclusion);
        enable(&linked, &runtime, &cli, &state)?;
        disable(&linked, &state)?;
        assert_eq!(fs::read(&exclusion)?, prior_exclusion);
        enable(&linked, &runtime, &cli, &state)?;
        disable(&repository, &state)?;
        assert!(linked.join(".codex/config.toml").is_file());
        disable(&linked, &state)?;
        assert_eq!(fs::read(&exclusion)?, original);
        Ok(())
    }

    #[test]
    fn separate_git_directory_uses_the_verified_worktree_root(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let fixture = TempDir::new()?;
        let root = fixture.path().join("worktree");
        let metadata = fixture.path().join("git-metadata");
        fs::create_dir(&root)?;
        assert!(Command::new("git")
            .current_dir(&root)
            .args(["init", "-q", "--separate-git-dir"])
            .arg(&metadata)
            .status()?
            .success());
        let (cli, _) = executable_pair(fixture.path());
        let runtime = fixture.path().join("runtime");
        let state = fixture.path().join("state");
        let exclude = metadata.join("info/exclude");
        let original = fs::read(&exclude)?;
        enable(&root, &runtime, &cli, &state)?;
        assert!(root.join(".codex/config.toml").is_file());
        assert!(Command::new("git")
            .current_dir(&root)
            .args(["check-ignore", "-q", "--", ".codex/config.toml"])
            .status()?
            .success());
        assert_eq!(disable(&root, &state)?["changed"], true);
        assert!(!root.join(".codex/config.toml").exists());
        assert_eq!(fs::read(&exclude)?, original);
        Ok(())
    }

    #[test]
    fn shared_exclusions_follow_moved_worktrees_and_release_removed_ones(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let fixture = TempDir::new()?;
        let primary = git_repository(fixture.path(), "primary");
        let (cli, _) = executable_pair(fixture.path());
        let runtime = fixture.path().join("runtime");
        let state = fixture.path().join("state");
        let git = || {
            let mut command = Command::new("git");
            command.current_dir(&primary);
            command
        };
        assert!(git()
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "--allow-empty",
                "-qm",
                "fixture"
            ])
            .status()?
            .success());
        let linked = fixture.path().join("linked");
        let moved = fixture.path().join("moved");
        assert!(git()
            .args(["worktree", "add", "-q", "-b", "linked"])
            .arg(&linked)
            .status()?
            .success());
        let exclude = primary.join(".git/info/exclude");
        let original = b"# preserve this exclusion exactly";
        fs::write(&exclude, original)?;
        enable(&primary, &runtime, &cli, &state)?;
        enable(&linked, &runtime, &cli, &state)?;
        let old_manifest: OwnershipManifest =
            serde_json::from_slice(&fs::read(linked.join(".codex").join(MANIFEST_NAME))?)?;
        assert!(git()
            .args(["worktree", "move"])
            .arg(&linked)
            .arg(&moved)
            .status()?
            .success());
        disable(&primary, &state)?;
        assert!(git()
            .args(["check-ignore", "-q", "--", ".codex/config.toml"])
            .status()?
            .success());
        enable(&moved, &runtime, &cli, &state)?;
        let rebound: OwnershipManifest =
            serde_json::from_slice(&fs::read(moved.join(".codex").join(MANIFEST_NAME))?)?;
        assert_eq!(old_manifest.git_owner, rebound.git_owner);
        assert_eq!(rebound.repository, moved);
        disable(&moved, &state)?;
        assert_eq!(fs::read(&exclude)?, original);
        enable(&moved, &runtime, &cli, &state)?;
        assert!(git()
            .args(["worktree", "remove"])
            .arg(&moved)
            .status()?
            .success());
        assert_eq!(disable(&primary, &state)?["changed"], true);
        assert_eq!(fs::read(&exclude)?, original);
        assert_eq!(disable(&primary, &state)?["changed"], false);

        // Earlier installations used only a path hash in the shared file.
        assert!(git()
            .args(["worktree", "add", "-q"])
            .arg(&linked)
            .arg("linked")
            .status()?
            .success());
        enable(&linked, &runtime, &cli, &state)?;
        let manifest_path = linked.join(".codex").join(MANIFEST_NAME);
        let mut manifest: OwnershipManifest = serde_json::from_slice(&fs::read(&manifest_path)?)?;
        let stable = manifest.git_owner.take().ok_or("linked worktree owner")?;
        fs::write(&manifest_path, serde_json::to_vec(&manifest)?)?;
        let shared = fs::read_to_string(&exclude)?;
        assert!(shared.contains(&stable));
        let claim = exclusion::path_owner(&linked);
        let legacy = shared.replace(&stable, &claim);
        fs::write(&exclude, &legacy)?;
        assert_eq!(
            exclusions(&primary, Some(&state), ExclusionAction::Inspect)?["unresolved_path_claims"],
            json!([])
        );
        assert!(
            exclusions(&primary, Some(&state), ExclusionAction::Release(&linked))
                .unwrap_err()
                .to_string()
                .contains("still registered")
        );
        assert_eq!(fs::read_to_string(&exclude)?, legacy);
        assert!(git()
            .args(["worktree", "move"])
            .arg(&linked)
            .arg(&moved)
            .status()?
            .success());
        disable(&primary, &state)?;
        assert!(fs::read_to_string(&exclude)?.contains(&exclusion::path_owner(&linked)));
        let report = exclusions(&primary, Some(&state), ExclusionAction::Inspect)?;
        assert_eq!(report["unresolved_path_claims"], json!([]));
        assert_eq!(report["unverified_path_claims"], json!([]));
        assert_eq!(
            report["moved_path_claims"][0]["claim"]["path_sha256"],
            claim
        );
        assert_eq!(
            report["moved_path_claims"][0]["registered_worktree"],
            json!(moved)
        );
        let moved_manifest = moved.join(".codex").join(MANIFEST_NAME);
        let ownership = fs::read(&moved_manifest)?;
        fs::write(&moved_manifest, b"invalid manifest")?;
        let report = exclusions(&primary, Some(&state), ExclusionAction::Inspect)?;
        assert_eq!(report["unresolved_path_claims"], json!([]));
        assert_eq!(report["unverified_path_claims"][0]["path_sha256"], claim);
        assert!(report["ownership_diagnostic"].as_str().is_some());
        assert!(exclusions(&primary, Some(&state), ExclusionAction::Release(&linked)).is_err());
        assert_eq!(fs::read_to_string(&exclude)?, legacy);
        fs::write(&moved_manifest, &ownership)?;
        assert!(
            exclusions(&primary, Some(&state), ExclusionAction::Release(&linked))
                .unwrap_err()
                .to_string()
                .contains("owned by registered worktree")
        );
        assert_eq!(fs::read_to_string(&exclude)?, legacy);
        let moved_config = moved.join(".codex/config.toml");
        let config_before = fs::read(&moved_config)?;
        assert!(enable(&moved, &runtime, &cli, &state)
            .unwrap_err()
            .to_string()
            .contains("run codex disable in this worktree before enabling integration"));
        assert_eq!(fs::read(&moved_config)?, config_before);
        assert_eq!(fs::read(&moved_manifest)?, ownership);
        assert_eq!(fs::read_to_string(&exclude)?, legacy);
        disable(&moved, &state)?;
        assert_eq!(fs::read(&exclude)?, original);
        enable(&moved, &runtime, &cli, &state)?;
        let fresh: OwnershipManifest = serde_json::from_slice(&fs::read(&moved_manifest)?)?;
        assert_eq!(fresh.git_owner.as_deref(), Some(stable.as_str()));
        assert_eq!(fresh.repository, moved);
        disable(&moved, &state)?;
        assert_eq!(fs::read(&exclude)?, original);

        assert!(git()
            .args(["worktree", "remove"])
            .arg(&moved)
            .status()?
            .success());
        // A path-only rule has no registered owner left to complete disable.
        fs::write(&exclude, &legacy)?;
        let unresolved = exclusions(&primary, Some(&state), ExclusionAction::Inspect)?;
        assert_eq!(unresolved["changed"], false);
        assert_eq!(
            unresolved["unresolved_path_claims"][0]["path_sha256"],
            claim
        );
        assert_eq!(fs::read_to_string(&exclude)?, legacy);
        assert!(exclusions(&primary, Some(&state), ExclusionAction::Release(&moved)).is_err());
        assert_eq!(fs::read_to_string(&exclude)?, legacy);
        let config = primary.join(".codex").join(CONFIG_NAME);
        fs::create_dir_all(config.parent().ok_or("config directory")?)?;
        fs::write(&config, b"model = \"user choice\"\n")?;
        let released = exclusions(&primary, Some(&state), ExclusionAction::Release(&linked))?;
        assert_eq!(released["changed"], true);
        assert_eq!(released["unresolved_path_claims"], json!([]));
        assert_eq!(fs::read(&exclude)?, original);
        assert_eq!(fs::read(&config)?, b"model = \"user choice\"\n");

        let unattributed = legacy
            .split_inclusive('\n')
            .filter(|line| !line.starts_with("# Volicord exclusion claims "))
            .collect::<String>();
        fs::write(&exclude, &unattributed)?;
        let absent_state = fixture.path().join("uncreated-state");
        let report = exclusions(&primary, Some(&absent_state), ExclusionAction::Inspect)?;
        assert!(!absent_state.exists());
        assert_eq!(report["unresolved_path_claims"], json!([]));
        assert_eq!(
            report["unattributed_patterns"],
            json!(["/.codex/config.toml", "/.codex/volicord-integration.json"])
        );
        assert!(report["unattributed_next_step"].as_str().is_some());
        assert!(exclusions(&primary, Some(&state), ExclusionAction::Release(&linked)).is_err());
        assert_eq!(fs::read_to_string(&exclude)?, unattributed);
        Ok(())
    }

    #[test]
    fn git_inspection_failure_never_admits_repository_mutation(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let temporary = TempDir::new()?;
        let repository = git_repository(temporary.path(), "repository");
        let (cli, _) = executable_pair(temporary.path());
        let runtime = temporary.path().join("runtime");
        let state = temporary.path().join("state");
        let codex = repository.join(".codex");
        fs::create_dir(&codex)?;
        let config = codex.join(CONFIG_NAME);
        let original = b"[example]\nvalue = true\n";
        fs::write(&config, original)?;
        assert!(Command::new("git")
            .current_dir(&repository)
            .args(["add", "-f", "--", ".codex/config.toml"])
            .status()?
            .success());
        assert!(enable(&repository, &runtime, &cli, &state)
            .unwrap_err()
            .to_string()
            .contains("is tracked"));
        let git_config = repository.join(".git/config");
        fs::write(&git_config, b"[invalid\n")?;
        for result in [
            enable(&repository, &runtime, &cli, &state),
            disable(&repository, &state),
        ] {
            assert!(result
                .unwrap_err()
                .to_string()
                .contains("Git could not identify the worktree root"));
        }
        assert_eq!(fs::read(&config)?, original);
        assert!(!codex.join(MANIFEST_NAME).exists());
        Ok(())
    }

    #[test]
    fn git_inspection_times_out_before_mutating_integration(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let temporary = TempDir::new()?;
        let repository = git_repository(temporary.path(), "repository");
        let (cli, _) = executable_pair(temporary.path());
        let runtime = temporary.path().join("runtime");
        let state = temporary.path().join("state");
        let fifo = repository.join(".git/blocking-config");
        assert!(Command::new("mkfifo").arg(&fifo).status()?.success());
        fs::write(
            repository.join(".git/config"),
            b"[include]\npath = blocking-config\n",
        )?;
        for result in [
            enable(&repository, &runtime, &cli, &state),
            disable(&repository, &state),
        ] {
            assert!(result
                .unwrap_err()
                .to_string()
                .contains("Git inspection stopped: Timeout"));
        }
        assert!(!repository.join(".codex").exists());
        Ok(())
    }

    #[test]
    fn codex_recovery_ignores_worktree_journals_and_restores_exclusion_bytes(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let temporary = TempDir::new()?;
        let repository = git_repository(temporary.path(), "repository");
        let (cli, _) = executable_pair(temporary.path());
        let runtime = temporary.path().join("runtime");
        let state_home = temporary.path().join("state");
        let config = repository.join(".codex/config.toml");
        fs::create_dir_all(config.parent().ok_or("config directory")?)?;
        fs::write(&config, b"model = \"fixture\"\n")?;
        let pending_in_worktree = repository.join(".codex/.volicord-integration.pending");
        fs::write(&pending_in_worktree, b"unowned fixture")?;
        assert_eq!(disable(&repository, &state_home)?["changed"], false);
        assert_eq!(fs::read(&config)?, b"model = \"fixture\"\n");
        assert_eq!(fs::read(&pending_in_worktree)?, b"unowned fixture");
        assert!(pending_path(&repository.join("state"), &repository).is_err());
        assert!(!repository.join("state").exists());

        let exclude = repository.join(".git/info/exclude");
        let original = b"# existing exclusion without a trailing newline";
        fs::write(&exclude, original)?;
        enable(&repository, &runtime, &cli, &state_home)?;
        enable(&repository, &runtime, &cli, &state_home)?;
        disable(&repository, &state_home)?;
        assert_eq!(fs::read(&exclude)?, original);

        fs::remove_file(&exclude)?;
        enable(&repository, &runtime, &cli, &state_home)?;
        disable(&repository, &state_home)?;
        assert!(!exclude.exists());
        Ok(())
    }

    #[test]
    fn exclusion_failure_keeps_both_enable_and_disable_retryable(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use std::os::unix::fs::PermissionsExt;
        let temporary = TempDir::new()?;
        let repository = git_repository(temporary.path(), "repository");
        let (cli, _) = executable_pair(temporary.path());
        let runtime = temporary.path().join("runtime");
        let state_home = temporary.path().join("state");
        let config = repository.join(".codex").join(CONFIG_NAME);
        let manifest = repository.join(".codex").join(MANIFEST_NAME);
        let git = GitRepository::inspect(&repository)?.ok_or("Git worktree")?;
        let pending = integration_pending_path(&state_home, &repository, Some(&git.binding))?;
        let exclude = repository.join(".git/info/exclude");
        let info = exclude.parent().ok_or("Git info directory")?;
        let initial = fs::read(&exclude)?;
        let mode = fs::metadata(info)?.permissions();
        for disabling in [false, true] {
            let enabled = disabling
                .then(|| -> std::io::Result<_> {
                    Ok((
                        fs::read(&config)?,
                        fs::read(&manifest)?,
                        fs::read(&exclude)?,
                    ))
                })
                .transpose()?;
            fs::set_permissions(info, fs::Permissions::from_mode(0o555))?;
            let result = if disabling {
                disable(&repository, &state_home)
            } else {
                enable(&repository, &runtime, &cli, &state_home)
            };
            fs::set_permissions(info, mode.clone())?;
            assert!(result.is_err());
            assert!(!pending.exists());
            if let Some((config_bytes, manifest_bytes, exclusion_bytes)) = enabled {
                assert_eq!(fs::read(&config)?, config_bytes);
                assert_eq!(fs::read(&manifest)?, manifest_bytes);
                assert_eq!(fs::read(&exclude)?, exclusion_bytes);
                disable(&repository, &state_home)?;
            } else {
                assert!(!config.exists());
                assert!(!manifest.exists());
                assert_eq!(fs::read(&exclude)?, initial);
                enable(&repository, &runtime, &cli, &state_home)?;
            }
        }
        assert!(!config.exists());
        assert!(!manifest.exists());
        Ok(())
    }

    #[test]
    fn enable_is_repository_scoped_idempotent_and_reversibly_preserves_unrelated_state() {
        let temporary = TempDir::new().expect("temporary");
        let authorized = git_repository(temporary.path(), "authorized");
        let unauthorized = git_repository(temporary.path(), "unauthorized");
        let codex_dir = authorized.join(".codex");
        fs::create_dir(&codex_dir).expect("codex dir");
        fs::write(
            codex_dir.join(CONFIG_NAME),
            "model = \"gpt-test\"\n\n[[hooks.Stop]]\n\n[[hooks.Stop.hooks]]\ntype = \"command\"\ncommand = \"true\"\n",
        )
        .expect("existing config");
        let status_before = Command::new("git")
            .args(["status", "--short"])
            .current_dir(&authorized)
            .output()
            .expect("status before enable")
            .stdout;
        let (cli, mcp) = executable_pair(temporary.path());
        let runtime = temporary.path().join("runtime");
        let state_home = temporary.path().join("state");

        enable(&authorized, &runtime, &cli, &state_home).expect("enable");
        let first = fs::read_to_string(codex_dir.join(CONFIG_NAME)).expect("config");
        enable(&authorized, &runtime, &cli, &state_home).expect("idempotent enable");
        let second = fs::read_to_string(codex_dir.join(CONFIG_NAME)).expect("config");
        assert_eq!(first, second);
        assert!(first.contains("model = \"gpt-test\""));
        assert!(first.contains("[[hooks.Stop]]"));
        assert!(first.contains(&format!("command = \"{}\"", mcp.display())));
        assert!(first.contains("required = true"));
        assert!(first.contains(SESSION_MATCHER));
        assert!(!unauthorized.join(".codex").exists());
        let status = Command::new("git")
            .args(["status", "--short"])
            .current_dir(&authorized)
            .output()
            .expect("status");
        assert_eq!(status.stdout, status_before);

        disable(&authorized, &state_home).expect("disable");
        let restored = fs::read_to_string(codex_dir.join(CONFIG_NAME)).expect("restored config");
        assert!(restored.contains("model = \"gpt-test\""));
        assert!(restored.contains("[[hooks.Stop]]"));
        assert!(!restored.contains("volicord"));
        assert!(!codex_dir.join(MANIFEST_NAME).exists());
        disable(&authorized, &state_home).expect("idempotent disable");
    }

    #[test]
    fn owned_generated_config_is_removed_and_conflicts_are_bounded() {
        let temporary = TempDir::new().expect("temporary");
        let repository = git_repository(temporary.path(), "repository");
        let (cli, _) = executable_pair(temporary.path());
        let runtime = temporary.path().join("runtime");
        let state_home = temporary.path().join("state");
        enable(&repository, &runtime, &cli, &state_home).expect("enable");
        disable(&repository, &state_home).expect("disable");
        assert!(!repository.join(".codex/config.toml").exists());

        fs::create_dir_all(repository.join(".codex")).expect("codex dir");
        fs::write(
            repository.join(".codex/config.toml"),
            "[mcp_servers.volicord]\ncommand = \"project-owned\"\n",
        )
        .expect("conflict config");
        let error = enable(&repository, &runtime, &cli, &state_home).expect_err("unowned conflict");
        assert!(error.message().contains("Codex integration conflict"));
        assert!(fs::read_to_string(repository.join(".codex/config.toml"))
            .expect("unchanged")
            .contains("project-owned"));

        fs::write(
            repository.join(".codex/config.toml"),
            "model = \"tracked\"\n",
        )
        .expect("tracked config");
        let status = Command::new("git")
            .args(["add", "-f", ".codex/config.toml"])
            .current_dir(&repository)
            .status()
            .expect("git add");
        assert!(status.success());
        let error = enable(&repository, &runtime, &cli, &state_home).expect_err("tracked conflict");
        assert!(error.message().contains("is tracked"));
    }

    #[test]
    fn session_start_is_bounded_to_the_authorized_repository_without_runtime_access() {
        let temporary = TempDir::new().expect("temporary");
        let authorized = temporary.path().join("authorized");
        let child = authorized.join("src");
        let unauthorized = temporary.path().join("unauthorized");
        fs::create_dir_all(&child).expect("authorized");
        fs::create_dir(&unauthorized).expect("unauthorized");
        let authorized = fs::canonicalize(authorized).expect("canonical authorized");
        let event = |cwd: &Path, source: &str| {
            serde_json::to_vec(&json!({
                "hook_event_name":"SessionStart",
                "session_id":"session",
                "cwd":cwd,
                "source":source,
                "model":"model",
                "permission_mode":"default",
                "transcript_path":null,
            }))
            .expect("event")
        };
        for source in ["startup", "resume", "clear", "compact"] {
            let encoded = event(&child, source);
            let mut input = encoded.as_slice();
            let output = session_start(&authorized, Path::new("/runtime"), &mut input)
                .expect("matching hook")
                .expect("activation context");
            assert_eq!(
                output["hookSpecificOutput"]["hookEventName"],
                "SessionStart"
            );
            assert_eq!(
                output["hookSpecificOutput"]["additionalContext"],
                activation_context(
                    &child,
                    "session",
                    Path::new("/runtime"),
                    &env::current_exe().expect("executable"),
                    &authorized
                )
            );
            let context = output["hookSpecificOutput"]["additionalContext"]
                .as_str()
                .expect("activation context text");
            assert!(context.contains("Start project work with project_resolve"));
            assert!(context.contains("project_resolve using the MCP tool"));
            assert!(context.contains("workflow.required_next_action"));
            assert!(context.contains("blocks_ordinary_work is false"));
            assert!(context.contains("for implementation"));
            assert!(context.contains(
                "Authorized explanation-only: no new Goal/Discovery/Decision/Checkpoint"
            ));
            assert!(context.contains("ordinary blockers remain"));
            for rule in [
                "Learning: assess the full request",
                "Explicit bounded requests to reason together about important trade-offs",
                "need no keyword",
                "exact Source/statement and matching Learning/Preference Context",
                "Routine dimensions need no Deliberation/Question/Decision",
                "Code/tests/docs or result reports alone stay inactive",
                "work source run --check-input (coverage and sandbox permissions)",
                "MCP work_source record_check",
                "link retries to the exact prior Checkpoint/Source across environments",
            ] {
                assert!(
                    context.contains(rule),
                    "missing participation/check boundary: {rule}"
                );
            }
            assert!(context.contains("call decision_record promptly"));
            assert!(context.contains("existing valid presentation_receipt_id"));
            assert!(context.contains("exact revision, exact current user_turn"));
            assert!(context.contains("user_rationale"));
            assert!(context.contains("No repeat confirmation of unchanged Questions"));
            assert!(context.contains("Explanation is not a Decision; clarify ambiguity"));
            assert!(context.contains(
                "Changed revisions or stale/invalid receipts require current presentation"
            ));
            assert!(context.contains("caller-supplied current-host response"));
            assert!(context.contains("Never infer a Decision from recommendation or silence"));
            assert!(context.contains("stronger confirmation only for existing high-risk effects"));
            assert!(context.contains("Never infer user authority from agent recommendation"));
            assert!(context.contains("separate exact provider authorization"));
            assert!(context.contains("Recall is not completion"));
            assert!(context.contains("--tool-schema TOOL"));
            assert!(context.contains("without invoking tools or opening a Runtime"));
            assert!(context.contains(&shell_quote(
                &env::current_exe()
                    .expect("executable")
                    .with_file_name("volicord-mcp")
            )));
            assert!(context.contains("work explain prepare/record --work ID"));
            assert!(context.contains("decision explain prepare/record --decision ID"));
            for rule in [
                "MCP work_explanation produce",
                "Permitted Sources: work_source",
                "work_explanation read_source",
                "author/record exact bindings",
                "Prepare/read/GET never generate or transmit",
                "no server-side model dispatch or generation quota",
                "Missing host access/authority blocks",
            ] {
                assert!(
                    context.contains(rule),
                    "missing explanation boundary: {rule}"
                );
            }
            assert!(context.contains("Complete requested tests/build/lint/verification to termination before completion; report blockers"));
            assert!(context.contains("Inspect/explain-only needs no execution"));
            assert!(context.contains("no repository writes or rebasing blocked work"));
            assert!(context.contains("Verified completion/pause: rerun relevant bounded verification after the final meaningful mutation"));
            assert!(context.contains("Pre-mutation success, inspection, prior Checkpoint or prose cannot certify later changes"));
            assert!(context.contains("Use standalone bounded verification for terminal evidence"));
            assert!(context.contains(
                "Forward the unmodified tool result for each check and poll in separate calls"
            ));
            assert!(context
                .contains("mixed/ambiguous compound diagnostics cannot be sole terminal evidence"));
            assert!(context.contains("exact transient invocation and numeric exit/termination observable for the same execution through polling"));
            assert!(context.contains("Record only observed outcomes; retain no raw arguments"));
            assert!(context.contains("Read-only/explanation-only/no-write continuation needs no post-mutation verification"));
            for rule in [
                "No-write research/prototype: completed bounded scratch experiment",
                "exact invocation/numeric exit/termination",
                "only read-only inspection/reporting until Checkpoint",
                "Later substantive diagnostics need a new bounded completed experiment",
                "no changed paths and terminal experiment evidence, never a superseded run",
                "Preserve failed/indeterminate experiments",
                "prose/output or arbitrary command success cannot certify repository validation",
            ] {
                assert!(
                    context.contains(rule),
                    "missing no-write evidence boundary: {rule}"
                );
            }
            assert!(context.contains("compatibility surfaces linked to focused verification"));
            assert!(context.contains(
                "ready_for_work covers only current authority and bound executable scope"
            ));
            assert!(context.contains("new path, component, work context, or coupled artifact"));
            assert!(context.contains("before its first affected write"));
            assert!(context
                .contains("Review/Discovery authority changes or binding becomes stale/invalid"));
            assert!(context.contains("materiality_review inspect"));
            assert!(context.contains(
                "post-work analysis cannot replace pre-work authority or certify earlier writes"
            ));
            assert!(!context.contains("submit a Question Candidate"));
            assert!(
                context
                    .lines()
                    .filter(|line| !line.starts_with("CLI route:"))
                    .collect::<Vec<_>>()
                    .join("\n")
                    .len()
                    < 4096,
                "activation guidance should stay compact independently of installed path lengths"
            );
        }
        let encoded = event(&unauthorized, "startup");
        let mut input = encoded.as_slice();
        assert!(
            session_start(&authorized, Path::new("/runtime"), &mut input)
                .expect("nonmatching hook")
                .is_none()
        );

        let runtime = temporary.path().join("must-not-exist-runtime");
        for (cwd, expects_context) in [(&unauthorized, false), (&child, true)] {
            let encoded = event(cwd, "startup");
            let mut input = encoded.as_slice();
            let mut stdout = Vec::new();
            let mut stderr = Vec::new();
            let exit = crate::run_cli_with_input(
                [
                    "--runtime",
                    runtime.to_str().expect("runtime path"),
                    "--repository",
                    authorized.to_str().expect("authorized path"),
                    "codex",
                    "hook",
                ],
                &mut input,
                &mut stdout,
                &mut stderr,
            );
            assert_eq!(
                exit,
                crate::CliExit::SUCCESS,
                "{}",
                String::from_utf8_lossy(&stderr)
            );
            assert_eq!(!stdout.is_empty(), expects_context);
            if expects_context {
                let output: Value = serde_json::from_slice(&stdout).expect("hook protocol JSON");
                assert_eq!(
                    output["hookSpecificOutput"]["hookEventName"],
                    "SessionStart"
                );
                assert_eq!(
                    output["hookSpecificOutput"]["additionalContext"],
                    activation_context(
                        cwd,
                        "session",
                        &runtime,
                        &env::current_exe().expect("executable"),
                        &authorized
                    )
                );
            }
            assert!(!runtime.exists());
        }
    }
}
