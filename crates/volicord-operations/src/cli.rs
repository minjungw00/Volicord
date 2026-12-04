mod reading_output;
use reading_output::{
    render_analysis_summary, render_field, render_repository_answer, render_verification_report,
};

use crate::{
    bounded_repository_analysis_json, complete_repository_analysis_json,
    operations::{parse_identity, select_document},
    ConfirmationDecision, ConfirmationRequestId, Error, GuardedEffectCategory, GuardedEffectDraft,
    GuardedRisk, LocalOperations, RequestingProvenance, RuntimeLayout,
};
use clap::{Arg, ArgAction, ArgMatches, Command};
use serde_json::{json, Value};
use std::{
    env,
    ffi::{OsStr, OsString},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command as ProcessCommand,
};
use volicord_context::{
    BundleComparison, BundleConflictClass, BundleMergeStatus, CanonicalRecordId, CheckpointDraft,
    CheckpointKind, ContextItemCorrectionDraft, ContextItemId, CorrectionKind,
    DecisionCorrectionDraft, DecisionId, MergeResolution, MergeResolutionMode, OperationId,
    Principal, PrincipalKind, ProjectId, SourceId, UserAcceptanceFact, UserAcceptanceState,
    UserReviewFact, UserReviewState, VerificationFact, VerificationState, WorkState,
};
use volicord_privacy::{
    ProviderIntentProvenance, ProviderOptInPolicy, ProviderRetentionPolicy, SecretFilteringPolicy,
    SourceExclusionPolicy,
};
use volicord_projections::{
    build_project_understanding, DocumentKind, DocumentRequest, FixedLocale, GeneratorIdentity,
    NarrativeRealizationState, OutputFormat, RequestedDestination, UnderstandingBound,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CliExit(i32);

impl CliExit {
    pub const SUCCESS: Self = Self(0);
    pub const USAGE: Self = Self(2);
    pub const FAILURE: Self = Self(1);
    pub const fn code(self) -> i32 {
        self.0
    }
}

pub fn run_cli<I, S>(args: I, stdout: &mut dyn Write, stderr: &mut dyn Write) -> CliExit
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    run_cli_with_input(args, &mut std::io::empty(), stdout, stderr)
}

pub fn run_cli_with_input<I, S>(
    args: I,
    input: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> CliExit
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    let mut argv = vec![OsString::from("volicord")];
    argv.extend(args.into_iter().map(Into::into));
    let matches = match command().try_get_matches_from(argv) {
        Ok(matches) => matches,
        Err(error) => {
            let exit = if error.use_stderr() {
                CliExit::USAGE
            } else {
                CliExit::SUCCESS
            };
            if error.use_stderr() {
                let _ = write!(stderr, "{error}");
            } else {
                let _ = write!(stdout, "{error}");
            }
            return exit;
        }
    };
    let explanation_operation = matches!(
        matches.subcommand_name(),
        Some("work" | "decision" | "repository")
    );
    let runtime = matches
        .get_one::<PathBuf>("runtime")
        .map_or_else(RuntimeLayout::from_environment, |path| {
            RuntimeLayout::new(path.clone())
        });
    let (result, runtime) = match runtime {
        Ok(layout) => (
            execute(matches, layout.clone(), input, stdout),
            Some(layout),
        ),
        Err(error) => (Err(error), None),
    };
    match result {
        Ok(()) => CliExit::SUCCESS,
        Err(error) => {
            let _ = writeln!(stderr, "Error: {}", error.message());
            if let Some(diagnostic) = error
                .canonical_cause()
                .and_then(|cause| cause.scoped_check_failure())
            {
                // Closed typed metadata only, never the generic storage chain.
                if let Ok(detail) = serde_json::to_string(diagnostic) {
                    let _ = writeln!(stderr, "Scoped check basis: {detail}");
                }
            }
            if let Some(diagnostic) = error.analysis_receipt_failure() {
                let detail = serde_json::json!({"diagnostic":"analysis_attempt_receipt_unavailable",
                    "project_id":diagnostic.project_id.to_string(),"operation_id":diagnostic.operation_id.to_string(),
                    "primary_failed":diagnostic.primary_failed,
                    "published_analysis_snapshot":diagnostic.published_analysis_snapshot.map(|id|id.to_string()),
                    "published_operation_state":diagnostic.published_operation_state.map(|state|format!("{state:?}").to_lowercase()),
                    "next_supported_action":"inspect status before retrying analysis"});
                let _ = writeln!(stderr, "Analysis outcome: {detail}");
                if let (Some(snapshot), Some(layout)) =
                    (diagnostic.published_analysis_snapshot, &runtime)
                {
                    let project = diagnostic.project_id;
                    if layout
                        .root()
                        .to_str()
                        .is_some_and(|value| !value.chars().any(char::is_control))
                    {
                        let runtime = crate::codex::shell_quote(layout.root());
                        let _ = writeln!(stderr,
                            "Read the published analysis without rerunning it:\n  volicord --runtime {runtime} --project {project} --json repository explain evidence --analysis {snapshot}");
                    } else {
                        let _ = writeln!(stderr,
                            "Read the published analysis with repository explain evidence in the original Runtime Home. Use Project {project} and --analysis {snapshot}.");
                    }
                    return CliExit::FAILURE;
                }
            }
            if !explanation_operation {
                let _ = writeln!(
                    stderr,
                    "Try 'volicord --help' or the command's '--help' for usage."
                );
            }
            CliExit::FAILURE
        }
    }
}

fn execute(
    matches: ArgMatches,
    runtime: RuntimeLayout,
    input: &mut dyn Read,
    stdout: &mut dyn Write,
) -> Result<(), Error> {
    let mut format = OutputMode {
        json: matches.get_flag("json"),
        locale: match matches
            .get_one::<String>("locale")
            .map(String::as_str)
            .unwrap_or("en")
        {
            "ko" => CliLocale::Korean,
            _ => CliLocale::English,
        },
    };
    let selection = ProjectSelection {
        explicit: matches
            .get_one::<String>("project")
            .map(|value| project_id(value))
            .transpose()?,
        repository: matches.get_one::<PathBuf>("repository").cloned(),
        locale: format.locale,
    };
    let (name, command_matches) = matches
        .subcommand()
        .ok_or_else(|| Error::new("a command is required"))?;
    // Lifecycle hooks are a host protocol even when ordinary CLI output is human-readable.
    if name == "codex" && command_matches.subcommand_name() == Some("hook") {
        format.json = true;
    }
    let operations = LocalOperations::new(runtime.clone());
    let value = dispatch(
        name,
        command_matches,
        &operations,
        &runtime,
        &selection,
        input,
    )?;
    if let Some(value) = value {
        render(&value, format, stdout)?;
        if !format.json && name == "context" && command_matches.subcommand_name() == Some("import")
        {
            let runtime_option = matches
                .get_one::<PathBuf>("runtime")
                .map(|_| ("--runtime", runtime.root()));
            let repository_option = selection
                .repository
                .as_deref()
                .map(|path| ("--repository", path));
            if let Some(project) = value["project_id"].as_str() {
                write_import_bind_hint(
                    stdout,
                    format.locale,
                    project,
                    runtime_option,
                    repository_option,
                )?;
            }
        }
    }
    Ok(())
}

const USAGE: &str = "volicord [OPTIONS] <COMMAND>";

#[derive(Clone, Copy)]
enum CliLocale {
    English,
    Korean,
}

#[derive(Clone, Copy)]
struct OutputMode {
    json: bool,
    locale: CliLocale,
}

struct ProjectSelection {
    explicit: Option<ProjectId>,
    repository: Option<PathBuf>,
    locale: CliLocale,
}

const PROJECT_SETUP_HELP: &str = "For a new Project, run `volicord init` in its checkout.\nTo connect a checkout to an existing Project, run `volicord --project PROJECT_ID bind`.";

fn write_import_bind_hint(
    stdout: &mut dyn Write,
    locale: CliLocale,
    project: &str,
    runtime: Option<(&str, &Path)>,
    repository: Option<(&str, &Path)>,
) -> Result<(), Error> {
    let hint = match locale {
        CliLocale::English => "To connect a checkout to this Project, run the following in that checkout, using the same Runtime Home:",
        CliLocale::Korean => "이 프로젝트에 체크아웃을 연결하려면 해당 체크아웃에서 같은 Runtime Home을 사용해 다음 명령을 실행하세요:",
    };
    let mut command = String::from("volicord");
    for (option, path) in runtime.into_iter().chain(repository) {
        let argument = match path.to_str() {
            Some(path_text) if !path_text.chars().any(char::is_control) => {
                crate::codex::shell_quote(path)
            }
            _ if option == "--runtime" => "RUNTIME_PATH".into(),
            _ => "REPOSITORY_PATH".into(),
        };
        command.push_str(&format!(" {option} {argument}"));
    }
    writeln!(stdout, "\n{hint}\n  {command} --project {project} bind")
        .map_err(|error| Error::with_source("cannot write CLI result", error))
}

fn command() -> Command {
    Command::new("volicord")
        .about("Understand a repository, preserve its decisions, and resume work")
        .long_about("Volicord is a local-first project understanding and decision-memory tool. Ordinary project commands resolve the repository from --repository or the current directory, so a Project ID is rarely needed.")
        .arg_required_else_help(true)
        .disable_help_subcommand(true)
        .after_help("Examples:\n  volicord init \"My Project\"\n  volicord status\n  volicord analyze\n  volicord recall\n  volicord document preview handoff-resume\n  volicord context export --output /tmp/project.volicord.json\n  volicord doctor check")
        .arg(path_arg("runtime", "runtime", "Use an explicit Runtime Home").global(true))
        .arg(path_arg("repository", "repository", "Resolve the Project from this repository").global(true))
        .arg(Arg::new("project").long("project").value_name("PROJECT_ID").help("Select a Project explicitly when repository resolution is ambiguous").global(true))
        .arg(Arg::new("json").long("json").help("Emit machine-readable JSON").action(ArgAction::SetTrue).global(true))
        .arg(Arg::new("locale").long("locale").value_name("LOCALE").value_parser(["en", "ko"]).default_value("en").help("Locale for fixed CLI text: en or ko").global(true))
        .subcommand(Command::new("init").about("Initialize and bind a Project to a repository").arg(Arg::new("name").value_name("NAME").help("Project display name")).arg(Arg::new("no_bind").long("no-bind").help("Initialize without binding a repository").action(ArgAction::SetTrue)).after_help("Examples:\n  volicord init \"Payments Service\"\n  volicord --repository /work/payments init \"Payments Service\""))
        .subcommand(Command::new("bind").about("Bind an existing Project to this repository").arg(Arg::new("revision").long("revision").value_name("REVISION")).after_help("Example:\n  volicord --project PROJECT_ID --repository /work/clone bind"))
        .subcommand(Command::new("status").arg(reading_language()).about("Show current Project Understanding").after_help(PROJECT_SETUP_HELP))
        .subcommand(Command::new("analyze").about("Analyze the current repository")
            .arg(repeat_arg("exclude", "PATH", "Exclude a repository-relative path"))
            .arg(Arg::new("summary").long("summary").action(ArgAction::SetTrue)
                .help("Show representative diagnostics and coverage counts in JSON output")))
        .subcommand(Command::new("recall").arg(reading_language()).about("Resume from bounded Project memory").after_help(PROJECT_SETUP_HELP))
        .subcommand(Command::new("questions").about("Show the current material Question frontier").arg(repeat_arg("scope", "SCOPE", "Restrict the material scope")))
        .subcommand(Command::new("decisions").arg(reading_language()).about("Inspect current and historical Decisions"))
        .subcommand(explanation_command("work"))
        .subcommand(explanation_command("decision"))
        .subcommand(repository_command())
        .subcommand(document_command())
        .subcommand(viewer_command())
        .subcommand(context_command())
        .subcommand(privacy_command())
        .subcommand(doctor_command())
        .subcommand(codex_command())
        .subcommand(advanced_command())
}

fn reading_language() -> Arg {
    Arg::new("language")
        .long("language")
        .default_value("en")
        .help("Exact generated answer language")
}
fn reading_options(matches: &ArgMatches) -> (&str, FixedLocale) {
    (
        matches
            .get_one::<String>("language")
            .map(String::as_str)
            .unwrap_or("en"),
        match matches.get_one::<String>("locale").map(String::as_str) {
            Some("ko") => FixedLocale::Korean,
            _ => FixedLocale::English,
        },
    )
}
fn path_arg(id: &'static str, long: &'static str, help: &'static str) -> Arg {
    Arg::new(id)
        .long(long)
        .value_name("PATH")
        .value_parser(clap::value_parser!(PathBuf))
        .help(help)
}

fn repeat_arg(id: &'static str, value: &'static str, help: &'static str) -> Arg {
    Arg::new(id)
        .long(id)
        .value_name(value)
        .action(ArgAction::Append)
        .help(help)
}

fn explanation_command(kind: &'static str) -> Command {
    let subject = || {
        Arg::new(if kind == "repository" {
            "analysis"
        } else {
            kind
        })
        .long(if kind == "repository" {
            "analysis"
        } else {
            kind
        })
        .required(true)
        .value_name("SUBJECT_ID")
    };
    let language = || {
        Arg::new("language")
            .long("language")
            .default_value("en")
            .value_name("LANGUAGE")
    };
    let mut command = Command::new(kind)
        .about("Read and explain a specific subject")
        .subcommand_required(true)
        .subcommand(
            Command::new("explain")
                .about("Explicit active-host explanation; never invokes a background provider")
                .subcommand_required(true)
                .subcommand(
                    Command::new("prepare")
                        .about("Read full evidence and generation instructions")
                        .arg(subject())
                        .arg(language()),
                )
                .subcommand(
                    Command::new("production-assess")
                        .about(
                            "Record diagram applicability, actual authorship or missing evidence",
                        )
                        .arg(subject())
                        .arg(language())
                        .arg(
                            Arg::new("production-id")
                                .long("production-id")
                                .required(true),
                        )
                        .arg(
                            path_arg("input", "input", "ExplanationDiagramAssessment JSON")
                                .required(true),
                        ),
                )
                .subcommand(
                    Command::new("production-review")
                        .about("Record active-host reader review of one exact realization; not independent semantic approval")
                        .arg(subject()).arg(language())
                        .arg(Arg::new("production-id").long("production-id").required(true))
                        .arg(path_arg("realization", "realization", "Exact composed realization JSON; independent unchanged input bound").required(true))
                        .arg(path_arg("input", "input", "Reader review JSON with checks only").required(true)),
                )
                .subcommand(
                    Command::new("produce")
                        .about(
                            "Explicit host production intent; unchanged current bases are skipped",
                        )
                        .arg(subject())
                        .arg(language())
                        .arg(
                            Arg::new("reason")
                                .long("reason")
                                .required(true)
                                .value_parser(["initiation", "progress", "boundary", "refinement"]),
                        ),
                )
                .subcommand(
                    Command::new("production-status")
                        .about("Read exact production and recovery state; never generates")
                        .arg(subject())
                        .arg(language()),
                )
                .subcommand(
                    Command::new("production-fail")
                        .about("Retain an observed host production failure")
                        .arg(subject())
                        .arg(language())
                        .arg(
                            Arg::new("production-id")
                                .long("production-id")
                                .required(true),
                        )
                        .arg(
                            Arg::new("failure")
                                .long("failure")
                                .required(true)
                                .value_parser([
                                    "host_unavailable",
                                    "source_unavailable",
                                    "authoring_failed",
                                    "interrupted",
                                ]),
                        ),
                )
                .subcommand(
                    Command::new("record")
                        .about(
                            "Retain an explicitly generated host response with current grounding",
                        )
                        .arg(subject())
                        .arg(language())
                        .arg(
                            Arg::new("production-id").long("production-id").help(
                                "Exact intent returned by produce; rejects superseded attempts",
                            ),
                        )
                        .arg(
                            path_arg("input", "input", "Host-generated realization JSON")
                                .required(true),
                        ),
                )
                .subcommand(
                    Command::new("delete")
                        .about("Delete all retained explanations for this subject")
                        .arg(subject()),
                ),
        );
    if kind == "work" || kind == "decision" {
        command = command.mut_subcommand("explain", |explain| {
            explain.subcommand(
                Command::new("compose")
                    .about("Bind a host-authored article; no generation or retention")
                    .arg(subject())
                    .arg(
                        path_arg("input", "input", "Host-authored Work draft JSON").required(true),
                    ),
            )
        });
        command = command.mut_subcommand("explain", |explain| {
            explain.subcommand(
                Command::new("read-evidence")
                    .about("Read one exact canonical explanation field in bounded UTF-8 pages")
                    .arg(subject())
                    .arg(language())
                    .arg(
                        Arg::new("plan-fingerprint")
                            .long("plan-fingerprint")
                            .required(true),
                    )
                    .arg(Arg::new("evidence-key").long("evidence-key").required(true))
                    .arg(Arg::new("expected-fingerprint").long("expected-fingerprint"))
                    .arg(
                        Arg::new("offset")
                            .long("offset")
                            .default_value("0")
                            .value_parser(clap::value_parser!(usize)),
                    ),
            )
        });
        if kind == "work" {
            command = command.mut_subcommand("explain", |explain| {
                let explain = explain.subcommand(
                    Command::new("editions")
                        .about("List previously published languages in one Work scope")
                        .arg(subject())
                        .arg(Arg::new("after-language").long("after-language")),
                );
                [
                    "prepare",
                    "read-evidence",
                    "compose",
                    "record",
                    "delete",
                    "produce",
                    "production-status",
                    "production-fail",
                    "production-assess",
                    "production-review",
                    "editions",
                ]
                .into_iter()
                .fold(explain, |command, action| {
                    command.mut_subcommand(action, |action| {
                        action.arg(
                            Arg::new("scope")
                                .long("scope")
                                .default_value("article")
                                .value_parser(["article", "name", "summary"]),
                        )
                    })
                })
            });
            command = command.subcommand(Command::new("check").about("Record a reported assertion from an exact retained declared local run into a same-Work Checkpoint").arg(path_arg("input", "input", "WorkCheckRecording JSON; no execution authority").required(true))).subcommand(work_source_command()).subcommand(Command::new("verification").about("Read independent typed verification and retained execution facts; never generates").arg(Arg::new("work").long("work").required(true)));
        }
    }
    command
}

fn work_source_command() -> Command {
    let work = || Arg::new("work").long("work").required(true);
    let analysis = || Arg::new("analysis").long("analysis").required(true);
    let source = || Arg::new("source").long("source").required(true);
    let retention = || {
        Arg::new("retain-seconds")
            .long("retain-seconds")
            .required(true)
            .value_parser(clap::value_parser!(u64).range(1..=604800))
    };
    Command::new("source")
        .about("Explicit local Work evidence; reads never capture or renew retention")
        .subcommand_required(true)
        .subcommand(Command::new("observe")
            .about("Observe one included UTF-8 file or bounded byte region in the selected analysis")
            .arg(work()).arg(analysis()).arg(retention())
            .arg(Arg::new("path").long("path").required(true))
            .arg(Arg::new("before-source").long("before-source"))
            .arg(Arg::new("start-byte").long("start-byte").requires("end-byte")
                .value_parser(clap::value_parser!(usize)))
            .arg(Arg::new("end-byte").long("end-byte").requires("start-byte")
                .value_parser(clap::value_parser!(usize))))
        .subcommand(Command::new("run")
            .about("Execute an explicitly permitted local command and retain bounded non-secret output")
            .after_help("The selected analysis identifies the requested basis; it does not prove the execution-time tree or assertion coverage. Command exit is in the Source outcome, distinct from successful evidence recording. No browser/MCP execution authority is added.")
            .arg(work()).arg(analysis()).arg(retention())
            .arg(path_arg("check-input", "check-input", "Optional CheckDeclaration JSON: key, purpose, assertion, coverage/environment or null, target_paths"))
            .arg(Arg::new("label").long("label").required(true))
            .arg(Arg::new("timeout-seconds").long("timeout-seconds").required(true)
                .help("Positive deadline for this command, independent of output retention")
                .value_parser(clap::value_parser!(u64).range(1..)))
            .arg(Arg::new("command").required(true).num_args(1..).last(true)
                .value_name("PROGRAM [ARG...]")))
        .subcommand(Command::new("list").about("Page exact-Work metadata through the canonical inspector; join compact JSON chunks, never Source bodies").arg(work())
            .arg(Arg::new("offset").long("offset").value_parser(clap::value_parser!(usize)).default_value("0"))
            .arg(Arg::new("expected-fingerprint").long("expected-fingerprint")))
        .subcommand(Command::new("read").about("Read one permitted retained observation; no filesystem fallback").arg(work()).arg(source()))
        .subcommand(Command::new("verify-origin").about("Verify an exact retained command range against a local pinned Git file; metadata only, no Source renewal")
            .arg(work()).arg(source()).arg(path_arg("input", "input", "CodeOriginRequest JSON").required(true)))
        .subcommand(Command::new("delete").about("Delete one Work Source copy, retaining canonical identity").arg(work()).arg(source()))
}

fn dispatch_work_source(
    operations: &LocalOperations,
    selection: &ProjectSelection,
    actions: &ArgMatches,
) -> Result<Value, Error> {
    let (action, args) = actions
        .subcommand()
        .ok_or_else(|| Error::new("a Source action is required"))?;
    let project = resolve_project(operations, selection)?;
    let work = ContextItemId::from_bytes(parse_identity(required(args, "work")?)?);
    let receipt = match action {
        "verify-origin" => {
            return operations.verify_work_code_origin(
                project,
                work,
                SourceId::from_bytes(parse_identity(required(args, "source")?)?),
                serde_json::from_value(read_explanation_input(args)?)
                    .map_err(|e| Error::with_source("invalid code origin request", e))?,
            )
        }
        "list" => {
            return operations.explanation_source_manifest(
                project,
                work,
                *args
                    .get_one::<usize>("offset")
                    .ok_or_else(|| Error::new("offset required"))?,
                args.get_one::<String>("expected-fingerprint").cloned(),
            )
        }
        "read" => {
            return operations.read_explanation_source(
                project,
                work,
                SourceId::from_bytes(parse_identity(required(args, "source")?)?),
            )
        }
        "delete" => {
            return Ok(
                json!({"deleted":operations.delete_work_source_observation(project, work,
            SourceId::from_bytes(parse_identity(required(args, "source")?)?))?}),
            )
        }
        "observe" | "run" => {
            let analysis = crate::AnalysisSnapshotId::from_hex(required(args, "analysis")?)
                .map_err(Error::new)?;
            let retain_seconds = *args
                .get_one::<u64>("retain-seconds")
                .ok_or_else(|| Error::new("retention is required"))?;
            if action == "observe" {
                operations.observe_work_file(crate::FileObservationRequest {
                    project_id: project,
                    work_item_id: work,
                    analysis_snapshot_id: analysis,
                    path: required(args, "path")?.into(),
                    before_source_id: args
                        .get_one::<String>("before-source")
                        .map(|s| parse_identity(s).map(SourceId::from_bytes))
                        .transpose()?,
                    byte_range: args.get_one::<usize>("start-byte").map(|start| {
                        crate::FileByteRange {
                            start_byte: *start,
                            end_byte: *args.get_one::<usize>("end-byte").unwrap_or(start),
                        }
                    }),
                    retain_seconds,
                })?
            } else {
                let mut command = args
                    .get_many::<String>("command")
                    .ok_or_else(|| Error::new("command is required"))?;
                let program = command
                    .next()
                    .ok_or_else(|| Error::new("program is required"))?
                    .clone();
                let request = crate::WorkCommandRequest {
                    project_id: project,
                    work_item_id: work,
                    analysis_snapshot_id: analysis,
                    command_label: required(args, "label")?.into(),
                    program,
                    arguments: command.cloned().collect(),
                    retain_seconds,
                    timeout: std::time::Duration::from_secs(
                        *args
                            .get_one::<u64>("timeout-seconds")
                            .ok_or_else(|| Error::new("timeout is required"))?,
                    ),
                };
                if let Some(path) = args.get_one::<PathBuf>("check-input") {
                    let declaration = serde_json::from_value(read_bounded_input(path)?)
                        .map_err(|e| Error::with_source("invalid check declaration", e))?;
                    operations.run_work_check(request, declaration)?
                } else {
                    operations.run_work_command(request)?
                }
            }
        }
        _ => return Err(Error::new("unsupported Work Source action")),
    };
    Ok(
        json!({"operation":"work_source_capture", "source_id":receipt.source_id.to_string(),
        "observation":receipt, "read_command":format!("volicord work source read --work {work} --source {}", receipt.source_id)}),
    )
}

fn repository_command() -> Command {
    let mut command = explanation_command("repository");
    // Keep one explanation shape; add only repository-specific investigation.
    command = command.mut_subcommand("explain", |explain| explain
        .subcommand(Command::new("read").about("Read the latest retained repository explanation; never generates").arg(reading_language()))
        .subcommand(Command::new("evidence").about("Inspect full exact-snapshot metadata and diagnostics; no Source bodies").arg(Arg::new("analysis").long("analysis").required(true)))
        .subcommand(Command::new("compose").about("Derive exact citations from host-authored units and selected Source ranges; does not retain")
            .arg(Arg::new("analysis").long("analysis").required(true))
            .arg(path_arg("input", "input", "Host-authored draft JSON").required(true))));
    let analysis = || Arg::new("analysis").long("analysis").required(true);
    let source = || Arg::new("source").long("source").required(true);
    command.subcommand(
        Command::new("source")
            .about("Explicit bounded repository Source observations")
            .subcommand_required(true)
            .subcommand(
                Command::new("observe")
                    .arg(analysis())
                    .arg(Arg::new("path").long("path").required(true))
                    .arg(
                        Arg::new("retain-seconds")
                            .long("retain-seconds")
                            .required(true)
                            .value_parser(clap::value_parser!(u64)),
                    )
                    .arg(
                        Arg::new("start-byte")
                            .long("start-byte")
                            .requires("end-byte")
                            .value_parser(clap::value_parser!(usize)),
                    )
                    .arg(
                        Arg::new("end-byte")
                            .long("end-byte")
                            .requires("start-byte")
                            .value_parser(clap::value_parser!(usize)),
                    ),
            )
            .subcommand(Command::new("read").arg(analysis()).arg(source()))
            .subcommand(Command::new("delete").arg(analysis()).arg(source())),
    )
}
fn read_explanation_input(args: &ArgMatches) -> Result<Value, Error> {
    read_bounded_input(required_path(args, "input")?)
}
fn read_bounded_input(path: &std::path::Path) -> Result<Value, Error> {
    let bytes = read_input_bytes(path, "host input", |_| {
        "host input exceeds 65536 UTF-8 bytes; reduce the draft and preserve grounding".into()
    })?;
    serde_json::from_slice(&bytes).map_err(|_| Error::new("invalid host input JSON"))
}

fn read_input_bytes(
    path: &Path,
    label: &str,
    oversized: impl FnOnce(usize) -> String,
) -> Result<Vec<u8>, Error> {
    let file = volicord_local_platform::open_regular_file(path)
        .map_err(|e| Error::with_source(format!("cannot open {label}"), e))?;
    let mut bytes = Vec::new();
    file.take(volicord_projections::EXPLANATION_INPUT_BYTE_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| Error::with_source(format!("cannot read {label}"), e))?;
    if bytes.len() > volicord_projections::EXPLANATION_INPUT_BYTE_LIMIT {
        return Err(Error::new(oversized(bytes.len())));
    }
    Ok(bytes)
}
fn dispatch_repository(
    operations: &LocalOperations,
    selection: &ProjectSelection,
    args: &ArgMatches,
) -> Result<Value, Error> {
    let project = resolve_project(operations, selection)?;
    let (action, args) = args
        .subcommand()
        .ok_or_else(|| Error::new("repository action required"))?;
    if action == "explain" {
        let (action, params) = args
            .subcommand()
            .ok_or_else(|| Error::new("explain action required"))?;
        if action == "read" {
            let (language, locale) = reading_options(params);
            return Ok(
                json!({"operation":"repository_explanation_read","answers":operations.read_repository_explanation(project,language,locale)?}),
            );
        }
        if action == "evidence" {
            let analysis = crate::AnalysisSnapshotId::from_hex(required(params, "analysis")?)
                .map_err(Error::new)?;
            return operations.repository_explanation_evidence(project, analysis);
        }
        if action == "compose" {
            let analysis = crate::AnalysisSnapshotId::from_hex(required(params, "analysis")?)
                .map_err(Error::new)?;
            let draft =
                serde_json::from_value(read_explanation_input(params)?).map_err(|error| {
                    Error::explanation_input("invalid repository reader draft", error)
                })?;
            return Ok(
                json!({"operation":"repository_explanation_compose","realization":operations.compose_repository_explanation(project,analysis,draft)?}),
            );
        }
        return dispatch_explanation_action(operations, selection, "repository", args);
    }
    let (action, params) = args
        .subcommand()
        .ok_or_else(|| Error::new("Source action required"))?;
    let analysis =
        crate::AnalysisSnapshotId::from_hex(required(params, "analysis")?).map_err(Error::new)?;
    match action {
        "observe" => Ok(
            json!({"operation":"repository_source_observe","observation":operations.observe_repository_file(crate::RepositoryFileObservationRequest {
            project_id:project,analysis_snapshot_id:analysis,path:required(params,"path")?.into(),retain_seconds:*params.get_one::<u64>("retain-seconds").ok_or_else(||Error::new("retention required"))?,
            byte_range:params.get_one::<usize>("start-byte").map(|start|crate::FileByteRange{start_byte:*start,end_byte:*params.get_one::<usize>("end-byte").unwrap_or(start)})
        })?}),
        ),
        "read" => Ok(operations.read_repository_explanation_source(
            project,
            analysis,
            SourceId::from_bytes(parse_identity(required(params, "source")?)?),
        )?),
        "delete" => Ok(
            json!({"deleted":operations.delete_repository_source_observation(project,analysis,SourceId::from_bytes(parse_identity(required(params,"source")?)?))?}),
        ),
        _ => Err(Error::new("unsupported repository Source action")),
    }
}

fn document_command() -> Command {
    let kind = || {
        Arg::new("kind")
            .value_name("KIND")
            .required(true)
            .value_parser([
                "project-architecture-guide",
                "decision-report",
                "implementation-plan",
                "handoff-resume",
            ])
    };
    let format = || {
        Arg::new("format")
            .long("format")
            .value_name("FORMAT")
            .value_parser(["markdown", "html"])
            .default_value("markdown")
    };
    let language = || {
        Arg::new("language")
            .long("language")
            .value_name("LANGUAGE")
            .default_value("en")
    };
    Command::new("document")
        .about("Preview or export source-grounded documents")
        .subcommand_required(true)
        .subcommand(
            Command::new("preview")
                .about("Preview a generated document")
                .arg(kind())
                .arg(format())
                .arg(language()),
        )
        .subcommand(
            Command::new("export")
                .about("Export a generated document to an explicit destination")
                .arg(kind())
                .arg(format())
                .arg(language())
                .arg(
                    Arg::new("with-audit")
                        .long("with-audit")
                        .action(ArgAction::SetTrue)
                        .help("Publish Markdown and audit.json together in a new directory"),
                )
                .arg(
                    path_arg(
                        "output",
                        "output",
                        "Absolute output file or new directory with --with-audit",
                    )
                    .required(true),
                ),
        )
}

const VIEWER_LANGUAGE_HELP: &str =
    "Use --language ko --locale ko for Korean reading content and interface. \
     --locale sets the Viewer interface and HTML default language.";

fn viewer_command() -> Command {
    Command::new("viewer")
        .about("Open or locate the local Project Understanding Viewer")
        .subcommand_required(true)
        .subcommand(Command::new("locate").about("Show the Viewer executable path"))
        .subcommand(
            Command::new("open")
                .about("Run the local Viewer until interrupted")
                .after_help(VIEWER_LANGUAGE_HELP)
                .arg(Arg::new("bind").long("bind").value_name("LOOPBACK_ADDRESS"))
                .arg(viewer_view())
                .arg(viewer_language()),
        )
        .subcommand(
            Command::new("export")
                .about("Export a self-contained read-only Viewer snapshot")
                .after_help(VIEWER_LANGUAGE_HELP)
                .arg(path_arg("output", "output", "Absolute snapshot destination").required(true))
                .arg(viewer_language()),
        )
}

fn viewer_view() -> Arg {
    Arg::new("view")
        .long("view")
        .value_name("VIEW")
        .value_parser(["overview", "repository", "work"])
        .default_value("overview")
}

fn viewer_language() -> Arg {
    Arg::new("language")
        .long("language")
        .value_name("LANGUAGE")
        .default_value("en")
        .help("Language of published reading content")
}

fn context_command() -> Command {
    Command::new("context")
        .about("Export, import, compare, and merge portable context")
        .subcommand_required(true)
        .subcommand(
            Command::new("export")
                .about("Export the current Project's portable context")
                .arg(path_arg("output", "output", "Absolute bundle destination").required(true)),
        )
        .subcommand(
            Command::new("import")
                .about("Import portable context")
                .after_help("To connect a checkout to the imported Project, run `volicord --project PROJECT_ID bind` in that checkout using the same Runtime Home.")
                .arg(path_arg("input", "input", "Absolute bundle source").required(true)),
        )
        .subcommand(
            Command::new("compare")
                .about("Compare an incoming portable bundle")
                .arg(path_arg("input", "input", "Absolute incoming bundle").required(true))
                .arg(path_arg("base", "base", "Absolute common-base bundle")),
        )
        .subcommand(
            Command::new("merge")
                .about("Automatically merge only conflict-free portable context")
                .arg(path_arg("input", "input", "Absolute incoming bundle").required(true))
                .arg(path_arg("base", "base", "Absolute common-base bundle")),
        )
        .subcommand(
            Command::new("resolve")
                .about("Apply an explicit user resolution to a portable conflict")
                .arg(path_arg("input", "input", "Absolute incoming bundle").required(true))
                .arg(
                    Arg::new("conflict_set")
                        .long("conflict-set")
                        .required(true)
                        .value_name("IDENTITY"),
                )
                .arg(
                    Arg::new("revision")
                        .long("revision")
                        .required(true)
                        .value_name("REVISION"),
                )
                .arg(
                    Arg::new("source")
                        .long("source")
                        .required(true)
                        .value_name("SOURCE_ID"),
                )
                .arg(Arg::new("mode").long("mode").required(true).value_parser([
                    "choose-local",
                    "choose-incoming",
                    "context-branch",
                    "explicit-merged",
                ]))
                .arg(path_arg("base", "base", "Absolute common-base bundle"))
                .arg(path_arg(
                    "merged_bundle",
                    "merged-bundle",
                    "Absolute explicitly merged bundle",
                )),
        )
}

fn privacy_command() -> Command {
    Command::new("privacy")
        .about("Inspect or change collection, retention and provider controls")
        .subcommand(Command::new("annotations").about("Selectively delete semantic annotations; inspect IDs with privacy status. Canonical records and provider authorization are independent.")
            .subcommand_required(true)
            .subcommands(["plan", "delete"].map(|action| {
                let command = Command::new(action)
                    .arg(repeat_arg("id", "ANNOTATION_ID", "Exact semantic annotation identity; select 1..64 distinct IDs").required(true))
                    .arg(Arg::new("request_provider_deletion").long("request-provider-deletion").action(ArgAction::SetTrue).help("Request provider deletion for these exact IDs; current Codex transport reports unsupported. No provider revocation."));
                if action == "delete" { command
                    .arg(Arg::new("expected_fingerprint").long("expected-fingerprint").required(true).help("Current fingerprint from annotations plan"))
                    .arg(Arg::new("basis").long("basis").required(true)) } else { command }
            })))
        .subcommand(Command::new("cleanup").about("Remove expired Candidate and managed bodies in explicit bounded batches; logical removal only, no provider deletion. Repeat while remaining_eligible is nonzero; incomplete partitions require inspection and retry.")
            .arg(Arg::new("limit").long("limit").default_value("64").value_parser(clap::value_parser!(u16).range(1..=256))))
        .subcommand(Command::new("collection").about("Control automatic Candidate collection; omitted filters match all values, combined filters must all match. Enabling resets only the exact scope; other opt-outs still apply. Explicit user-directed collection is independent.")
            .subcommand_required(true)
            .subcommand(Command::new("inspect").about("Inspect current collection policies"))
            .subcommands(["disable", "enable"].map(|action| Command::new(action)
                .arg(Arg::new("session").long("session"))
                .arg(Arg::new("source_operation").long("source-operation"))
                .arg(Arg::new("kind").long("kind").value_parser(crate::COLLECTION_KINDS.to_vec()))
                .arg(Arg::new("basis").long("basis").required(true)))))
        .subcommand_required(true)
        .subcommand(
            Command::new("status")
                .arg(reading_language())
                .about("Show local privacy and provider configuration"),
        )
        .subcommand(
            Command::new("enable")
                .about("Enable a provider for explicit source scopes")
                .arg(Arg::new("provider").required(true))
                .arg(Arg::new("model").required(true))
                .arg(
                    Arg::new("source")
                        .long("source")
                        .required(true)
                        .value_name("SOURCE_ID"),
                )
                .arg(
                    repeat_arg("scope", "SCOPE", "Authorize an exact source scope").required(true),
                ),
        )
        .subcommand(
            Command::new("disable")
                .about("Disable provider use without revoking its policy history")
                .arg(
                    Arg::new("source")
                        .long("source")
                        .required(true)
                        .value_name("SOURCE_ID"),
                ),
        )
        .subcommand(
            Command::new("revoke")
                .about("Revoke provider authorization")
                .arg(
                    Arg::new("source")
                        .long("source")
                        .required(true)
                        .value_name("SOURCE_ID"),
                ),
        )
}

fn doctor_command() -> Command {
    Command::new("doctor")
        .about("Inspect health and recover rebuildable state")
        .subcommand_required(true)
        .subcommand(Command::new("check").about("Check runtime and current Project health"))
        .subcommand(
            Command::new("repair")
                .about("Repair derived analysis or an interrupted forgetting operation")
                .arg(
                    Arg::new("forgetting")
                        .long("forgetting")
                        .value_name("OPERATION_ID"),
                )
                .arg(repeat_arg(
                    "exclude",
                    "PATH",
                    "Exclude a repository-relative path",
                )),
        )
        .subcommand(
            Command::new("reindex")
                .about("Discard and rebuild the current Project's derived index")
                .arg(repeat_arg(
                    "exclude",
                    "PATH",
                    "Exclude a repository-relative path",
                )),
        )
}

fn codex_command() -> Command {
    Command::new("codex")
        .about("Manage the repository-scoped Codex integration")
        .subcommand_required(true)
        .subcommand(Command::new("enable").about("Enable Volicord for a trusted repository"))
        .subcommand(
            Command::new("disable").about("Remove only Volicord-owned repository integration"),
        )
        .subcommand(
            Command::new("exclusions")
                .about("Inspect unresolved ownership in the shared Git exclusion file")
                .arg(path_arg(
                    "release",
                    "release",
                    "Release the claim for a removed worktree by its former absolute path",
                ))
                .arg(
                    Arg::new("recover_shared")
                        .long("recover-shared")
                        .value_name("JOURNAL_SHA256")
                        .help("Recover a shared exclusion change by its inspected journal digest")
                        .conflicts_with("release"),
                ),
        )
        .subcommand(Command::new("hook").hide(true))
}

fn advanced_command() -> Command {
    Command::new("advanced")
        .about("Audit, canonical-memory, checkpoint, and Guarded fallback operations")
        .subcommand_required(true)
        .subcommand(records_command())
        .subcommand(Command::new("candidates").about("Inspect bounded Session Candidate metadata"))
        .subcommand(
            Command::new("first-publication-evidence")
                .hide(true)
                .arg(
                    Arg::new("index")
                        .long("index")
                        .action(ArgAction::SetTrue)
                        .conflicts_with("input"),
                )
                .arg(
                    path_arg("input", "input", "Bounded local validation input")
                        .required_unless_present("index"),
                ),
        )
        .subcommand(
            Command::new("checkpoint")
                .about("Record a source-grounded Checkpoint")
                .arg(Arg::new("kind").required(true).value_parser([
                    "completion",
                    "pause",
                    "handoff",
                ]))
                .arg(Arg::new("source").long("source").required(true))
                .arg(Arg::new("work_item").long("work-item").required(true))
                .arg(Arg::new("next_step").long("next-step").required(true))
                .arg(Arg::new("handoff_to").long("handoff-to")),
        )
        .subcommand(guarded_command())
}

fn records_command() -> Command {
    Command::new("records")
        .about("Inspect or explicitly maintain canonical records")
        .subcommand_required(true)
        .subcommand(Command::new("list").about("Inspect canonical records"))
        .subcommand(
            Command::new("source")
                .about("Record a current-host user Source")
                .arg(Arg::new("host").long("host").required(true))
                .arg(Arg::new("session").long("session").required(true))
                .arg(Arg::new("text").long("text").required(true)),
        )
        .subcommand(record_change(
            "correct-context",
            "Correct Context Item wording",
        ))
        .subcommand(record_change(
            "correct-decision",
            "Correct Decision rationale wording",
        ))
        .subcommand(
            Command::new("supersede-decision")
                .about("Supersede a Decision with an explicit user choice")
                .arg(Arg::new("identity").required(true))
                .arg(Arg::new("source").long("source").required(true))
                .arg(Arg::new("alternative").long("alternative").required(true))
                .arg(Arg::new("rationale").long("rationale")),
        )
        .subcommand(
            Command::new("forget")
                .about("Forget one canonical record with user authorization")
                .arg(Arg::new("kind").required(true).value_parser([
                    "source",
                    "question",
                    "decision",
                    "context_item",
                    "checkpoint",
                ]))
                .arg(Arg::new("identity").required(true))
                .arg(Arg::new("source").long("source").required(true)),
        )
}

fn record_change(name: &'static str, about: &'static str) -> Command {
    Command::new(name)
        .about(about)
        .arg(Arg::new("identity").required(true))
        .arg(Arg::new("revision").long("revision").required(true))
        .arg(Arg::new("source").long("source").required(true))
        .arg(Arg::new("text").long("text").required(true))
}

fn guarded_command() -> Command {
    let response = |name: &'static str, about: &'static str| {
        Command::new(name)
            .about(about)
            .arg(Arg::new("request").required(true))
            .arg(Arg::new("revision").long("revision").required(true))
            .arg(Arg::new("fingerprint").long("fingerprint").required(true))
            .arg(Arg::new("host").long("host").required(true))
            .arg(Arg::new("session").long("session").required(true))
            .arg(Arg::new("response").long("response").required(true))
    };
    Command::new("guarded")
        .about("Use the exact-match CLI fallback for a high-risk effect")
        .subcommand_required(true)
        .subcommand(
            Command::new("request")
                .about("Create a Guarded Effect Candidate")
                .arg(Arg::new("category").required(true).value_parser([
                    "destructive-delete",
                    "migration",
                    "external-publication",
                    "cost",
                    "credential",
                    "external-source-transmission",
                    "external-message",
                    "production-data",
                    "security-setting",
                ]))
                .arg(Arg::new("action").long("action").required(true))
                .arg(Arg::new("target").long("target").required(true))
                .arg(Arg::new("effect").long("effect").required(true))
                .arg(Arg::new("risk").long("risk").required(true))
                .arg(Arg::new("expires").long("expires").required(true))
                .arg(
                    repeat_arg("scope", "SCOPE", "Bind the request to an exact scope")
                        .required(true),
                ),
        )
        .subcommand(
            Command::new("show")
                .about("Inspect an exact Guarded request")
                .arg(Arg::new("request").required(true)),
        )
        .subcommand(response("confirm", "Confirm an exact Guarded request"))
        .subcommand(response("deny", "Deny an exact Guarded request"))
}

fn dispatch(
    name: &str,
    matches: &ArgMatches,
    operations: &LocalOperations,
    runtime: &RuntimeLayout,
    selection: &ProjectSelection,
    input: &mut dyn Read,
) -> Result<Option<Value>, Error> {
    let value = match name {
        "init" => {
            let repository = if matches.get_flag("no_bind") {
                None
            } else {
                Some(repository_path(selection)?)
            };
            let name = matches
                .get_one::<String>("name")
                .cloned()
                .or_else(|| {
                    repository
                        .as_ref()
                        .and_then(|path| path.file_name())
                        .and_then(OsStr::to_str)
                        .map(str::to_owned)
                })
                .unwrap_or_else(|| "Volicord Project".to_owned());
            initialize_project(
                operations,
                name,
                repository.as_deref().map(command_path).transpose()?,
            )?
        }
        "bind" => {
            let selected_project = selection.explicit.ok_or_else(|| Error::new("bind requires --project PROJECT_ID; portable Project identity cannot be inferred from a new clone"))?;
            let repository = repository_path(selection)?;
            let revision = matches
                .get_one::<String>("revision")
                .map(|value| number(value))
                .transpose()?;
            bind_project(
                operations,
                selected_project,
                revision,
                command_path(&repository)?,
                selection.locale,
            )?
        }
        "status" => {
            let (language, locale) = reading_options(matches);
            status(
                operations,
                resolve_project(operations, selection)?,
                language,
                locale,
            )?
        }
        "analyze" => analyze(
            operations,
            resolve_project(operations, selection)?,
            many(matches, "exclude"),
            matches.get_flag("summary"),
        )?,
        "recall" => {
            let (language, locale) = reading_options(matches);
            recall(
                operations,
                resolve_project(operations, selection)?,
                language,
                locale,
            )?
        }
        "questions" => inquiry(
            operations,
            resolve_project(operations, selection)?,
            many(matches, "scope"),
        )?,
        "decisions" => {
            let (language, locale) = reading_options(matches);
            decisions(
                operations,
                resolve_project(operations, selection)?,
                language,
                locale,
            )?
        }
        "repository" => dispatch_repository(operations, selection, matches)?,
        "work" | "decision" => dispatch_explanation(operations, selection, name, matches)?,
        "document" => dispatch_document(operations, selection, matches)?,
        "viewer" => return dispatch_viewer(runtime, operations, selection, matches),
        "context" => dispatch_context(operations, selection, matches)?,
        "privacy" => dispatch_privacy(operations, selection, matches)?,
        "doctor" => dispatch_doctor(operations, selection, matches)?,
        "advanced" => dispatch_advanced(operations, selection, matches)?,
        "codex" => {
            let (action, action_matches) = matches
                .subcommand()
                .ok_or_else(|| Error::new("a Codex action is required"))?;
            use crate::codex::ExclusionAction;
            let exclusion_action = if action == "exclusions" {
                match (
                    action_matches.get_one::<PathBuf>("release"),
                    action_matches.get_one::<String>("recover_shared"),
                ) {
                    (Some(path), _) => ExclusionAction::Release(path),
                    (_, Some(digest)) => ExclusionAction::RecoverShared(digest),
                    _ => ExclusionAction::Inspect,
                }
            } else {
                ExclusionAction::Inspect
            };
            let repository = repository_path(selection)?;
            return crate::codex::execute(
                runtime.clone(),
                action,
                command_path(&repository)?,
                exclusion_action,
                input,
            );
        }
        _ => return Err(Error::new("unsupported command")),
    };
    Ok(Some(value))
}

fn dispatch_explanation(
    operations: &LocalOperations,
    selection: &ProjectSelection,
    kind: &str,
    matches: &ArgMatches,
) -> Result<Value, Error> {
    if kind == "work" {
        if let Some(args) = matches.subcommand_matches("check") {
            let project = resolve_project(operations, selection)?;
            let path = args
                .get_one::<PathBuf>("input")
                .ok_or_else(|| Error::new("input is required"))?;
            let request = serde_json::from_value(read_bounded_input(path)?)
                .map_err(|e| Error::with_source("invalid check recording", e))?;
            return Ok(
                json!({"operation":"work_check_record", "project_id":project.to_string(),
                    "receipt":operations.record_work_check(project,request)?}),
            );
        }
        if let Some(args) = matches.subcommand_matches("verification") {
            let project = resolve_project(operations, selection)?;
            let work = ContextItemId::from_bytes(parse_identity(required(args, "work")?)?);
            return Ok(
                json!({"operation":"work_verification_read","project_id":project.to_string(),"work_item_id":work.to_string(),"verification_report":operations.read_work_verification(project,work)?,"read_only":true}),
            );
        }
        if let Some(actions) = matches.subcommand_matches("source") {
            return dispatch_work_source(operations, selection, actions);
        }
    }
    let (_, actions) = matches
        .subcommand()
        .ok_or_else(|| Error::new("explain is required"))?;
    dispatch_explanation_action(operations, selection, kind, actions)
}
fn dispatch_explanation_action(
    operations: &LocalOperations,
    selection: &ProjectSelection,
    kind: &str,
    actions: &ArgMatches,
) -> Result<Value, Error> {
    let (action, args) = actions
        .subcommand()
        .ok_or_else(|| Error::new("an explanation action is required"))?;
    let project = resolve_project(operations, selection)?;
    let subject = match kind {
        "repository" => volicord_projections::ExplanationSubject::Repository(
            crate::AnalysisSnapshotId::from_hex(required(args, "analysis")?).map_err(Error::new)?,
        ),
        "work" => volicord_projections::ExplanationSubject::work_publication(
            ContextItemId::from_bytes(parse_identity(required(args, kind)?)?),
            required(args, "scope")?,
        )
        .map_err(Error::new)?,
        _ => volicord_projections::ExplanationSubject::Decision(
            volicord_context::DecisionId::from_bytes(parse_identity(required(args, kind)?)?),
        ),
    };
    match action {
        "editions" => operations.work_explanation_editions(
            project,
            subject,
            args.get_one::<String>("after-language").map(String::as_str),
        ),
        "read-evidence" => operations.read_explanation_evidence_page(
            project,
            subject,
            required(args, "language")?,
            required(args, "plan-fingerprint")?,
            required(args, "evidence-key")?,
            crate::ExplanationEvidencePage {
                offset: *args
                    .get_one::<usize>("offset")
                    .ok_or_else(|| Error::new("offset required"))?,
                expected_fingerprint: args
                    .get_one::<String>("expected-fingerprint")
                    .map(String::as_str),
            },
        ),
        "production-review" => {
            let metadata = read_explanation_input(args)?;
            if !metadata.as_object().is_some_and(|o| {
                o.contains_key("checks")
                    && o.keys().all(|key| {
                        matches!(key.as_str(), "checks" | "comparison_article_publication")
                    })
            }) {
                return Err(Error::new("reader review input requires checks and accepts comparison_article_publication; supply the exact composed response separately with --realization"));
            }
            let realization = read_bounded_input(required_path(args, "realization")?)?;
            operations.assess_explanation_reader(
                project,
                subject,
                required(args, "language")?,
                required(args, "production-id")?,
                serde_json::from_value(
                    json!({"realization":realization,"checks":metadata["checks"],
                        "comparison_article_publication":metadata["comparison_article_publication"]}),
                )
                .map_err(|error| Error::explanation_input("invalid reader review", error))?,
            )
        }
        "production-assess" => operations.assess_explanation_diagrams(
            project,
            subject,
            required(args, "language")?,
            required(args, "production-id")?,
            serde_json::from_value(read_explanation_input(args)?)
                .map_err(|_| Error::new("invalid diagram assessment"))?,
        ),
        "produce" => operations.begin_explanation_production(
            project,
            subject,
            required(args, "language")?,
            serde_json::from_value(json!(required(args, "reason")?))
                .map_err(|_| Error::new("invalid production reason"))?,
        ),
        "production-status" => {
            operations.explanation_production_status(project, subject, required(args, "language")?)
        }
        "production-fail" => operations.fail_explanation_production(
            project,
            subject,
            required(args, "language")?,
            required(args, "production-id")?,
            serde_json::from_value(json!(required(args, "failure")?))
                .map_err(|_| Error::new("invalid production failure"))?,
        ),
        "compose" => {
            let draft = serde_json::from_value(read_explanation_input(args)?).map_err(|error| {
                Error::explanation_input("invalid host-authored article draft", error)
            })?;
            let realization = match subject {
                volicord_projections::ExplanationSubject::Work(_)
                | volicord_projections::ExplanationSubject::WorkName(_)
                | volicord_projections::ExplanationSubject::WorkSummary(_) => {
                    operations.compose_subject_explanation(project, subject, draft)?
                }
                volicord_projections::ExplanationSubject::Decision(decision) => {
                    operations.compose_decision_explanation(project, decision, draft)?
                }
                _ => return Err(Error::new("Work or Decision subject required")),
            };
            Ok(
                json!({"operation":format!("{kind}_explanation_compose"), "realization":realization}),
            )
        }
        "prepare" => {
            let plan =
                operations.prepare_explanation(project, subject, required(args, "language")?)?;
            let inventory = match subject {
                volicord_projections::ExplanationSubject::Work(_)
                | volicord_projections::ExplanationSubject::WorkName(_)
                | volicord_projections::ExplanationSubject::WorkSummary(_) => {
                    operations.explanation_source_discovery(&plan)
                }
                volicord_projections::ExplanationSubject::Repository(analysis) => json!({
                    "scope":"exact_repository_analysis",
                    "analysis_snapshot_id":analysis.to_string(),
                    "body_authority":"not_granted",
                    "observation_entrypoint":"repository source observe",
                    "read_entrypoint":"repository source read",
                    "analysis_entrypoint":"repository explain evidence",
                    "investigation":"Inspect exact analysis evidence and repository entry points; independently investigate material responsibilities and distinct flows through explicit Source observation/read before authoring. Inventory counts are not explained topic coverage; follow plan.instructions."
                }),
                volicord_projections::ExplanationSubject::Decision(_) => {
                    json!({"scope":"recorded_decision_only","body_authority":"not_granted"})
                }
            };
            Ok(json!({"operation":"explanation_prepare", "plan":plan,"source_inventory":inventory}))
        }
        "record" => {
            let bytes = read_input_bytes(
                required_path(args, "input")?,
                "generated response",
                |length| {
                    format!("explanation input file exceeds {} UTF-8 bytes (read at least {}); remove formatting whitespace and retry; if compact JSON still exceeds the limit, preserve the complete explanation and grounding and seek Product support; compact realization limit remains {} bytes",
                    volicord_projections::EXPLANATION_INPUT_BYTE_LIMIT, length, volicord_projections::EXPLANATION_BYTE_LIMIT)
                },
            )?;
            let header: Value = serde_json::from_slice(&bytes)
                .map_err(|e| Error::with_source("invalid generated response JSON", e))?;
            if header["format_kind"] != volicord_projections::EXPLANATION_KIND
                || header["format_version"] != volicord_projections::EXPLANATION_VERSION
            {
                return Err(Error::new(
                    "unsupported explanation format; regenerate from current preparation",
                ));
            }
            let response = serde_json::from_value(header).map_err(|error| {
                Error::explanation_input("invalid explanation realization", error)
            })?;
            Ok({
                let retained = operations.record_explanation_for_production(
                    project,
                    subject,
                    required(args, "language")?,
                    response,
                    args.get_one::<String>("production-id").map(String::as_str),
                )?;
                json!({"operation":"explanation_record","publication_id":retained.publication_id,"explanation":retained})
            })
        }
        "delete" => Ok(
            json!({"operation":"explanation_delete", "deleted":operations.delete_explanations(project,subject)?}),
        ),
        _ => Err(Error::new("unsupported explanation action")),
    }
}

fn dispatch_document(
    operations: &LocalOperations,
    selection: &ProjectSelection,
    matches: &ArgMatches,
) -> Result<Value, Error> {
    let (action, args) = matches
        .subcommand()
        .ok_or_else(|| Error::new("a document action is required"))?;
    let kind = document_kind(required(args, "kind")?)?;
    let format = output_format(required(args, "format")?)?;
    let with_audit = action == "export" && args.get_flag("with-audit");
    if with_audit && format != OutputFormat::Markdown {
        return Err(usage("--with-audit requires Markdown output"));
    }
    let project = resolve_project(operations, selection)?;
    let destination = if action == "export" {
        Some(absolute_path(required_path(args, "output")?)?)
    } else {
        None
    };
    let fixed_locale = if matches
        .get_one::<String>("locale")
        .is_some_and(|value| value == "ko")
    {
        FixedLocale::Korean
    } else {
        FixedLocale::English
    };
    documents(
        operations,
        project,
        DocumentDelivery {
            kind,
            format,
            destination,
            language: required(args, "language")?.into(),
            fixed_locale,
            with_audit,
        },
    )
}

fn dispatch_context(
    operations: &LocalOperations,
    selection: &ProjectSelection,
    matches: &ArgMatches,
) -> Result<Value, Error> {
    let (action, args) = matches
        .subcommand()
        .ok_or_else(|| Error::new("a context action is required"))?;
    portable(operations, selection, action, args)
}

fn dispatch_privacy(
    operations: &LocalOperations,
    selection: &ProjectSelection,
    matches: &ArgMatches,
) -> Result<Value, Error> {
    let (action, args) = matches
        .subcommand()
        .ok_or_else(|| Error::new("a privacy action is required"))?;
    let project = resolve_project(operations, selection)?;
    if action == "annotations" {
        let (action, args) = args
            .subcommand()
            .ok_or_else(|| Error::new("annotation action required"))?;
        let ids = many(args, "id")
            .iter()
            .map(|id| crate::parse_managed_id(id))
            .collect::<Result<Vec<_>, _>>()?;
        let request_provider_deletion = args.get_flag("request_provider_deletion");
        return match action {
            "plan" => operations
                .annotation_deletion_plan(project, &ids, request_provider_deletion)
                .map(|plan| json!({"operation":"annotation_deletion_plan","plan":plan})),
            "delete" => operations
                .delete_semantic_annotations(crate::AnnotationDeletionRequest {
                    project_id: project,
                    ids,
                    request_provider_deletion,
                    expected_fingerprint: required(args, "expected_fingerprint")?.into(),
                    basis: required(args, "basis")?.into(),
                })
                .map(|result| json!({"operation":"annotation_deletion","result":result})),
            _ => Err(Error::new("unsupported annotation action")),
        };
    }
    if action == "cleanup" {
        let result = operations.cleanup_expired(
            project,
            usize::from(
                *args
                    .get_one::<u16>("limit")
                    .ok_or_else(|| Error::new("cleanup limit required"))?,
            ),
        )?;
        return Ok(json!({"operation":"expiry_cleanup","result":result}));
    }
    if action == "collection" {
        let (action, scope) = args
            .subcommand()
            .ok_or_else(|| Error::new("collection action required"))?;
        let policies = if action == "inspect" {
            operations.collection_policies(project)?
        } else {
            vec![operations.set_collection_opt_out(
                volicord_inquiry::CollectionOptOutScope {
                    project_id: project,
                    session: scope.get_one::<String>("session").cloned(),
                    source_operation: scope.get_one::<String>("source_operation").cloned(),
                    candidate_kind: scope
                        .get_one::<String>("kind")
                        .map(|kind| crate::parse_collection_kind(kind))
                        .transpose()?,
                },
                action == "disable",
                required(scope, "basis")?,
            )?]
        };
        return Ok(json!({"operation":"candidate_collection", "action":action,
            "policies":policies.into_iter().map(crate::collection_policy_json).collect::<Vec<_>>()}));
    }
    privacy(operations, project, action, args)
}

fn dispatch_doctor(
    operations: &LocalOperations,
    selection: &ProjectSelection,
    matches: &ArgMatches,
) -> Result<Value, Error> {
    let (action, args) = matches
        .subcommand()
        .ok_or_else(|| Error::new("a doctor action is required"))?;
    match action {
        "check" => health(operations, resolve_project_optional(operations, selection)?),
        "repair" => {
            let project = resolve_project(operations, selection)?;
            if let Some(operation) = args.get_one::<String>("forgetting") {
                forgetting_json(operations.repair_forgetting(project, operation_id(operation)?)?)
            } else {
                repair_json(
                    "repair",
                    operations.repair(project, "derived-analysis", many(args, "exclude"))?,
                )
            }
        }
        "reindex" => repair_json(
            "reindex",
            operations.reindex(
                resolve_project(operations, selection)?,
                many(args, "exclude"),
            )?,
        ),
        _ => Err(Error::new("unsupported doctor action")),
    }
}

fn dispatch_advanced(
    operations: &LocalOperations,
    selection: &ProjectSelection,
    matches: &ArgMatches,
) -> Result<Value, Error> {
    let (group, args) = matches
        .subcommand()
        .ok_or_else(|| Error::new("an advanced action is required"))?;
    let project = resolve_project(operations, selection)?;
    match group {
        "records" => dispatch_records(operations, project, args),
        "candidates" => candidates(operations, project),
        "checkpoint" => checkpoint(operations, project, args),
        "guarded" => dispatch_guarded(operations, project, args),
        "first-publication-evidence" if args.get_flag("index") => {
            operations.first_publication_index(project)
        }
        "first-publication-evidence" => {
            let input = read_bounded_input(required_path(args, "input")?)?;
            let requests = serde_json::from_value(input)
                .map_err(|_| Error::new("invalid first publication evidence input"))?;
            operations.first_publication_evidence(project, requests)
        }
        _ => Err(Error::new("unsupported advanced action")),
    }
}

fn dispatch_records(
    operations: &LocalOperations,
    project: ProjectId,
    matches: &ArgMatches,
) -> Result<Value, Error> {
    let (action, args) = matches
        .subcommand()
        .ok_or_else(|| Error::new("a record action is required"))?;
    canonical(operations, project, action, args)
}

fn dispatch_guarded(
    operations: &LocalOperations,
    project: ProjectId,
    matches: &ArgMatches,
) -> Result<Value, Error> {
    let (action, args) = matches
        .subcommand()
        .ok_or_else(|| Error::new("a Guarded action is required"))?;
    guarded(operations, project, action, args)
}

fn repository_path(selection: &ProjectSelection) -> Result<PathBuf, Error> {
    match &selection.repository {
        Some(path) => Ok(path.clone()),
        None => env::current_dir().map_err(|error| {
            Error::with_source("cannot determine the current repository path", error)
        }),
    }
}

fn resolve_project(
    operations: &LocalOperations,
    selection: &ProjectSelection,
) -> Result<ProjectId, Error> {
    if let Some(project) = selection.explicit {
        return Ok(project);
    }
    let repository = repository_path(selection)?;
    match operations.resolve_project(&repository)? {
        crate::ProjectResolution::Found { project, .. } => Ok(project.id),
        crate::ProjectResolution::NotFound {
            canonical_repository_path,
        } => {
            let path = canonical_repository_path.display();
            Err(Error::new(match selection.locale {
                CliLocale::English => format!(
                    "no Project is bound to {path}; run 'volicord init' for a new Project, or 'volicord --project PROJECT_ID bind' to connect an existing Project. Run the command in that repository or pass the same --repository option."
                ),
                CliLocale::Korean => format!(
                    "{path}에 연결된 프로젝트가 없습니다. 새 프로젝트를 만들려면 'volicord init'을, 기존 프로젝트를 연결하려면 'volicord --project PROJECT_ID bind'를 실행하세요. 해당 저장소에서 실행하거나 같은 --repository 옵션을 지정하세요."
                ),
            }))
        }
    }
}

fn resolve_project_optional(
    operations: &LocalOperations,
    selection: &ProjectSelection,
) -> Result<Option<ProjectId>, Error> {
    if selection.explicit.is_some() {
        return Ok(selection.explicit);
    }
    match operations.resolve_project(&repository_path(selection)?)? {
        crate::ProjectResolution::Found { project, .. } => Ok(Some(project.id)),
        crate::ProjectResolution::NotFound { .. } => Ok(None),
    }
}

fn status(
    operations: &LocalOperations,
    project: ProjectId,
    language: &str,
    locale: FixedLocale,
) -> Result<Value, Error> {
    let projection = operations.project_projection(project)?;
    let understanding = build_project_understanding(&projection, UnderstandingBound::default());
    let work_json =
        |w: &volicord_projections::UnderstandingWork| crate::work_reading_json(w, language, locale);
    let decision_json = |d: &volicord_projections::UnderstandingDecision| {
        crate::decision_reading_json(&d.decision, language, locale)
    };
    Ok(json!({
        "operation":"project_status",
        "repository_explanation":volicord_projections::explanation_answers(&projection.repository_explanations,language,locale),
        "candidate_inspection":crate::work_learning_inspection_json(&projection),
        "repository_analysis":understanding.repository_analysis,
        "project_id":understanding.project_id.to_string(),
        "project_name":understanding.project_name,
        "health":debug_name(understanding.health),
        "canonical_revision":understanding.canonical_revision,
        "project_purpose":understanding.project_purpose.into_iter().map(|item| json!({"statement":item.statement,"source_ids":item.source_basis.into_iter().map(|id| id.to_string()).collect::<Vec<_>>() })).collect::<Vec<_>>(),
        "selection":work_selection_json(understanding.selection),
        "selected_work":understanding.selected_work.as_ref().map(work_json),
        "work_category_counts": {
            "current":section_count_json(&understanding.work_overview.current),
            "completed":section_count_json(&understanding.work_overview.completed),
            "remaining":section_count_json(&understanding.work_overview.remaining),
            "next_steps":section_count_json(&understanding.work_overview.next_steps)
        },
        "current_work":understanding.current_work.iter().map(work_json).collect::<Vec<_>>(),
        "completed_work":understanding.completed_work.iter().map(work_json).collect::<Vec<_>>(),
        "remaining_work":understanding.remaining_work.iter().map(work_json).collect::<Vec<_>>(),
        "work_history":understanding.work_history.iter().map(work_json).collect::<Vec<_>>(),
        "unresolved_work_grouping":understanding.unresolved_work_grouping.iter().map(|gap| json!({"record_kind":gap.record_kind,"identity":gap.identity,"reason":gap.reason})).collect::<Vec<_>>(),
        "next_steps":understanding.work_overview.next_steps.items.iter().map(work_json).collect::<Vec<_>>(),
        "active_decisions":understanding.active_decisions.iter().map(decision_json).collect::<Vec<_>>(),
        "selected_work_decisions":understanding.selected_work_decisions.iter().map(decision_json).collect::<Vec<_>>(),
        "open_questions":understanding.open_questions.into_iter().map(|item| json!({"identity":item.question_id.to_string(),"revision":item.revision,"prompt":item.prompt,"on_frontier":item.on_current_frontier})).collect::<Vec<_>>(),
        "risks_assumptions_and_limits":understanding.risks_assumptions_and_limits.into_iter().map(|item| item.statement).chain(understanding.known_limits).collect::<Vec<_>>(),
        "architecture": {"components":understanding.architecture.components.len(),"relationships":understanding.architecture.relationships.len(),"gaps":understanding.architecture.gaps.into_iter().map(|gap| gap.reason).collect::<Vec<_>>()},
        "evidence": {"sources":understanding.evidence.sources.len(),"snapshots":understanding.evidence.snapshots.len(),"issues":understanding.evidence.issues.into_iter().map(|issue| issue.reason).collect::<Vec<_>>()},
        "omissions":understanding.omissions.into_iter().map(|item| json!({"section":item.section,"count":item.omitted_count})).collect::<Vec<_>>()
    }))
}

fn section_count_json(section: &volicord_projections::WorkSection) -> Value {
    json!({"complete":section.complete,"total":section.complete.then_some(section.total),
        "displayed":section.items.len(),"omitted":section.complete.then_some(section.omitted)})
}

fn decisions(
    operations: &LocalOperations,
    project: ProjectId,
    language: &str,
    locale: FixedLocale,
) -> Result<Value, Error> {
    let brief = operations.recall(project)?;
    Ok(
        json!({"operation":"decisions","project_id":project.to_string(),"project_name":brief.project_name,
        "decisions":brief.decisions.iter().map(|d|crate::decision_reading_json(d,language,locale)).collect::<Vec<_>>(),"omissions":brief.omitted_count}),
    )
}

fn dispatch_viewer(
    runtime: &RuntimeLayout,
    operations: &LocalOperations,
    selection: &ProjectSelection,
    matches: &ArgMatches,
) -> Result<Option<Value>, Error> {
    let (action, args) = matches
        .subcommand()
        .ok_or_else(|| Error::new("a Viewer action is required"))?;
    let executable = viewer_executable()?;
    if action == "locate" {
        return Ok(Some(json!({"operation":"viewer_locate","path":executable})));
    }
    let project = resolve_project(operations, selection)?;
    if !executable.is_file() {
        return Err(Error::new(format!(
            "Viewer executable was not found at {}; install volicord-viewer beside volicord or run 'volicord viewer locate'",
            executable.display()
        )));
    }
    let mut command = ProcessCommand::new(&executable);
    command
        .arg("--runtime")
        .arg(runtime.root())
        .arg("--project")
        .arg(project.to_string())
        .arg("--locale")
        .arg(
            matches
                .get_one::<String>("locale")
                .map(String::as_str)
                .unwrap_or("en"),
        )
        .arg("--language")
        .arg(required(args, "language")?);
    if action == "open" {
        command.arg("--view").arg(required(args, "view")?);
        if let Some(bind) = args.get_one::<String>("bind") {
            command.arg("--bind").arg(bind);
        }
    } else if action == "export" {
        command
            .arg("--snapshot")
            .arg(required_path(args, "output")?);
    } else {
        return Err(Error::new("unsupported Viewer action"));
    }
    let status = command
        .status()
        .map_err(|error| Error::with_source("cannot start the Viewer", error))?;
    if !status.success() {
        return Err(Error::new(format!("Viewer exited with {status}")));
    }
    Ok(Some(
        json!({"operation":format!("viewer_{action}"),"project_id":project.to_string(),"executable":executable,"outcome":"completed"}),
    ))
}

fn viewer_executable() -> Result<PathBuf, Error> {
    let executable = env::current_exe()
        .map_err(|error| Error::with_source("cannot locate the volicord executable", error))?;
    Ok(executable
        .parent()
        .ok_or_else(|| Error::new("the volicord executable has no parent directory"))?
        .join("volicord-viewer"))
}

fn render(value: &Value, mode: OutputMode, stdout: &mut dyn Write) -> Result<(), Error> {
    if mode.json {
        serde_json::to_writer_pretty(&mut *stdout, value)
            .map_err(|error| Error::with_source("cannot render CLI result", error))?;
        writeln!(stdout).map_err(|error| Error::with_source("cannot write CLI result", error))?;
        return Ok(());
    }
    if value.get("operation").and_then(Value::as_str) == Some("document_preview") {
        if let Some(content) = value.get("content").and_then(Value::as_str) {
            write!(stdout, "{content}")
                .map_err(|error| Error::with_source("cannot write document preview", error))?;
            if !content.ends_with('\n') {
                writeln!(stdout)
                    .map_err(|error| Error::with_source("cannot write document preview", error))?;
            }
            return Ok(());
        }
    }
    let operation = value
        .get("operation")
        .and_then(Value::as_str)
        .unwrap_or("result");
    writeln!(stdout, "{}", operation_title(operation, mode.locale))
        .map_err(|error| Error::with_source("cannot write CLI result", error))?;
    if matches!(operation, "analyze" | "analysis_rebuild") {
        return render_analysis_summary(value, mode.locale, stdout);
    }
    if operation == "work_verification_read" {
        return render_verification_report(stdout, &value["verification_report"], mode.locale);
    }
    if operation == "repository_explanation_read" {
        return render_repository_answer(stdout, &value["answers"], mode.locale);
    }
    // Explicit ordinary-reading fields; exact binding/audit stays in --json.
    // Question/result/state selection is owned by the shared answer projection.
    let reading_fields: Option<&[&str]> = match operation {
        "project_status" => Some(&[
            "repository_explanation",
            "project_name",
            "repository_analysis",
            "health",
            "project_purpose",
            "work_category_counts",
            "selected_work",
            "current_work",
            "completed_work",
            "remaining_work",
            "work_history",
            "unresolved_work_grouping",
            "next_steps",
            "active_decisions",
            "selected_work_decisions",
            "candidate_inspection",
            "open_questions",
            "risks_assumptions_and_limits",
            "architecture",
            "omissions",
        ]),
        "recall" => Some(&[
            "project_name",
            "project_purpose",
            "selected_work",
            "decisions",
            "open_questions",
            "risks_assumptions_and_limits",
            "declared_assumptions",
            "known_limits",
            "omissions",
            "omitted_count",
        ]),
        "decisions" => Some(&["project_name", "decisions", "omissions"]),
        _ => None,
    };
    if let Some(fields) = reading_fields {
        for key in fields {
            if let Some(field) = value.get(key) {
                if *key == "repository_explanation" {
                    render_repository_answer(stdout, field, mode.locale)?;
                    continue;
                }
                if [
                    "project_purpose",
                    "open_questions",
                    "risks_assumptions_and_limits",
                    "unresolved_work_grouping",
                    "omissions",
                ]
                .contains(key)
                {
                    // Active canonical quotation/prompt consumers, with exact
                    // identity and Source basis available in JSON inspection.
                    let values = field
                        .as_array()
                        .map(|values| {
                            values
                                .iter()
                                .map(|item| {
                                    item.get("statement")
                                        .or_else(|| item.get("prompt"))
                                        .or_else(|| item.get("expandable_basis"))
                                        .or_else(|| item.get("reason"))
                                        .unwrap_or(item)
                                        .clone()
                                })
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    render_field(stdout, key, &Value::Array(values), 0, mode.locale)?;
                } else {
                    render_field(stdout, key, field, 0, mode.locale)?;
                }
            }
        }
        write_line(
            stdout,
            match mode.locale {
                CliLocale::English => "Exact evidence and audit: use --json.",
                CliLocale::Korean => "정확한 근거와 감사 정보: --json으로 검사하세요.",
            },
        )?;
        return Ok(());
    }
    if let Some(object) = value.as_object() {
        for (key, field) in object {
            if key != "operation" {
                render_field(stdout, key, field, 0, mode.locale)?;
            }
        }
    }
    Ok(())
}

fn write_line(stdout: &mut dyn Write, args: impl std::fmt::Display) -> Result<(), Error> {
    stdout
        .write_fmt(format_args!("{args}"))
        .and_then(|()| stdout.write_all(b"\n"))
        .map_err(|error| Error::with_source("cannot write CLI result", error))
}

fn operation_title(operation: &str, locale: CliLocale) -> String {
    let english = match operation {
        "project_init" => "Project initialized",
        "project_bind" => "Project bound",
        "project_status" => "Project Understanding",
        "analyze" => "Repository analysis",
        "recall" => "Recall",
        "inquiry_frontier" => "Current Questions",
        "decisions" => "Decisions",
        "health" => "Volicord doctor",
        "privacy_status" => "Privacy and provider configuration",
        "viewer_locate" => "Viewer location",
        "codex_exclusions" => "Codex Git exclusions",
        _ => operation,
    };
    match locale {
        CliLocale::English => english.to_owned(),
        CliLocale::Korean => match operation {
            "project_init" => "프로젝트를 초기화했습니다".to_owned(),
            "project_bind" => "프로젝트를 연결했습니다".to_owned(),
            "project_status" => "프로젝트 이해".to_owned(),
            "analyze" => "저장소 분석".to_owned(),
            "recall" => "리콜".to_owned(),
            "inquiry_frontier" => "현재 질문".to_owned(),
            "decisions" => "결정".to_owned(),
            "health" => "Volicord 진단".to_owned(),
            "privacy_status" => "개인정보 및 제공자 설정".to_owned(),
            "viewer_locate" => "뷰어 위치".to_owned(),
            "codex_exclusions" => "Codex Git 제외 규칙".to_owned(),
            _ => english.to_owned(),
        },
    }
}

fn field_label(key: &str, locale: CliLocale) -> String {
    let english = key.replace('_', " ");
    if matches!(locale, CliLocale::English) {
        return english;
    }
    match key {
        "project_name" => "프로젝트 이름".into(),
        "unresolved_path_claims" => "미해결 경로 소유권".into(),
        "health" | "state" => "상태".into(),
        "goals" => "목표와 이유".into(),
        "current_work" => "현재 작업".into(),
        "completed_work" => "완료된 작업".into(),
        "remaining_work" => "남은 작업".into(),
        "next_steps" | "next_step" => "다음 단계".into(),
        "active_decisions" | "decisions" => "결정".into(),
        "open_questions" => "열린 질문".into(),
        "risks_assumptions_and_limits" => "위험, 가정 및 한계".into(),
        "architecture" => "아키텍처".into(),
        "evidence" => "근거".into(),
        "issues" => "문제".into(),
        "path" => "경로".into(),
        _ => english,
    }
}

fn required<'a>(matches: &'a ArgMatches, id: &str) -> Result<&'a str, Error> {
    matches
        .get_one::<String>(id)
        .map(String::as_str)
        .ok_or_else(|| Error::new(format!("missing required {id}")))
}

fn required_path<'a>(matches: &'a ArgMatches, id: &str) -> Result<&'a Path, Error> {
    matches
        .get_one::<PathBuf>(id)
        .map(PathBuf::as_path)
        .ok_or_else(|| Error::new(format!("missing required {id}")))
}

fn many(matches: &ArgMatches, id: &str) -> Vec<String> {
    matches
        .get_many::<String>(id)
        .map(|values| values.cloned().collect())
        .unwrap_or_default()
}

pub(crate) fn usage(detail: &str) -> Error {
    Error::new(format!("usage: {USAGE}\n{detail}"))
}

fn initialize_project(
    operations: &LocalOperations,
    name: String,
    repository: Option<&Path>,
) -> Result<Value, Error> {
    let value = operations.initialize_project(name, repository)?;
    Ok(json!({
        "operation": "project_init",
        "project_id": value.project.id.to_string(),
        "display_name": value.project.display_name,
        "revision": value.project.revision,
        "binding": value.binding.map(|binding| json!({"path": binding.binding.absolute_path, "revision": binding.binding.revision, "clone_identity": binding.clone_identity, "worktree_identity": binding.worktree_identity})),
    }))
}

fn bind_project(
    operations: &LocalOperations,
    project: ProjectId,
    revision: Option<u64>,
    path: &Path,
    locale: CliLocale,
) -> Result<Value, Error> {
    let value = operations.bind_project(project, revision, path).map_err(|error| {
        if error.canonical_cause().is_some_and(|cause| cause.kind() == volicord_context::ErrorKind::WrongProject) {
            let message = match locale {
                CliLocale::English => "This checkout is already bound to a different Project. Choose an unbound checkout to bind the selected Project.",
                CliLocale::Korean => "이 체크아웃은 이미 다른 프로젝트에 연결되어 있습니다. 선택한 프로젝트를 연결하려면 아직 연결되지 않은 체크아웃을 사용하세요.",
            };
            Error::with_source(message, error)
        } else {
            error
        }
    })?;
    Ok(
        json!({"operation":"project_bind", "project_id":project.to_string(), "path":value.binding.absolute_path, "revision":value.binding.revision, "clone_identity":value.clone_identity, "worktree_identity":value.worktree_identity}),
    )
}

fn health(operations: &LocalOperations, project: Option<ProjectId>) -> Result<Value, Error> {
    let report = operations.health(project);
    Ok(json!({
        "operation":"health", "state":debug_name(report.state), "runtime_root":report.runtime_root,
        "canonical_available":report.canonical_available, "candidate_available":report.candidate_available,
        "privacy_available":report.privacy_available, "guarded_available":report.guarded_available, "forgetting_available":report.forgetting_available, "repository_available":report.repository_available,
        "issues":report.issues.into_iter().map(|issue| json!({"kind":debug_name(issue.kind),"scope":issue.scope,"detail":issue.detail})).collect::<Vec<_>>()
    }))
}

fn analyze(
    operations: &LocalOperations,
    project: ProjectId,
    excludes: Vec<String>,
    summary: bool,
) -> Result<Value, Error> {
    let result = operations.analyze(project, excludes)?;
    let analysis = result
        .value
        .as_ref()
        .ok_or_else(|| Error::new("analysis ended without an inspectable result"))?;
    let summary = if summary {
        bounded_repository_analysis_json(&analysis.analysis)
    } else {
        complete_repository_analysis_json(&analysis.analysis)
    };
    let mut value = json!({
        "operation":"analyze", "operation_id":result.operation_id.to_string(), "state":debug_name(result.state),
        "duration_micros":result.duration_micros, "repository_snapshot":analysis.repository.identity.to_string(), "analysis_snapshot":analysis.analysis.identity.to_string(),
        "stored_at":analysis.stored_at, "completed_scopes":result.partial.completed_scopes, "partial_scopes":result.partial.partial_scopes,
        "failed_scopes":result.partial.failed_scopes, "omitted_scopes":result.partial.omitted_scopes,
        "capability_reports":summary["capability_reports"], "diagnostics":summary["diagnostics"],
        "diagnostics_omitted_count":summary["diagnostics_omitted_count"], "diagnostic":result.diagnostic
        ,"repository_scope":result.requested_scope,
        "human_summary":crate::model::human_repository_analysis_summary(&analysis.analysis)
    });
    if let Some(diagnostic) = &analysis.storage_maintenance_diagnostic {
        value["storage_maintenance_diagnostic"] = json!(diagnostic);
    }
    Ok(value)
}

fn repair_json(operation: &str, result: crate::RepairOutcome) -> Result<Value, Error> {
    let analysis =
        result.operation.value.as_ref().ok_or_else(|| {
            Error::new("derived reconstruction ended without an inspectable result")
        })?;
    let summary = bounded_repository_analysis_json(&analysis.analysis);
    let mut value = json!({
        "operation":operation,
        "operation_id":result.operation.operation_id.to_string(),
        "state":debug_name(result.operation.state),
        "kind":debug_name(result.kind),
        "scope":result.affected_scope,
        "diagnosis":result.diagnosis,
        "discarded_entries":result.discarded_entries,
        "analysis_snapshot":analysis.analysis.identity.to_string(),
        "stored_at":analysis.stored_at,
        "completed_scopes":result.operation.partial.completed_scopes,
        "partial_scopes":result.operation.partial.partial_scopes,
        "failed_scopes":result.operation.partial.failed_scopes,
        "omitted_scopes":result.operation.partial.omitted_scopes,
        "capability_reports":summary["capability_reports"],
        "diagnostics":summary["diagnostics"],
        "diagnostics_omitted_count":summary["diagnostics_omitted_count"],
        "diagnostic":result.operation.diagnostic,
    });
    if let Some(diagnostic) = &analysis.storage_maintenance_diagnostic {
        value["storage_maintenance_diagnostic"] = json!(diagnostic);
    }
    Ok(value)
}

fn portable(
    operations: &LocalOperations,
    selection: &ProjectSelection,
    action: &str,
    args: &ArgMatches,
) -> Result<Value, Error> {
    match action {
        "export" => {
            let project = resolve_project(operations, selection)?;
            let destination = absolute_path(required_path(args, "output")?)?;
            let result = operations
                .export_bundle(project, &destination)
                .map_err(|error| match error.canonical_cause() {
                    Some(cause) if cause.kind() == volicord_context::ErrorKind::RepairRequired => {
                        Error::with_source(cause.to_string(), error)
                    }
                    _ => error,
                })?;
            Ok(
                json!({"operation":"portable_export","project_id":result.project_id.to_string(),"path":result.path,"checksum":result.checksum,"history_basis":result.history_basis,"bytes_written":result.bytes_written}),
            )
        }
        "import" => {
            let source = absolute_path(required_path(args, "input")?)?;
            let result = operations.import_bundle(&source).map_err(|error| {
                match error.canonical_cause() {
                    Some(cause) if cause.is_divergent_bundle_import() => Error::with_source(
                        format!(
                            "{cause}. Run 'volicord context compare --input BUNDLE' to inspect the differences. \
                             Supply '--base BASE' if you have the common base. \
                             Use 'volicord context merge --input BUNDLE' for conflict-free differences."
                        ),
                        error,
                    ),
                    _ => error,
                }
            })?;
            Ok(
                json!({"operation":"portable_import","project_id":result.project_id.to_string(),"checksum":result.checksum,"history_basis":result.history_basis,"status":debug_name(result.status)}),
            )
        }
        "compare" => {
            let incoming = absolute_path(required_path(args, "input")?)?;
            let base = args
                .get_one::<PathBuf>("base")
                .map(|path| absolute_path(path))
                .transpose()?;
            let comparison = operations.compare_portable_bundle(base.as_deref(), &incoming)?;
            Ok(portable_comparison_json(&comparison))
        }
        "merge" => {
            let incoming = absolute_path(required_path(args, "input")?)?;
            let base = args
                .get_one::<PathBuf>("base")
                .map(|path| absolute_path(path))
                .transpose()?;
            let result = operations.merge_portable_bundle(base.as_deref(), &incoming, None)?;
            Ok(portable_merge_json("portable_merge", result))
        }
        "resolve" => {
            let incoming = absolute_path(required_path(args, "input")?)?;
            let conflict_set_identity = required(args, "conflict_set")?.to_owned();
            let conflict_revision = number(required(args, "revision")?)?;
            let user_turn_source_id = source_id(required(args, "source")?)?;
            let mode_name = required(args, "mode")?;
            let base = args
                .get_one::<PathBuf>("base")
                .map(|path| absolute_path(path))
                .transpose()?;
            let mode = match mode_name {
                "choose-local" => MergeResolutionMode::ChooseLocal,
                "choose-incoming" => MergeResolutionMode::ChooseIncoming,
                "context-branch" => MergeResolutionMode::ContextBranch,
                "explicit-merged" => {
                    let Some(bundle) = args.get_one::<PathBuf>("merged_bundle") else {
                        return Err(usage(
                            "portable resolve explicit-merged requires --merged-bundle ABSOLUTE_PATH",
                        ));
                    };
                    MergeResolutionMode::ExplicitMerged { bundle_path: absolute_path(bundle)? }
                }
                _ => {
                    return Err(usage(
                        "portable resolution mode must be choose-local, choose-incoming, explicit-merged, or context-branch",
                    ))
                }
            };
            if mode_name != "explicit-merged" && args.get_one::<PathBuf>("merged_bundle").is_some()
            {
                return Err(usage("unexpected portable arguments"));
            }
            let result = operations.merge_portable_bundle(
                base.as_deref(),
                &incoming,
                Some(MergeResolution {
                    conflict_set_identity,
                    conflict_revision,
                    user_turn_source_id,
                    mode,
                }),
            )?;
            Ok(portable_merge_json("portable_resolve", result))
        }
        _ => Err(usage(
            "portable requires export, import, compare, merge, or resolve",
        )),
    }
}

fn portable_comparison_json(comparison: &BundleComparison) -> Value {
    json!({
        "operation":"portable_compare",
        "project_id":comparison.project_id.to_string(),
        "conflict_set_identity":comparison.conflict_set_identity,
        "conflict_revision":comparison.conflict_revision,
        "requires_user_resolution":comparison.requires_user_resolution(),
        "already_present":comparison.already_present,
        "common_base":comparison.common_base.as_ref().map(bundle_basis_json),
        "local":bundle_basis_json(&comparison.local),
        "incoming":bundle_basis_json(&comparison.incoming),
        "conflicts":comparison.conflicts.iter().map(|conflict| json!({
            "conflict_identity":conflict.conflict_identity,
            "class":portable_conflict_class(conflict.class),
            "affected_identities":conflict.affected_identities,
            "base_basis":conflict.base_basis,
            "local_basis":conflict.local_basis,
            "incoming_basis":conflict.incoming_basis,
            "sources":conflict.sources.iter().map(|source| json!({
                "source_identity":source.source_identity,
                "base":source.base.map(debug_name),
                "local":source.local.map(debug_name),
                "incoming":source.incoming.map(debug_name),
            })).collect::<Vec<_>>(),
            "consequence":conflict.consequence,
            "uncertainty":conflict.uncertainty,
            "automatic_resolution_allowed":conflict.automatic_resolution_allowed,
            "user_judgment_reason":conflict.user_judgment_reason,
        })).collect::<Vec<_>>(),
    })
}

fn bundle_basis_json(basis: &volicord_context::BundleBasis) -> Value {
    json!({
        "checksum":basis.checksum,
        "history_basis":basis.history_basis,
        "common_base_basis":basis.common_base_basis,
    })
}

fn portable_merge_json(
    operation: &str,
    result: volicord_context::OperationResult<volicord_context::BundleMerge>,
) -> Value {
    let value = result.value;
    json!({
        "operation":operation,
        "project_id":value.project_id.to_string(),
        "conflict_set_identity":value.conflict_set_identity,
        "conflict_revision":value.conflict_revision,
        "common_base_basis":value.common_base_basis,
        "local_history_basis":value.local_history_basis,
        "incoming_history_basis":value.incoming_history_basis,
        "result_history_basis":value.result_history_basis,
        "status":portable_merge_status(value.status),
        "resolution_source_id":value.resolution_source_id.map(|source| source.to_string()),
        "affected_identities":value.affected_identities,
        "branch_history_basis":value.branch_history_basis,
        "replayed":result.replayed,
    })
}

const fn portable_conflict_class(class: BundleConflictClass) -> &'static str {
    match class {
        BundleConflictClass::IndependentAdditions => "independent_additions",
        BundleConflictClass::SameRecordRevision => "same_record_revision",
        BundleConflictClass::SemanticDecisionConflict => "semantic_decision_conflict",
        BundleConflictClass::DeleteModifyConflict => "delete_modify_conflict",
        BundleConflictClass::SourceBindingConflict => "source_binding_conflict",
        BundleConflictClass::CommonBaseUnavailable => "common_base_unavailable",
    }
}

const fn portable_merge_status(status: BundleMergeStatus) -> &'static str {
    match status {
        BundleMergeStatus::AlreadyPresent => "already_present",
        BundleMergeStatus::MergedAutomatically => "merged_automatically",
        BundleMergeStatus::Resolved => "resolved",
        BundleMergeStatus::Branched => "branched",
        BundleMergeStatus::Unresolved => "unresolved",
    }
}

fn canonical(
    operations: &LocalOperations,
    project: ProjectId,
    action: &str,
    args: &ArgMatches,
) -> Result<Value, Error> {
    match action {
        "list" => {
            let projection = record_inspection_projection(operations, project)?;
            Ok(
                json!({"operation":"canonical_inspect","project_id":project.to_string(),"health":debug_name(projection.health),"code_graph":"not_requested","records":projection.canonical_inspection.into_iter().map(|item| json!({"kind":debug_name(item.kind),"identity":item.identity,"revision":item.revision,"lifecycle_state":item.lifecycle_state,"statement_role":item.statement_role,"summary":item.summary,"source_basis":item.source_basis.into_iter().map(|id| id.to_string()).collect::<Vec<_>>()})).collect::<Vec<_>>(),"issues":projection.issues.into_iter().map(|issue| json!({"kind":debug_name(issue.kind),"scope":issue.affected_scope,"reason":issue.reason})).collect::<Vec<_>>() }),
            )
        }
        "source" => {
            let result = operations.record_user_source(
                project,
                required(args, "host")?.to_owned(),
                required(args, "session")?.to_owned(),
                required(args, "text")?.to_owned(),
            )?;
            mutation_json("canonical_user_source", result)
        }
        "correct-context" => {
            let item = ContextItemId::from_bytes(parse_identity(required(args, "identity")?)?);
            let revision = number(required(args, "revision")?)?;
            let source = source_id(required(args, "source")?)?;
            let text = required(args, "text")?.to_owned();
            mutation_json(
                "correct_context",
                operations.correct_context_item(
                    project,
                    item,
                    ContextItemCorrectionDraft {
                        expected_revision: revision,
                        corrected_statement: text,
                        kind: CorrectionKind::Expression,
                        user_authorization_source_id: source,
                    },
                )?,
            )
        }
        "correct-decision" => {
            let decision = DecisionId::from_bytes(parse_identity(required(args, "identity")?)?);
            let revision = number(required(args, "revision")?)?;
            let source = source_id(required(args, "source")?)?;
            let rationale = required(args, "text")?.to_owned();
            mutation_json(
                "correct_decision",
                operations.correct_decision(
                    project,
                    decision,
                    DecisionCorrectionDraft {
                        expected_revision: revision,
                        corrected_user_rationale: Some(rationale),
                        kind: CorrectionKind::Expression,
                        user_authorization_source_id: source,
                    },
                )?,
            )
        }
        "supersede-decision" => {
            let previous =
                DecisionId::from_bytes(parse_identity(required(args, "identity")?)?);
            let source = source_id(required(args, "source")?)?;
            let alternative = required(args, "alternative")?.to_owned();
            let rationale = args.get_one::<String>("rationale").cloned();
            mutation_json(
                "supersede_decision",
                operations.supersede_decision_choice(
                    project,
                    previous,
                    source,
                    alternative,
                    rationale,
                )?,
            )
        }
        "forget" => {
            let kind = required(args, "kind")?;
            let identity = parse_identity(required(args, "identity")?)?;
            let authorization = source_id(required(args, "source")?)?;
            let record = match kind {
                "source" => CanonicalRecordId::Source(SourceId::from_bytes(identity)),
                "question" => CanonicalRecordId::Question(volicord_context::QuestionId::from_bytes(identity)),
                "decision" => CanonicalRecordId::Decision(DecisionId::from_bytes(identity)),
                "context_item" => CanonicalRecordId::ContextItem(ContextItemId::from_bytes(identity)),
                "checkpoint" => CanonicalRecordId::Checkpoint(volicord_context::CheckpointId::from_bytes(identity)),
                _ => return Err(usage("forgettable kind must be source, question, decision, context_item, or checkpoint")),
            };
            forgetting_json(operations.forget_record(project, record, authorization)?)
        }
        _ => Err(usage(
            "canonical requires inspect, user-source, correct-context, correct-decision, supersede-decision, or forget",
        )),
    }
}

fn candidates(operations: &LocalOperations, project: ProjectId) -> Result<Value, Error> {
    let projection = record_inspection_projection(operations, project)?;
    Ok(
        json!({"operation":"candidate_inspection","project_id":project.to_string(),"health":debug_name(projection.health),"code_graph":"not_requested","candidates":projection.candidate_inspection.into_iter().map(|candidate| json!({"identity":candidate.candidate_id.to_string(),"exists":candidate.exists,"health":debug_name(candidate.health),"revision":candidate.revision,"kind":candidate.kind.map(debug_name),"summary":candidate.bounded_summary,"content_cleaned":candidate.content_cleaned,"promotion_disposition":candidate.promotion_disposition.map(debug_name)})).collect::<Vec<_>>() }),
    )
}

fn record_inspection_projection(
    operations: &LocalOperations,
    project: ProjectId,
) -> Result<volicord_projections::ProjectProjection, Error> {
    // These commands consume records, not code-map geometry. Keep the same
    // canonical selection, Candidate admission and analysis metadata/freshness;
    // graph integrity remains an explicit doctor/code-consumer responsibility.
    operations
        .project_projection_read_profiled(
            project,
            volicord_projections::WorkSelector::LatestWork,
            volicord_projections::ProjectionDetail::default(),
            volicord_projections::ProjectionReadRequirements {
                code: false,
                inspection: true,
            },
        )
        .map(|(projection, _)| projection)
}

fn privacy(
    operations: &LocalOperations,
    project: ProjectId,
    action: &str,
    args: &ArgMatches,
) -> Result<Value, Error> {
    match action {
        "status" => {
            let status = operations.privacy_status(project)?;
            Ok(
                json!({"operation":"privacy_status","project_id":project.to_string(),"configuration_state":debug_name(status.configuration_state),"policy_revision":status.current_opt_in.as_ref().map(|value| value.revision),"policy_state":status.current_opt_in.as_ref().map(|value| debug_name(value.state)),"provider":status.current_opt_in.as_ref().map(|value| value.policy.provider.clone()),"model":status.current_opt_in.as_ref().map(|value| value.policy.model.clone()),"purpose":status.current_opt_in.as_ref().map(|value| value.policy.purpose.clone()),"requested_capability":status.current_opt_in.as_ref().map(|value| value.policy.requested_capability.clone()),"allowed_source_scopes":status.current_opt_in.as_ref().map(|value| value.policy.allowed_source_scopes.clone()),"exclusions":status.current_opt_in.as_ref().map(|value| json!({"path_prefixes":value.policy.exclusions.path_prefixes,"file_classes":value.policy.exclusions.file_classes.iter().map(|class| debug_name(*class)).collect::<Vec<_>>(),"basis":value.policy.exclusions.basis})),"filtering":status.current_opt_in.as_ref().map(|value| json!({"enabled":value.policy.filtering.enabled,"known_limits":value.policy.filtering.known_limits})),"provider_retention":status.current_opt_in.as_ref().map(|value| json!({"expectation":value.policy.retention.provider_expectation,"known_limits":value.policy.retention.provider_known_limits,"local_basis":value.policy.retention.local_basis})),"request_count":status.requests.len(),"requests":status.requests.iter().map(|request| json!({"request_id":request.id.to_string(),"provider":request.provider,"model":request.model,"purpose":request.purpose,"repository_snapshot":request.repository_snapshot.to_string(),"analysis_snapshot":request.analysis_snapshot.to_string(),"outcome":request.outcome,"diagnostic":request.diagnostic,"manifest":request.manifest.iter().map(|entry| json!({"source_id":entry.source.identity().to_string(),"locator":entry.locator,"scope_outcome":debug_name(entry.scope_outcome),"filter_outcome":debug_name(entry.filter_outcome),"transmission_outcome":entry.transmission_outcome,"transmitted_bytes":entry.transmitted_bytes})).collect::<Vec<_>>()})).collect::<Vec<_>>(),"managed_derived_count":status.managed_derived.len(),"managed_records":status.managed_derived.iter().map(crate::managed_lifecycle_json).collect::<Vec<_>>()}),
            )
        }
        "enable" => {
            let provider = required(args, "provider")?.to_owned();
            let model = required(args, "model")?.to_owned();
            let source = source_id(required(args, "source")?)?;
            let scopes = many(args, "scope");
            if scopes.is_empty() {
                return Err(usage(
                    "privacy enable requires at least one explicit source scope",
                ));
            }
            let codex_provider = provider == crate::CODEX_CLI_PROVIDER;
            let policy = ProviderOptInPolicy {
                project_id: project,
                provider,
                model,
                purpose: "background semantic analysis".into(),
                requested_capability: "semantic".into(),
                allowed_source_scopes: scopes,
                exclusions: SourceExclusionPolicy {
                    path_prefixes: Vec::new(),
                    file_classes: Vec::new(),
                    basis: "explicit CLI scope".into(),
                },
                filtering: SecretFilteringPolicy {
                    enabled: true,
                    line_markers: vec!["SECRET".into(), "TOKEN".into(), "PASSWORD".into()],
                    replacement: "[filtered]".into(),
                    known_limits: vec!["marker filtering is not complete secret detection".into()],
                },
                retention: ProviderRetentionPolicy {
                    local_annotation_retained_until: None,
                    local_basis: "until explicit deletion".into(),
                    provider_expectation: if codex_provider {
                        "the Codex CLI transport exposes no provider-side deletion operation".into()
                    } else {
                        "provider-specific retention and deletion support is not established".into()
                    },
                    provider_known_limits: vec![if codex_provider {
                        "local deletion cannot be reported as provider-side deletion for the Codex CLI transport"
                            .into()
                    } else {
                        "provider-side deletion support is unknown until the configured adapter reports an observed outcome"
                            .into()
                    }],
                },
            };
            let event = operations.enable_provider(
                policy,
                privacy_intent(source, "enable background semantic provider"),
            )?;
            Ok(
                json!({"operation":"privacy_enable","project_id":project.to_string(),"revision":event.revision,"state":debug_name(event.state),"provider":event.policy.provider,"model":event.policy.model,"allowed_source_scopes":event.policy.allowed_source_scopes}),
            )
        }
        "disable" | "revoke" => {
            let source = source_id(required(args, "source")?)?;
            let event = if action == "disable" {
                operations.disable_provider(
                    project,
                    privacy_intent(source, "disable background semantic provider"),
                )?
            } else {
                operations.revoke_provider(
                    project,
                    privacy_intent(source, "revoke background semantic provider"),
                )?
            };
            Ok(
                json!({"operation":format!("privacy_{action}"),"project_id":project.to_string(),"revision":event.revision,"state":debug_name(event.state)}),
            )
        }
        _ => Err(usage("privacy requires status, enable, disable, or revoke")),
    }
}

fn recall(
    operations: &LocalOperations,
    project: ProjectId,
    language: &str,
    locale: FixedLocale,
) -> Result<Value, Error> {
    let brief = operations.recall(project)?;
    let mut output = crate::resume_brief_json(&brief, language, locale);
    output["operation"] = json!("recall");
    Ok(output)
}

struct DocumentDelivery {
    kind: DocumentKind,
    format: OutputFormat,
    destination: Option<PathBuf>,
    language: String,
    fixed_locale: FixedLocale,
    with_audit: bool,
}

fn documents(
    operations: &LocalOperations,
    project: ProjectId,
    delivery: DocumentDelivery,
) -> Result<Value, Error> {
    let DocumentDelivery {
        kind,
        format,
        destination,
        language,
        fixed_locale,
        with_audit,
    } = delivery;
    let requested_destinations = destination
        .as_ref()
        .map(|path| RequestedDestination {
            document_kind: kind,
            output_format: format,
            path: if with_audit {
                path.join(format!("{}.md", kind.slug()))
                    .display()
                    .to_string()
            } else {
                path.display().to_string()
            },
        })
        .into_iter()
        .collect();
    let request = DocumentRequest {
        requested_language: language,
        fixed_locale,
        generated_at: now()?,
        generator: GeneratorIdentity {
            generator: "volicord-local-operations".into(),
            agent: None,
            model: None,
        },
        requested_destinations,
    };
    let set = operations.documents(project, &request)?;
    let document = select_document(&set, kind);
    if let NarrativeRealizationState::Unavailable { reason } =
        &document.metadata.narrative_realization
    {
        return Ok(json!({
            "operation":if destination.is_some() { "document_export" } else { "document_preview" },
            "project_id":project.to_string(),
            "kind":kind.slug(),
            "format":debug_name(format),
            "outcome":"unavailable",
            "requested_language":document.metadata.requested_language,
            "reason":reason,
            "published":false,
            "canonical_mutation":false
        }));
    }
    let artifact = if format == OutputFormat::Markdown {
        &document.markdown
    } else {
        &document.html
    };
    if let Some(path) = destination {
        let published = if with_audit {
            operations.publish_document_with_audit(document, &path)?
        } else {
            operations.publish_document(document, format, &path)?
        };
        let mut result = json!({"operation":"document_export","project_id":project.to_string(),"kind":kind.slug(),"format":debug_name(format),"destination":published.destination,"bytes":published.bytes,"durability":published.durability,"canonical_mutation":false});
        if with_audit {
            result["document_path"] = json!(path.join(&artifact.suggested_file_name));
            result["audit_path"] = json!(path.join("audit.json"));
        }
        Ok(result)
    } else {
        Ok(
            json!({"operation":"document_preview","project_id":project.to_string(),"kind":kind.slug(),"format":debug_name(format),"content":artifact.content,"canonical_mutation":false}),
        )
    }
}

fn inquiry(
    operations: &LocalOperations,
    project: ProjectId,
    scopes: Vec<String>,
) -> Result<Value, Error> {
    let frontier = operations.inquiry_frontier(project, scopes)?;
    Ok(
        json!({"operation":"inquiry_frontier","project_id":project.to_string(),"questions":frontier.questions.into_iter().map(|question| json!({"identity":question.question_id.to_string(),"revision":question.displayed_revision,"prompt":question.prompt_basis,"why_now":question.why_it_matters_now,"material_scope":question.material_scope,"what_unlocks":question.what_the_answer_unlocks})).collect::<Vec<_>>(),"diagnostics":frontier.diagnostics.into_iter().map(|diagnostic| json!({"kind":debug_name(diagnostic.kind),"question_id":diagnostic.question_id.to_string(),"detail":diagnostic.detail})).collect::<Vec<_>>() }),
    )
}

fn checkpoint(
    operations: &LocalOperations,
    project: ProjectId,
    args: &ArgMatches,
) -> Result<Value, Error> {
    let kind = match required(args, "kind")? {
        "completion" => CheckpointKind::Completion,
        "pause" => CheckpointKind::Pause,
        "handoff" => CheckpointKind::Handoff,
        _ => {
            return Err(usage(
                "checkpoint kind must be completion, pause, or handoff",
            ))
        }
    };
    let source = source_id(required(args, "source")?)?;
    let work_item_id = context_item_id(required(args, "work_item")?)?;
    let goal = operations
        .canonical_basis(project)?
        .context_items
        .into_iter()
        .find(|item| item.id == work_item_id)
        .map(|item| item.statement)
        .ok_or_else(|| Error::new("Work Item Goal Context was not found"))?;
    let next_step = required(args, "next_step")?.to_owned();
    let handoff_to = args.get_one::<String>("handoff_to").cloned();
    match (kind, handoff_to.as_ref()) {
        (CheckpointKind::Handoff, None) => return Err(usage("missing explicit handoff target")),
        (CheckpointKind::Handoff, Some(_)) | (_, None) => {}
        (_, Some(_)) => return Err(usage(
            "checkpoint accepts HANDOFF_TARGET only for handoff and accepts no trailing arguments",
        )),
    }
    let project_revision = operations.canonical_basis(project)?.project.revision;
    let work_state = match kind {
        CheckpointKind::Completion => WorkState::Completed,
        CheckpointKind::Pause | CheckpointKind::Handoff => WorkState::Paused,
    };
    let result = operations.record_checkpoint(
        project,
        CheckpointDraft {
            expected_project_revision: project_revision,
            work_item_id: Some(work_item_id),
            kind,
            goal,
            work_state,
            state_change: Some("explicit CLI checkpoint".into()),
            source_basis: vec![source],
            changed_source_basis: Vec::new(),
            changed_paths: Vec::new(),
            applied_decisions: Vec::new(),
            verification: vec![VerificationFact {
                scoped_run: None,
                state: VerificationState::NotRun,
                source_id: None,
                outcome: None,
            }],
            user_review: UserReviewFact {
                state: UserReviewState::NotRequested,
                source_id: None,
            },
            user_acceptance: UserAcceptanceFact {
                state: UserAcceptanceState::NotRequested,
                source_id: None,
            },
            known_limits: Vec::new(),
            non_goals: Vec::new(),
            open_questions: Vec::new(),
            next_step,
            handoff_to,
        },
    )?;
    mutation_json("checkpoint_record", result)
}

fn guarded(
    operations: &LocalOperations,
    project: ProjectId,
    action: &str,
    args: &ArgMatches,
) -> Result<Value, Error> {
    match action {
        "request" => {
            let category = guarded_category(required(args, "category")?)?;
            let exact_action = required(args, "action")?.to_owned();
            let target = required(args, "target")?.to_owned();
            let expected_effect = required(args, "effect")?.to_owned();
            let concrete_consequence = required(args, "risk")?.to_owned();
            let expires_at = number(required(args, "expires")?)?;
            let expires_at = i64::try_from(expires_at)
                .map(volicord_context::TimestampMicros::from_unix_micros)
                .map_err(|_| Error::new("expiration exceeds the supported timestamp range"))?;
            let scope = many(args, "scope");
            if scope.is_empty() {
                return Err(usage("guarded request requires at least one bounded scope"));
            }
            let candidate = operations.create_guarded_request(GuardedEffectDraft {
                project_id: project,
                exact_action,
                target,
                expected_effect,
                risk: GuardedRisk {
                    category,
                    concrete_consequence,
                },
                scope,
                expires_at,
                requesting_provenance: RequestingProvenance {
                    actor: Principal {
                        kind: PrincipalKind::Agent,
                        identity: "volicord-cli".into(),
                    },
                    host: Some("cli".into()),
                    session: Some("cli".into()),
                    basis: vec!["explicit CLI Guarded Effect Candidate".into()],
                },
            })?;
            Ok(guarded_request_json("guarded_request", &candidate))
        }
        "show" => {
            let request = confirmation_request_id(required(args, "request")?)?;
            let candidate = operations.guarded_request(request)?;
            Ok(guarded_request_json("guarded_show", &candidate))
        }
        "confirm" | "deny" => {
            let decision_text = action;
            let request = confirmation_request_id(required(args, "request")?)?;
            let revision = number(required(args, "revision")?)?;
            let fingerprint = required(args, "fingerprint")?.to_owned();
            let host = required(args, "host")?.to_owned();
            let session = required(args, "session")?.to_owned();
            let turn = required(args, "response")?.to_owned();
            let decision = if decision_text == "confirm" {
                ConfirmationDecision::Confirmed
            } else {
                ConfirmationDecision::Denied
            };
            let response = operations.record_confirmation(
                request,
                revision,
                &fingerprint,
                decision,
                host,
                session,
                turn,
            )?;
            Ok(json!({
                "operation":format!("guarded_{decision_text}"),
                "confirmation_request_identity":response.confirmation_request_identity.to_string(),
                "request_revision":response.request_revision,
                "effect_fingerprint":response.effect_fingerprint,
                "decision":debug_name(response.decision),
                "user_response_source_id":response.user_response_source_id.to_string(),
                "confirmation_response_identity":response.confirmation_response_identity.to_string()
            }))
        }
        _ => Err(usage("guarded requires request, show, confirm, or deny")),
    }
}

fn guarded_request_json(operation: &str, candidate: &crate::GuardedEffectCandidate) -> Value {
    json!({
        "operation":operation,
        "confirmation_request_identity":candidate.confirmation_request_identity.to_string(),
        "request_revision":candidate.request_revision,
        "project_id":candidate.project_id.to_string(),
        "exact_action":candidate.exact_action,
        "target":candidate.target,
        "expected_effect":candidate.expected_effect,
        "risk_category":debug_name(candidate.risk.category),
        "risk_consequence":candidate.risk.concrete_consequence,
        "scope":candidate.scope,
        "expiration_unix_micros":candidate.expires_at.as_unix_micros(),
        "requesting_actor":format!("{:?}:{}", candidate.requesting_provenance.actor.kind, candidate.requesting_provenance.actor.identity),
        "requesting_provenance":candidate.requesting_provenance.basis,
        "effect_fingerprint":candidate.effect_fingerprint
    })
}

fn mutation_json(operation: &str, value: crate::CanonicalMutationOutcome) -> Result<Value, Error> {
    Ok(
        json!({"operation":operation,"record_kind":value.record_kind,"identity":value.identity,"revision":value.revision,"replayed":value.replayed}),
    )
}

fn forgetting_json(value: crate::ForgettingOutcome) -> Result<Value, Error> {
    Ok(json!({
        "operation":"canonical_forget",
        "forgetting_operation_id":value.operation_id.to_string(),
        "record_kind":value.record_kind,
        "identity":value.identity,
        "state":debug_name(value.state),
        "canonical_committed":value.canonical_committed,
        "candidate_cleanup_completed":value.candidate_cleanup_completed,
        "managed_derived_cleanup_completed":value.managed_derived_cleanup_completed,
        "residue_verified":value.residue_verified,
        "replayed":value.replayed,
        "provider_deletion":debug_name(value.provider_deletion),
        "diagnostic":value.diagnostic,
    }))
}

fn privacy_intent(source: SourceId, basis: &str) -> ProviderIntentProvenance {
    ProviderIntentProvenance {
        actor: Principal {
            kind: PrincipalKind::User,
            identity: "current-host-user".into(),
        },
        host: "cli".into(),
        session: "cli".into(),
        user_turn_source: source,
        basis: basis.into(),
    }
}

fn project_id(value: &str) -> Result<ProjectId, Error> {
    Ok(ProjectId::from_bytes(parse_identity(value)?))
}
fn operation_id(value: &str) -> Result<OperationId, Error> {
    Ok(OperationId::from_bytes(parse_identity(value)?))
}
fn confirmation_request_id(value: &str) -> Result<ConfirmationRequestId, Error> {
    Ok(ConfirmationRequestId::from_bytes(parse_identity(value)?))
}
fn source_id(value: &str) -> Result<SourceId, Error> {
    Ok(SourceId::from_bytes(parse_identity(value)?))
}
fn context_item_id(value: &str) -> Result<ContextItemId, Error> {
    Ok(ContextItemId::from_bytes(parse_identity(value)?))
}
fn number(value: &str) -> Result<u64, Error> {
    value
        .parse()
        .map_err(|error| Error::with_source("expected an unsigned integer", error))
}
fn command_path(path: &Path) -> Result<&Path, Error> {
    path.to_str()
        .ok_or_else(|| Error::new("path must be valid UTF-8"))?;
    Ok(path)
}

fn absolute_path(value: &Path) -> Result<PathBuf, Error> {
    let path = command_path(value)?.to_path_buf();
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(Error::new("path must be absolute"))
    }
}
fn now() -> Result<volicord_context::TimestampMicros, Error> {
    use volicord_context::Clock;
    volicord_context::SystemClock
        .now()
        .map_err(|error| Error::with_source("system clock is unavailable", error))
}

fn document_kind(value: &str) -> Result<DocumentKind, Error> {
    match value {
        "project-architecture-guide" => Ok(DocumentKind::ProjectArchitectureGuide),
        "decision-report" => Ok(DocumentKind::DecisionReport),
        "implementation-plan" => Ok(DocumentKind::ImplementationPlan),
        "handoff-resume" => Ok(DocumentKind::HandoffResume),
        _ => Err(usage("unknown document kind")),
    }
}
fn output_format(value: &str) -> Result<OutputFormat, Error> {
    match value {
        "markdown" => Ok(OutputFormat::Markdown),
        "html" => Ok(OutputFormat::Html),
        _ => Err(usage("output format must be markdown or html")),
    }
}
fn guarded_category(value: &str) -> Result<GuardedEffectCategory, Error> {
    match value {
        "destructive-delete" => Ok(GuardedEffectCategory::DestructiveFileOrDataDeletion),
        "migration" => Ok(GuardedEffectCategory::IrreversibleOrLargeScaleMigration),
        "external-publication" => Ok(GuardedEffectCategory::ExternalDeploymentOrPublicPublication),
        "cost" => Ok(GuardedEffectCategory::PaymentOrContinuingCost),
        "credential" => Ok(GuardedEffectCategory::SecretOrCredentialAccessOrChange),
        "external-source-transmission" => {
            Ok(GuardedEffectCategory::PersonalDataOrSourceCodeExternalTransmission)
        }
        "external-message" => Ok(GuardedEffectCategory::ExternalMessageEmailOrIssue),
        "production-data" => Ok(GuardedEffectCategory::ProductionDataChange),
        "security-setting" => {
            Ok(GuardedEffectCategory::PermissionAuthenticationOrSecuritySettingChange)
        }
        _ => Err(usage("unknown Guarded risk category")),
    }
}
fn debug_name(value: impl std::fmt::Debug) -> String {
    format!("{value:?}").to_lowercase()
}

fn work_selection_json(selection: volicord_projections::WorkSelection) -> Value {
    use volicord_projections::{WorkSelectionBasis, WorkSelector};
    let kind = match selection.selector {
        WorkSelector::LatestWork => "latest_work",
        WorkSelector::ExactWork(_) => "exact_work",
        WorkSelector::Repository => "repository",
    };
    let basis = match selection.basis {
        WorkSelectionBasis::ExactGoal { revision } => {
            json!({"kind":"exact_goal","revision":revision})
        }
        WorkSelectionBasis::LatestGoal { revision } => {
            json!({"kind":"latest_goal","revision":revision})
        }
        WorkSelectionBasis::LatestCheckpoint {
            checkpoint_id,
            revision,
        } => {
            json!({"kind":"latest_checkpoint","checkpoint_id":checkpoint_id.to_string(),"revision":revision})
        }
        WorkSelectionBasis::UnassociatedCheckpoint {
            checkpoint_id,
            revision,
        } => {
            json!({"kind":"unassociated_checkpoint","checkpoint_id":checkpoint_id.to_string(),"revision":revision})
        }
        WorkSelectionBasis::Repository => json!({"kind":"repository"}),
        WorkSelectionBasis::NoWork => json!({"kind":"no_work"}),
    };
    json!({"kind":kind,"work_item_id":selection.work_item_id.map(|id| id.to_string()),"basis":basis})
}
