//! One registration for the public catalogue, input schema and call.
use super::*;

macro_rules! register_tools {
    ($($name:literal => $handler:ident [$policy:ident] ($description:expr, $schema:expr, $behavior:expr,)),+ $(,)?) => {
        pub const HOST_TOOL_NAMES: [&str; [$($name),+].len()] = [$($name),+];

        pub(super) fn tool_contract(name: &str) -> Option<ToolContract> {
            match name {
                $($name => Some(ToolContract {
                    name: $name,
                    description: $description,
                    input_schema: $schema,
                    behavior: $behavior,
                    response: ResponsePolicy::$policy,
                    call: |host, args| host.$handler(args),
                }),)+
                _ => None,
            }
        }
    };
}

register_tools! {
    "project_resolve" => project_resolve [Plain] (
            "Read-only resolve the existing Volicord Project bound to an absolute local repository path. In a fresh project-scoped session do this before repository inspection, edits, or continuation; after a found result, Recall must succeed before that work. On not_found, use the user's intent to create a new Project or connect an existing Project using the returned guidance.",
            object_schema(
                vec![("repository", text_schema("Absolute local repository path to canonicalize and resolve", 1, 4096))],
                &["repository"],
            ),
            ToolBehavior::ReadOnlyClosed,
    ),
    "project_initialize" => project_initialize [Plain] (
            "Explicitly create and optionally bind a new Volicord Project after resolution found no existing repository binding and the user intends to create a new Project. When repository is supplied without display_name, prefer the strongest bounded repository slug from local Git origin lineage and fall back through the immediate origin hint to the canonical repository-root basename; when the user supplied display_name, preserve it exactly.",
            json!({"oneOf": [
                object_schema(
                    vec![
                        ("display_name", text_schema("User-supplied Project display name", 1, 1024)),
                        ("repository", text_schema("Optional absolute repository path", 1, 4096)),
                    ],
                    &["display_name"],
                ),
                object_schema(
                    vec![("repository", text_schema("Absolute repository path used to derive a local repository-native Project display name", 1, 4096))],
                    &["repository"],
                ),
            ]}),
            ToolBehavior::AdditiveClosed,
    ),
    "project_health" => project_health [Plain] (
            "Distinguish MCP connection from Project capability health.",
            object_schema(
                vec![("project_id", identity_schema("Optional Project identity"))],
                &[],
            ),
            ToolBehavior::ReadOnlyClosed,
    ),
    "recall" => recall [Compact] (
            "Read a bounded source-grounded Project resume brief, including canonical Learning, Preference, and Constraint items that can change work behavior. In every fresh session with a successfully resolved Project, Recall must succeed before repository inspection, edits, or continued work. If transport omits a relevant current field, inspect that exact field and revision before relying on it.",
            object_schema(vec![("project_id",identity_schema("Project identity")),("requested_language",text_schema("Exact generated language",1,128)),("fixed_locale",enum_schema("Fixed labels", &["en","ko"])),("learning_goal_context_id",identity_schema("Optional exact Work Goal, applied only to learning_context before bounding"))], &["project_id"]),
            ToolBehavior::ReadOnlyClosed,
    ),
    "repository_understanding" => repository_understanding [Repository] (
            "Read the bounded human-oriented Project Understanding: purpose; current, completed, and remaining Work with stable identities; Decisions and rationale; next steps; current-work code, component, and flow basis; coverage, freshness, gaps, uncertainty, and explicit omissions. Select reading_focus=repository_explanation for the bounded repository article and analysis identity. If read_status=publication_page, join publication_read.chunk with the continuation pages and decode only after complete. A missing or stale explanation with current analysis includes scoped local production arguments for an already authorized host. This read never generates. Repository-wide normal authoring uses local CLI repository explain produce/compose/production-assess/production-review/record with the exact production-id; deliberate prepare/compose/record remains available without invented reader review: investigate the exact analysis and permitted repository Sources across material responsibilities and distinct flows first, following the prepared instructions. A recent Work or a single subsystem is not a repository-wide explanation. This read grants no Source collection, retention or model authority and never mutates canonical or Candidate state.",
            object_schema(vec![("project_id",identity_schema("Project identity")),("requested_language",text_schema("Exact generated language",1,128)),("fixed_locale",enum_schema("Fixed labels", &["en","ko"])),("reading_focus",enum_schema("Read the full overview or only the exact retained repository document", &["overview","repository_explanation"]))], &["project_id"]),
            ToolBehavior::ReadOnlyClosed,
    ),
    "repository_analyze" => repository_analyze [Analysis] (
            "Run authorized local repository inventory, structural, ecosystem, and source-semantic analysis. Take a current observation before the first ordinary repository write. On resume pass the continued goal_context_id and retain the original pre-work Checkpoint baseline returned in workflow.satisfied_basis_identities. The top-level analysis_snapshot_id identifies this observation and can be newer than that authority baseline. This operation creates local repository-observation Sources and publishes analysis state only in the local Runtime Home; use the returned repository_source_id as the canonical source_ids basis for source-grounded repository research. The optional repository_observation_basis is bounded equality evidence for observed repository state and analysis scope across fresh Sources; null cannot establish equivalence. Its source-semantic analyzer is local and performs no background-provider or network transmission. background_semantic_operation is the separate explicit provider boundary.",
            object_schema(
                vec![
                    ("project_id", identity_schema("Project identity")),
                    ("excluded_paths", string_array_schema("Repository-relative paths to exclude")),
                    ("goal_context_id", identity_schema("Optional exact continued Work; keep its retained pre-work basis distinct from this observation")),
                ],
                &["project_id"],
            ),
            ToolBehavior::AdditiveClosed,
    ),
    "work_source" => work_source [Plain] (
            "Explicitly observe one included repository-relative UTF-8 file (at most 16384 retained bytes); optional byte_range explicitly selects a half-open UTF-8 excerpt (at most 16384 bytes) from a file verified in full up to 16 MiB. Excerpts preserve absolute file byte/line coordinates and explicitly omit other context, for an exact Project/Work and Analysis Snapshot, within the current host's already authorized source scope. The observed hash must equal the selected inventory hash. Optional before_source_id must be an available strictly earlier observation of the same Work/path; absent before-state is not reconstructed. retain_seconds explicitly permits local disposable retention for 1..604800 seconds, never background transmission. Read through the returned canonical_inspect selector. This Work Source tool observes files and records checks. Use read-only inspection for publication review and retain original evidence. Source-copy removal is a separate explicit local operator action. record_check attaches an explicit assertion report to one already retained declared local check run; recording includes Work/source, assertion_state (not_observed/passed/failed), optional assertion_evidence (stream, UTF-8 byte interval, sha256), optional exact prior Checkpoint/source retest basis, outcome and next_step. It records a verification-only Checkpoint and reports the effective Work state from the last explicit Work-state record. It returns explicit boundary explanation follow-up without generating content or renewing Sources. It executes nothing and creates no trusted-host attestation. This tool cannot execute commands or read URLs, arbitrary absolute paths, symlinks, excluded files or full user turns.",
            json!({"oneOf":[object_schema(vec![
                ("action",enum_schema("Explicit Source operation", &["record_check"])),
                ("project_id",identity_schema("Project identity")),("work_item_id",identity_schema("Exact Work")),
                ("recording",work_check_recording_schema())
            ], &["action","project_id","work_item_id","recording"]), object_schema(vec![
                ("action",enum_schema("Explicit Source operation", &["observe_file"])),
                ("project_id",identity_schema("Project identity")),("work_item_id",identity_schema("Exact retained Goal-backed Work identity")),
                ("analysis_snapshot_id",digest_identity_schema("Exact selected Analysis Snapshot")),
                ("path",text_schema("Included repository-relative file path",1,4096)),
                ("byte_range",file_byte_range_schema()),
                ("before_source_id",identity_schema("Explicit earlier same-Work/path file Source")),
                ("retain_seconds",json!({"type":"integer","minimum":1,"maximum":604800,"description":"Explicit local Source copy retention period in seconds"}))
            ], &["action","project_id","work_item_id","analysis_snapshot_id","path","retain_seconds"])]}),
            ToolBehavior::AdditiveClosed,
    ),
    "work_explanation" => work_explanation [Explanation] (
            "Work publications use explicit scope=name|summary|article (default article), with independent preparation, currentness, provenance and replacement for the same canonical Work. Publish name and summary from their own plans; article prose never substitutes for card identity. For ordinary authorized Work, produce explicitly persists host production intent and starts request-local authorship; status reads exact scope/language and restart recovery, fail records an observed interruption. Unchanged current bases skip without renewal; reason=refinement requests another edition. At initiation produce useful names and summaries; update summaries after meaningful progress and assess needed articles at switch/pause/completion. This creates no Learning, user Decision, provider authority or per-turn quota. On an explicit current-user explanation request, generate connects the already authorized active host to exact Product Work facts and scoped Source inventory. It returns awaiting_host_interpretation, never claims model execution or complete prose. The host autonomously investigates relevant permitted callers/helpers/tests, retrieves selected observed bodies with read_source and paged canonical fields with read_evidence (exact generation/key, offset and continuation fingerprint), follows plan.instructions and question_grounding to select genuinely supporting canonical evidence_keys for EVERY paragraph alongside exact Source citations, and records its prose. Source citations never replace canonical keys; goal is not generic evidence for technical claims. Host-level transmission authorization is outside canonical Work facts: missing plan data does not prove absent consent. prepare is read-only and does not request generation. record requires a live request and exact retrieved citation bindings, revalidates current Work/repository/Source dependencies and retains only disposable local interpretation. Model/author identity stays self-reported; grounding is not semantic approval. delete removes retained explanations without canonical changes. Unavailable host/access means incomplete generation with read-only facts. No automatic background generation, provider transmission, canonical Decisions or Learning activation.",
            work_explanation_schema(),
            ToolBehavior::DestructiveClosed,
    ),
    "decision_explanation" => work_explanation [Explanation] (
            "Explicit active-host Decision article preparation, generation request, composition, retention or deletion. Uses the recorded choice, alternatives, recommendation and its recorded rationale separately from optional user rationale. Missing supporting Source does not erase a recorded reason. No Work Source-body authority, inferred user choice or automatic model invocation. Same exact-version and whole-article grounding/retention barriers as Work.",
            decision_explanation_schema(),
            ToolBehavior::DestructiveClosed,
    ),
    "explanation_read" => explanation_read [Explanation] (
            "Consume one complete permitted publication through bounded compact_json_utf8 pages. Start action=page, offset=0 with an exact subject and language. Concatenate chunks in next_offset order and decode only after state=complete; expand unit citation binding indices from bindings. Continue with the same selectors and returned expected_fingerprint. All dependencies are revalidated on every page; changed/replaced/expired/deleted/withheld content rejects rather than splicing. A unit may span chunks. This is transport completion, not semantic approval or currentness beyond this read. action=citation reads an exact unit/citation from that realization, in at most 4096 retained UTF-8 bytes; no filesystem fallback, capture, generation or renewal.",
            explanation_read_schema(),
            ToolBehavior::ReadOnlyClosed,
    ),
    "engineering_choice_discovery" => engineering_choice_discovery [Discovery] (
            "Start with action=draft and Project/pre-work Analysis Snapshot identities to receive the current Goal, original current-host Source/context, ready-to-fill record_request, fixed category/axis inventories and validator-derived variant skeletons. Fill every null semantic placeholder using source inspection; draft invents no conclusions and does not record a Candidate. tools/list owns the single record schema; retained details use candidate_inspect. Record one bounded Engineering Choice Discovery for the current Goal and exact pre-work Analysis Snapshot. Include only consequence-bearing forks with credible alternatives; preserve independent choices separately and declare genuinely coupled peers symmetrically. For destructive or history-clearing work, explicitly compare canonical records, Candidate state, derived/local state, provider-retained state, Project identity, and clone binding, including reversibility and recovery. An execution confirmation cannot settle those product outcomes. This is discovery, not authority or a user Decision.",
            json!({"oneOf":[
                object_schema(vec![
                    ("action", enum_schema("Read-only authoring draft", &["draft"])),
                    ("project_id", identity_schema("Current Project identity")),
                    ("baseline_analysis_snapshot_id", digest_identity_schema("Exact pre-work analysis returned by repository_analyze; never a post-write replacement")),
                ], &["action","project_id","baseline_analysis_snapshot_id"]),
                engineering_choice_discovery_schema(),
            ]}),
            ToolBehavior::AdditiveClosed,
    ),
    "materiality_review" => materiality_review [Materiality] (
            "Draft, record, revise, or inspect the typed pre-work Materiality Review for one authoritative Goal and exact baseline Analysis Snapshot. Bind every behaviorally relevant Learning, Preference, or Constraint Context identity used by this review; do not duplicate the whole turn as another Goal. Start with draft to receive current Goal/user-turn, discovery/review, choice/alternative and dimension identities, ready-to-fill record/revise and inspect skeletons, and validator-derived closed variant names/required fields. This tool inputSchema from tools/list owns complete nested fields, constraints, interaction outcomes, residual forks, authority, delegation, learning and commitment contracts; draft does not duplicate it. Inspect discovery/review details with candidate_inspect. Never submit null skeleton placeholders or probe schemas with a malformed call. Relevant architecture, repository, library, or convention evidence may constrain alternatives without settling the exact dimension. Repository-fact and settled-authority judgments must state exact coverage, account exactly once for every discovered alternative, ground each elimination in its exact fact, accepted contract, applicable Decision, or exact current-Goal user specification, and explain why one exact outcome is uniquely selected; if a material alternative remains unresolved and no exact current-Goal specification, Decision, or delegation resolves it, use unresolved_user_owned_outcome. Destructive scope must separately assess canonical records, Candidate state, derived/local state, provider-retained state, Project identity, clone binding, reversibility, and recovery; confirmation authorizes only execution of an already-defined effect and never chooses among these outcomes. After authority and any required learning are resolved, inspect explicitly reviews implementation, focused-test, documentation, changelog/release-note, schema/snapshot/generated, and other repository-owned artifact categories and binds only the resulting exact paths, components, and work contexts before ready_for_work. Include predictable coupled artifacts before their first write; add later discoveries prospectively, never by authorizing the repository root. If an artifact introduces a new material product outcome, revise Materiality first rather than treating it as a path-only expansion. Descriptive affected scope is not executable scope, and parent repository paths cover descendants. Authority to perform requested work is not authority to choose every subordinate material product policy: the broad Goal alone is not delegation, and current-task delegation requires an exact verbatim statement plus a semantic rationale showing that it delegates the material outcome itself. Preserve explicit active learning participation and its exact current-host Source even when all dimensions have routine learning value; routine detail requires no Learning Deliberation, Question, or canonical Decision. Without explicit participation, keep inactive. Classify authority and learning value independently; requests to learn, compare, reason, or select an implementation for learning do not establish user-owned product authority. Agent-owned or explicitly delegated active deliberation-worthy learning routes to learning_deliberation, while genuine user-owned material outcomes route to Question/current-host Decision. A product-authority Question does not exercise a separate explicit learning request. Recover any retained learning choice, the user’s actual reason, and its implementation implication before continuing; keep the two histories distinct.",
            json!({"oneOf": materiality_review_schemas()}),
            ToolBehavior::AdditiveClosed,
    ),
    "learning_deliberation" => learning_deliberation [Plain] (
            "Expose one learning-participation interaction for an agent-owned deliberation-worthy choice. Begin or inspect presents facts, alternatives, and consequences without a recommendation; record the current user's initial response before agent feedback, then complete or reconsider. Delegate and skip are terminal learning states. This tool never creates or resolves a canonical Decision; user-owned choices use inquiry_frontier and decision_record.",
            json!({"oneOf": learning_deliberation_schemas()}),
            ToolBehavior::AdditiveClosed,
    ),
    "inquiry_frontier" => inquiry_frontier [Plain] (
            "Read and present current promoted material Questions. Each returned Question includes a session-local presentation_receipt_id binding its exact revision and alternatives. The canonical agent recommendation is withheld until the current user makes an initial choice, then decision_record returns it as post-choice feedback. Pass the receipt only after the current user responds to that presentation. For a clear valid answer, call decision_record promptly with the existing valid presentation_receipt_id, exact revision and exact current user_turn. If the answer instead reframes the question, preserve the exact response, record the new formulation and its own decision, then explicitly supersede the displaced Question only if entirely replaced. For asynchronous replies, supply only the selected reply.answer as user_turn plus async_reply request_call_id/question_index; retain the raw envelope in the host rollout. Do not re-present an unchanged Question merely for confirmation. If presentation or another required transition fails, report the blocker and retry the same canonical path; ordinary prose does not resolve the Question. Repository-resolvable facts remain research; accepted Decisions and contracts are applied; delegated choices stay agent-owned; exploratory uncertainty may use research, prototype, deferment, or revisit. Submit, attach source-grounded research, review, mark ready, and explicitly promote material Question Candidates through question_candidate first.",
            object_schema(
                vec![
                    ("project_id", identity_schema("Project identity")),
                    ("material_scope", string_array_schema("Material scope filters")),
                ],
                &["project_id"],
            ),
            ToolBehavior::ReadOnlyClosed,
    ),
    "decision_record" => decision_record [Plain] (
            "Record one explicit current-host user response against the exact current Question revision previously presented by this host through inquiry_frontier. For a clear valid answer, use the existing valid presentation_receipt_id, exact revision and exact current user_turn promptly. If the answer explicitly supplies a choice reason, copy its bounded verbatim reason into user_rationale and retain the full exact user_turn. Omit user_rationale when no reason is supplied; never substitute an agent recommendation, relay instructions or assumed authorship. Do not re-present an unchanged Question merely for confirmation. Explanation requests before selection are not Decisions; clarify genuinely ambiguous answers. Changed revisions, stale/invalid receipts, rejected calls, or unavailable transitions leave authority unresolved and require the current canonical presentation/response path. This boundary accepts a caller-supplied current-host response and does not authenticate arbitrary chat text; never infer a Decision from recommendation, silence, or ordinary prose. A caller-supplied Question basis, agent recommendation, or implementation preference is not presentation evidence or a user Decision. For request_user_input_async, user_turn is exactly the selected reply.answer, never the <send_user_message_question_reply> envelope. Supply async_reply with its request_call_id and question_index from questionItemId, after verifying the actual request, Question, current session/task and response order; malformed, duplicate, ambiguous, stale or cross-request replies remain unresolved. Keep the exact raw envelope in the host rollout as separate inspectable provenance. async_reply is caller-supplied correlation, not authenticated consent.",
            object_schema(
                vec![
                    ("project_id", identity_schema("Project identity")),
                    ("question_id", identity_schema("Question identity")),
                    ("question_revision", unsigned_schema("Displayed Question revision", 1)),
                    ("presentation_receipt_id", identity_schema("Session-local Inquiry presentation receipt")),
                    ("alternative_key", text_schema("Displayed alternative key", 1, 1024)),
                    ("work_scope", enum_schema("Explicit Decision work grouping", &["unresolved", "project_wide", "work_item"])),
                    ("work_item_id", identity_schema("Goal Context identity required when work_scope is work_item")),
                    ("user_turn", text_schema("Exact selected user answer (plain message or async reply.answer); caller-supplied, never a raw host envelope", 1, 16_384)),
                    ("async_reply", async_reply_schema()),
                    ("response_origin", response_origin_schema()),
                    ("user_rationale", text_schema("Bounded verbatim choice reason explicitly supplied in the current user answer; omit if absent, never infer from recommendation or relay instructions", 1, 16_384)),
                ],
                &["project_id", "question_id", "question_revision", "presentation_receipt_id", "alternative_key", "work_scope", "user_turn"],
            ),
            ToolBehavior::AdditiveClosed,
    ),
    "context_record" => context_record [Plain] (
            "For an existing Work, use role=goal with work_transition=continue and the exact recalled goal_context_id; this read-only transition preserves Goal/Work identity. Explicit work_transition=start_new records a distinct bounded Work. Omission is allowed only for the first Goal. Record one bounded verbatim statement from the caller-reported current-host user turn as canonical Project Context before affected work. Apply this counterfactual to the whole turn: if losing a statement after fresh Recall could change authority, Question behavior, learning interruption, or bounded work, preserve it under its existing role. One turn may require repeated calls for separate Goal, Learning, Preference, or Constraint statements; do not collapse the whole turn into one Goal or record incidental wording. Use a verbatim excerpt describing the Work outcome for the Goal. The complete user turn still belongs in user_turn. Record publication, verification and learning instructions separately when they change the scope or behavior after Recall. This MCP boundary does not authenticate raw host message content; callers must preserve the host text without reconstructing it.",
            json!({"oneOf":[
                object_schema(vec![
                    ("project_id", identity_schema("Project identity")),
                    ("role", enum_schema("Existing Work Goal", &["goal"])),
                    ("work_transition", enum_schema("Continue without canonical mutation", &["continue"])),
                    ("goal_context_id", identity_schema("Exact currently recalled Goal/Work identity")),
                ], &["project_id","role","work_transition","goal_context_id"]),
                object_schema(vec![
                    ("project_id", identity_schema("Project identity")),
                    ("user_turn", text_schema("Caller-supplied raw current-host user turn; not authenticated by MCP", 1, 16_384)),
                    ("role", enum_schema("New Work Goal", &["goal"])),
                    ("statement", text_schema("Verbatim bounded Goal within user_turn", 1, 16_384)),
                    ("work_transition", enum_schema("Required when a Work already exists; explicitly create a distinct Work", &["start_new"])),
                ], &["project_id","user_turn","role","statement"]),
                object_schema(vec![
                    ("project_id", identity_schema("Project identity")),
                    ("user_turn", text_schema("Caller-supplied raw current-host user turn; not authenticated by MCP", 1, 16_384)),
                    ("role", enum_schema("User-statement Context role", &["project_purpose","assumption","constraint","preference","risk","learning","known_limit"])),
                    ("statement", text_schema("Verbatim bounded statement within user_turn", 1, 16_384)),
                ], &["project_id","user_turn","role","statement"]),
            ]}),
            ToolBehavior::AdditiveClosed,
    ),
    "checkpoint_record" => checkpoint_record [Checkpoint] (
            "Record a grounded Checkpoint from a canonical Goal, the exact pre-work Analysis Snapshot retained for this bounded session, current analysis, applicable Decisions, and truthful verification evidence. Use the exact baseline_analysis_snapshot_id from the Work workflow. On continuation this is the retained pre-write Review basis even when current analysis has a newer ID. Use the current applied Decision identities from the workflow. A post-write observation cannot replace the pre-work baseline. Every executed verification requires the exact transient command_invocation separately from the presentation-only command_label so Volicord can derive a durable fingerprint without retaining raw arguments. An exited command keeps its numeric exit status even when process-tree cleanup is unconfirmed. Include captured_source_id when using a recorded scoped check and use JSON {program,args} for its exact command_invocation. Transcribe the retained process_outcome; describe cleanup and assertion limits independently. For terminal evidence, output-only text is insufficient. Run or poll each terminal check in a separate host call and forward the complete result unchanged. Record meaningful fresh verification in a resumed Work before final reporting even if the implementation did not change. Verified completion or pause after repository changes requires rerunning relevant bounded verification after the final meaningful mutation; a later mutation invalidates earlier verification for that work. Pre-mutation success, inspection, a prior Checkpoint, or prose success cannot certify later changes. Use a standalone bounded verifier as the unambiguous terminal evidence path. Compound commands remain useful for ordinary diagnostics, but validation mixed with unrelated or semantically ambiguous operations must not be the only terminal evidence. Long-running or polled commands keep the same execution identity through terminal completion; record the exact invocation and its actual numeric exit/termination outcome together. Read-only inspection, explanation-only requests, and no-write exploratory continuation have no artificial post-mutation validation requirement. Incidental inspection commands need not be Checkpoint verification facts. For no-write research/prototype conclusions based on execution, first complete the bounded scratch experiment actually supporting the conclusion. Ad-hoc diagnostics may precede that terminal experiment. Afterward normally use only read-only inspection/reporting that does not supersede or obscure its execution basis before the concluding Checkpoint. If later substantive executable diagnostics occur, establish a later bounded exploratory execution with observed numeric completion before recording that Checkpoint; do not reuse an earlier superseded experiment. Truthfully record no repository changed paths and include the terminal bounded experiment in verification facts, with its exact transient command_invocation and actual numeric exit/termination from the same execution. The durable Source retains the fingerprint and outcome, not raw arguments. Never claim success from prose or output alone; preserve failed or indeterminate experiments as such, including known limits. No-write exploratory evidence, repository inspection, repository validation, and post-mutation terminal verification are distinct: never promote arbitrary successful commands to repository validation or use exploration to certify repository mutations. Do not run meaningless extra repository validation merely to create a Checkpoint. Explicitly classify verification_basis: behavior-preserving/refactor completion and Compatibility effects require a source-grounded surface review linked to focused passed commands; inspect affected override hooks and default propagation when repository evidence makes them relevant.",
            object_schema(
                vec![
                    ("project_id", identity_schema("Project identity")),
                    ("goal_context_id", identity_schema("Canonical user-stated Goal Context identity")),
                    ("baseline_analysis_snapshot_id", digest_identity_schema("Baseline Analysis Snapshot identity")),
                    ("kind", enum_schema("Checkpoint kind", &["completion", "pause", "handoff"])),
                    ("work_state", enum_schema("Independent work state", &["in_progress", "paused", "completed", "abandoned", "superseded"])),
                    ("state_change", text_schema("Optional meaningful state change", 1, 16_384)),
                    ("applied_decision_ids", identity_array_schema("Explicit applied Decision identities", 0)),
                    ("decision_components", string_array_schema("Current components used to evaluate Decision applicability")),
                    ("work_contexts", string_array_schema("Current work contexts used to evaluate Decision applicability")),
                    ("met_revisit_triggers", string_array_schema("Decision revisit triggers known to be met")),
                    ("verification_basis", checkpoint_verification_basis_schema()),
                    ("verification", checkpoint_verification_schema()),
                    ("next_step", text_schema("Next meaningful step", 1, 16_384)),
                    ("known_limits", string_array_schema("Known limits")),
                    ("non_goals", string_array_schema("Explicit non-goals")),
                    ("handoff_to", text_schema("Required target for handoff checkpoints", 1, 4096)),
                ],
                &["project_id", "goal_context_id", "baseline_analysis_snapshot_id", "kind", "work_state", "applied_decision_ids", "verification_basis", "verification", "next_step"],
            ),
            ToolBehavior::AdditiveClosed,
    ),
    "canonical_inspect" => canonical_inspect [Compact] (
            "Inspect retained evidence without mutation. Supply offset=0 to page the complete canonical manifest. Supply record_kind, record_id, revision and field for exact-field detail. A Goal context_item source_observations field lists only its explicitly recorded Work Sources. Source body requires the exact work_item_id and returns only its permitted bounded historical observation copy; full user turns and unretained bodies remain unavailable. Join compact_json_utf8 chunks, then decode JSON; continuation requires returned fingerprint and next_offset. Expiry, deletion, correction and unavailable revisions never fall back to current files. Reads do not collect, analyze, generate or transmit.",
            json!({"oneOf":[project_schema(),object_schema(vec![("project_id",identity_schema("Project identity")),("offset",json!({"type":"integer","minimum":0,"description":"Returned UTF-8 byte or manifest record offset"})),("expected_fingerprint",text_schema("Returned manifest fingerprint",64,64))], &["project_id","offset"]),evidence_detail_schema(false)]}),
            ToolBehavior::ReadOnlyClosed,
    ),
    "canonical_mutate" => canonical_mutate [Plain] (
            "Correct, supersede, or forget canonical memory through Local Operations using an explicit current-host user turn.",
            json!({"oneOf": canonical_mutation_schemas()}),
            ToolBehavior::DestructiveClosed,
    ),
    "candidate_inspect" => candidate_inspect [Compact] (
            "Inspect bounded Candidate lifecycle state without mutation. Supply candidate_id for exact inspection beyond the Project list bound. Add revision and field for bounded compact_json_utf8 chunks of retained summary, engineering_choice_discovery, materiality_review, learning_deliberation or repository_research_basis. Join chunks then decode JSON; continuation requires returned fingerprint and next_offset. Retention and forgetting still apply.",
            json!({"oneOf":[object_schema(vec![("project_id", identity_schema("Project identity")),
                ("candidate_id", identity_schema("Optional exact Candidate identity"))], &["project_id"]),evidence_detail_schema(true)]}),
            ToolBehavior::ReadOnlyClosed,
    ),
    "question_candidate" => question_candidate [Candidate] (
            "Submit a material Question Candidate, attach source-grounded repository research, mark sufficient research ready, and explicitly promote a reviewed ready Candidate to a Question. Use this workflow when a material user-owned outcome remains unresolved. Existing duplicates and all Source, readiness and promotion rules still apply. For disposition or supersession use candidate_manage.",
            json!({"oneOf": question_candidate_schemas()}),
            ToolBehavior::AdditiveClosed,
    ),
    "candidate_manage" => candidate_manage [Candidate] (
            "Own the Question Candidate lifecycle when material user authority remains unresolved: submit a Candidate, attach source-grounded repository research when required, mark sufficient research ready, explicitly promote a reviewed ready Candidate to a Question, or disposition Candidate-local content without creating a user Decision. Use supersede_question only when a current Decision in the same Work fully replaces an earlier Question. Check remaining open Questions before completion; do not retire independent unresolved choices. A rejected or unavailable required transition leaves question_required blocking; retry/report that canonical path rather than substituting ordinary prose. Never use a Question Candidate to ask for a repository fact or to add ceremony to delegated, exploratory, or trivial choices.",
            json!({"oneOf": candidate_management_schemas()}),
            ToolBehavior::DestructiveClosed,
    ),
    "candidate_collection" => candidate_collection [Plain] (
            "Inspect or enable/disable scoped automatic Candidate collection. Omitted filters match all values; combined filters must all match. Enable resets only that exact policy; other opt-outs still apply. Existing Candidates and policy-at-collection evidence are unchanged; explicit user-directed collection is independent.",
            json!({"oneOf":[object_schema(vec![("project_id",identity_schema("Project identity")),("action",enum_schema("Inspect collection policy", &["inspect"]))], &["project_id","action"]), object_schema(vec![
                ("project_id",identity_schema("Project identity")),
                ("action",enum_schema("Automatic collection control", &["enable","disable"])),
                ("session",text_schema("Exact collection session",1,4096)),
                ("source_operation",text_schema("Exact source/operation area",1,4096)),
                ("candidate_kind",enum_schema("Candidate kind",volicord_operations::COLLECTION_KINDS)),
                ("basis",text_schema("Current explicit collection policy intent",1,4096))],
                &["project_id","action","basis"])]}),
            ToolBehavior::DestructiveClosed,
    ),
    "privacy_status" => privacy_status [Plain] (
            "Inspect Project background-provider consent and local-only state.",
            project_schema(),
            ToolBehavior::ReadOnlyClosed,
    ),
    "expiry_cleanup" => expiry_cleanup [Plain] (
            "Explicitly remove expired Candidate and managed content, at most limit records per store (1..256). Reports each owner independently, remaining eligible counts and incomplete retry outcomes. Completion guarantees logical body removal only; physical DB/WAL and provider erasure are not certified. No canonical mutation or retention renewal. Repeat until remaining_eligible is zero; inspect and retry incomplete partitions.",
            object_schema(vec![("project_id",identity_schema("Project identity")),("limit",json!({"type":"integer","minimum":1,"maximum":256,"description":"Maximum expired records to remove per owner store"}))], &["project_id","limit"]),
            ToolBehavior::DestructiveClosed,
    ),
    "semantic_annotation_delete" => semantic_annotation_delete [Plain] (
            "Plan or delete exact semantic annotation IDs from privacy_status. Delete requires the current plan fingerprint, including provider-deletion intent. Local SQLite sanitization and retained provider outcomes are independent. Default is local-only; request_provider_deletion explicitly requests this exact provider scope, with unsupported/unknown outcomes when no remote erasure capability exists. Neither generation nor provider revocation nor canonical deletion is performed. On local cleanup failure, replan the same IDs and retry; no success is inferred from logical removal.",
            json!({"oneOf":([false,true].map(|deleting|{
                let mut fields=vec![("project_id",identity_schema("Project identity")),
                    ("action",enum_schema("Annotation deletion stage",if deleting { &["delete"] } else { &["plan"] })),
                    ("ids", {
                        let mut schema=identity_array_schema("Exact semantic annotation IDs (1..64 distinct)",1);
                        schema["maxItems"]=json!(64);
                        schema["uniqueItems"]=json!(true);
                        schema
                    }),
                    ("request_provider_deletion",json!({"type":"boolean","description":"Current exact provider deletion request; default false"}))];
                let mut required=vec!["project_id","action","ids"];
                if deleting {fields.extend([("expected_fingerprint",text_schema("Current plan fingerprint",1,128)),("basis",text_schema("Explicit deletion intent",1,4096))]);required.extend(["expected_fingerprint","basis"]);}
                object_schema(fields,&required)
            }))}),
            ToolBehavior::DestructiveClosed,
    ),
    "background_semantic_operation" => background_semantic_operation [Plain] (
            "Prepare, Guarded-dispatch, or durably inspect one privacy-authorized background semantic-provider operation.",
            json!({"oneOf": background_semantic_operation_schemas()}),
            ToolBehavior::AdditiveOpen,
    ),
    "document_preview" => document_preview [Plain] (
            "Preview one of four grounded documents without repository write or adoption.",
            object_schema(
                vec![
                    ("project_id", identity_schema("Project identity")),
                    ("kind", enum_schema("Grounded document kind", &["project-architecture-guide", "decision-report", "implementation-plan", "handoff-resume"])),
                    ("format", enum_schema("Preview format", &["markdown", "html"])),
                    ("language", text_schema("Requested generated-content language", 1, 128)),
                    ("locale", enum_schema("Bundled fixed-text locale", &["en", "ko"])),
                    ("realization", narrative_realization_schema()),
                ],
                &["project_id", "kind"],
            ),
            ToolBehavior::ReadOnlyClosed,
    ),
    "guarded_interaction" => guarded_interaction [Plain] (
            "Inspect or answer one exact Guarded request/revision; returns viewer/CLI fallback when host elicitation is unavailable.",
            json!({"oneOf": guarded_interaction_schemas()}),
            ToolBehavior::AdditiveClosed,
    ),
}
