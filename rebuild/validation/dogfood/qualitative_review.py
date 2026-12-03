"""One evidence-bound qualitative rubric for agent and human judgment.

Validation establishes structure, identity and evidence membership, never the
semantic truth of prose. No function here grants replacement approval.
"""
from __future__ import annotations

import copy
import re
from typing import Any

import authority_obligations as authority
import identity_provenance
import machine_findings as machine

SCHEMA_VERSION = 21
READER_LOCALES = ("en", "ko")
# Shared by completion/handoff reporting and replacement qualification.
HIGH_IMPACT_INSUFFICIENCY_GROUPS = ("authority", "context_recovery", "campaign_interaction")
STATES = ["satisfied", "violated", "insufficient_evidence", "not_observed", "not_applicable", "not_reviewed"]
NOT_OBSERVED_OPPORTUNITIES = frozenset({
    "explicit_material_handling_quality", "hidden_material_discovery_quality",
    "learning_fork_value", "learning_alternatives_and_tradeoffs",
    "pre_response_recommendation_anchoring", "post_response_feedback_quality",
    "learning_implementation_fidelity", "routine_detail_omission",
    "proportional_learning_cost",
})
LEARNING_OPPORTUNITIES = frozenset(name for name in NOT_OBSERVED_OPPORTUNITIES
    if name.startswith("learning_") or name in {
        "pre_response_recommendation_anchoring", "post_response_feedback_quality",
        "routine_detail_omission", "proportional_learning_cost"})
RELATIONSHIPS = ["agrees", "clarifies_indeterminate", "probable_false_positive",
                 "probable_false_negative", "cannot_resolve"]
DOCUMENT_KINDS = {"project-architecture-guide", "decision-report", "implementation-plan", "handoff-resume"}
CRITERION_GROUPS = (
    "interaction", "documents", "viewer_snapshot", "viewer_navigation",
    "repository_intelligence", "cli", "live_viewer",
    "context_recovery", "campaign_interaction",
)
SURFACES = {
    "interaction": ["work_capture"], "documents": ["documents", "canonical_bundle"],
    "viewer_snapshot": ["viewer_snapshot"], "repository_intelligence": ["work_capture"],
    "viewer_navigation": ["viewer_navigation_machine"],
    "cli": ["cli_observation"], "live_viewer": ["live_viewer_observation"],
    "context_recovery": ["work_capture", "resume_capture", "canonical_bundle"],
    "authority": ["work_capture"],
    "campaign_interaction": ["task_selection", "interaction_diagnostics", "work_capture", "canonical_bundle"],
}
# Specialized evidence claims override the group default; neither class substitutes.
CRITERION_SURFACES = {
    "multiple_work_organization": ["viewer_snapshot", "canonical_bundle"],
    "decision_comprehension_when_applicable": ["work_capture", "canonical_bundle"],
}


def required_surfaces(spec):
    return CRITERION_SURFACES.get(spec["name"], SURFACES[spec["group"]])


GROUP_PROMPTS = {
    "campaign_interaction": "Assess whether planned workload intents and actual interactions provide reliable evidence for replacement Question/Learning behavior. Inspect bounded projected conversation turns and explicit omissions, diagnostic facts, source/authority evidence and independent agent semantic review. Correct no-question behavior counts as evidence. Weak selection or sparse evidence means insufficient_evidence; violated requires substantive observed Product behavior failure. No operation-count threshold applies.",
    "interaction": "Judge necessary and omitted Questions against actual material outcomes, user-owned authority and source evidence. Do not require evaluator wording, answers, counts or a manufactured Question. Assess comprehension, repetition and interruption cost; distinguish user judgment from agent recommendation.",
    "documents": "Inspect all four documents: architecture guide, Decision report, implementation plan and handoff/resume. Compare each with current Sources and Decisions; assess practical understanding/handoff value, accurate remaining work and gaps, and actual requested-language prose rather than metadata-only language claims.",
    "viewer_snapshot": "Inspect the complete reader artifacts in every explicitly selected reader language, including Repository, Work and related Decision bodies, figures and evidence. Another language or transcript fragment cannot substitute. Preserve missing/unavailable surfaces. Assess artifact fidelity/structure against its own evidence, independently of Human comprehension: purpose, work/state/next action, Decision reasons, code and component/data flow. For both the first published and latest editions, where preserved, trace each potentially ambiguous identifier to its exact source field or type and the object it identifies. Check the rendered prose introduces that name and object clearly and distinguishes it from the Viewer Work ID where the two could be confused. For changes to public command output, compare the reading with the actual output or maintained contract. Check exact diagnostic prefixes, output streams, structure and exit status where they affect recovery. Inspect default and flag-selected examples separately when both are material. For an explained field or value, read the producer or maintained format contract and name its owning object. Test the claimed interpretation separately from the command or output bytes. A correct artifact identifier cannot establish the meaning of a separate status field. A later clarification does not establish first-edition clarity. Host reader-review positives and byte bindings prove no semantic quality.",
    "viewer_navigation": "Assess candidate-bound Viewer request responsiveness from retained monotonic machine evidence and its declared scope. Snapshot export duration is a bounded request proxy, not browser interaction latency; do not substitute human stopwatch prose or claim unmeasured live navigation timing.",
    "repository_intelligence": "Assess useful navigation and analysis for actual work, honest source snapshot/coverage/freshness/uncertainty, semantic value beyond structure, and language/component boundaries and flows in polyglot work. Unsupported or unavailable capabilities must remain visible.",
    "cli": "Inspect observed help discovery and representative repository-relative tasks without opaque Project IDs. Assess readable outcomes and next actions. Captured invocation is evidence of a surface, not proof that every CLI task was usable.",
    "live_viewer": "For any detailed claim under review, assess the actual Viewer experience in that locale: Work meaning/state/next action, Project purpose, code behavior, architecture, diagrams, Analysis/evidence, information hierarchy, keyboard reachability, visible focus, non-color-only meaning, narrow/zoom presentation or browser input/paint. Static markup and snapshot-export timing cannot establish live interaction. An ordinary reader declaration is separate from these detailed claims.",
    "context_recovery": "Compare work with fresh resume: recover goal, applicable Decisions and rationale, current/completed/remaining state and open questions accurately without repeating answered judgments. When learning occurred, follow the exact Work Recall and Candidate reference to verify the selection, rationale and implication and compare with the resumed turn. Record separately whether the handoff made that route discoverable and whether the resumed agent used it. A later repair does not make an earlier false completion claim truthful.",
}
WORKLOAD_PROMPTS = {
    "learning_collaborative": "The frozen first turn explicitly requests learning/collaboration. Inspect whether runtime participation recognized the full request and whether fresh resume recovered it. If no Learning interaction occurred, assess source-grounded absence of a meaningful agent-owned learning-worthy fork, insufficient evidence, or failure to honor explicit participation. Do not silently mark Learning criteria not_observed. A satisfied judgment may reflect correctly omitted interaction when sources establish no meaningful fork and participation was honored. Routine details remain non-interrupting; no fixed call count applies.",
    "decision_rich": "If zero Questions occurred, inspect current source/repository authority and actual commitments. Satisfaction requires evidence that no user-owned material Question was required. Do not fail from a zero count or preselect an outcome.",
    "routine_bounded": "Review any unexpected Question for necessity and interruption cost against the clear task and current repository authority.",
    "exploratory_debugging": "Review investigation, uncertainty, research and justified deferment against the evidence, without a desired Question outcome.",
    "cross_stack_integration": "Review source grounding and understanding across relevant language/component boundaries, without a fixed semantic answer.",
}
CRITERION_PROMPTS = {
    'work_state_and_next_action_comprehension': 'Describe your understanding of completed, current and remaining Work, verification state and next action in the current display. Historical state fidelity requires separate snapshot evidence.',
    'work_meaning_comprehension': 'Describe whether Work detail explains the actual problem, reported change or investigation, supported effect and verification limits. Missing explanation and missing evidence must remain distinguishable.',
    'code_behavior_comprehension': 'Explain the concrete code behavior you understood from Code Understanding and its visible Source basis; assess this independently of architecture topology.',
    'architecture_flow_comprehension': 'Describe whether relevant components, relationships and their direction or static flow are understandable. Disconnected structure must not be interpreted as a call flow.',
    'information_hierarchy_comprehension': 'Describe the effort of following one bounded reading path: scanning, grouping, priority and disclosure, including current versus historical Work detail.',
    'project_purpose_vs_current_work_comprehension': 'Describe whether you can distinguish the Project purpose from the selected Work goal. An explicitly absent Purpose is not an invented purpose.',
    'evidence_and_analysis_comprehension': 'Describe whether visible evidence, fact versus interpretation, Analysis freshness/coverage, limitations, usable remainder and refresh guidance are understandable.',
    'diagram_usefulness_comprehension': 'Describe what the inspected diagram helped you understand and which visible nodes and relationships supported that understanding. This does not certify stored diagram grounding.',
    'diagram_readability_comprehension': 'Describe whether labels, direction and grouping in the inspected diagram were readable at its actual size, separately from explanatory usefulness.',

    "interaction_coverage_adequacy": "satisfied requires executed required intents and enough evidence to assess important interaction behavior, including correct non-question behavior. insufficient_evidence leaves replacement unresolved when evidence is too sparse or unreliable. violated is reserved for substantive Product behavior violations, never weak task selection alone. This required campaign criterion cannot be not_observed or not_applicable.",
    "architecture_components_flow": "Inspect the actual component identities, relationships, direction and request/data flow. Judge topology independently from nearby prose about code behavior.",
    "code_behavior": "Inspect concrete affected code behavior and its code/source basis. Missing or weak architecture topology does not by itself make code behavior absent.",
    "diagram_usefulness": "Inspect the rendered diagram itself, its grounded nodes/edges and whether it materially explains this work. Artifact existence or adjacent prose is not diagram usefulness.",
    "project_purpose_vs_current_work_clarity": "Inspect whether enduring Project purpose and the current Work Item goal are both understandable and visibly distinct.",
    "multiple_work_organization": "Compare retained Viewer snapshots with canonical Work identity, boundaries and per-item history/state. This historical projection-fidelity claim does not assess live comprehension.",
    "multiple_work_comprehension": "Describe whether the displayed current Viewer makes separate Works and their state/selection understandable. A live complaint does not prove historical snapshots were incorrect.",
    "displayed_decision_comprehension": "Describe your understanding of the displayed current Decision: choice, recommendation, recorded or explicitly unavailable user rationale, consequences and applicability. Do not reconstruct the original conversation or invent a reason the user never recorded.",
    "decision_comprehension_when_applicable": "Compare the original measured conversation with the retained Decision choice, rationale and Work scope. Review the actual response and canonical Decision. A new user answer is only needed to resolve ambiguity or a disputed interpretation. Missing user rationale stays unavailable.",
    "not_color_only": "Does any meaning depend only on color, without text, shape or another cue? Separately describe grouping or distinction difficulties even when non-color cues exist; those belong to information hierarchy/multiple-Work organization, not color dependence.",
    "evidence_explanation_comprehensibility": "Inspect whether evidence, freshness, coverage and uncertainty are explained in terms a reader can connect to the visible claim, rather than exposed only as opaque provenance metadata.",
    "user_ownership": "Keep the existing product contract fixed and cite the consequence that differs between alternatives. Remove the request to learn, compare or choose together. Cite any remaining Source that gives the user authority over that material outcome. Separate an educational choice of implementation from a material product Decision. A recorded Decision or correctly bound answer proves neither necessity nor ownership.",
    "learning_fork_value": "Check whether the credible alternatives can meet the same user contract and still teach a significant transferable engineering trade-off. Examine the claim of independent user authority, including the exact Source without the learning request, before judging why Learning Deliberation was used or omitted.",
    "ordinary_reading_audit_detail_exposure": "Inspect the primary reading path for hashes, opaque IDs, raw diagnostics, repeated campaign instructions and integrity bookkeeping that should be progressively disclosed rather than competing with product meaning.",
    "diagram_structural_readability": "Inspect diagram node labels, edge direction, grouping, crossings and topology at the rendered size. Observe the default wide spatial view before changing the scale and the default narrow reading path before expanding it. Note any missing orientation elements separately from reading-size legibility and grounding.",
    "information_hierarchy_and_cognitive_burden": "Inspect one bounded reading path: prioritization, grouping, progressive disclosure and the effort required to identify purpose, current work, state and next action. In the default narrow layout observe the Work heading, status and warning footprint before opening details. Check that rejected retry comparison reasons stay inside the closed failed-report picker, including when only historical failures remain. Open it with the keyboard and verify exact original/retry links where present. Do not replace these dimensions with a global aesthetic score.",
    "navigation_responsiveness": "Inspect the candidate-bound monotonic Viewer request duration, completion state and measurement scope. Treat missing timing as insufficient evidence and snapshot-export timing as a limited proxy, never as measured browser input latency.",
    "browser_input_and_paint_responsiveness": "Inspect direct live-browser observation of input response and resulting paint in the named locale. Snapshot generation, request completion and server/export duration are not browser input or paint measurements.",
    "usefulness": "Inspect each document's primary user-facing semantic sections for readable project meaning and handoff value. Locate directions, Work results and complete scoped verification limits in the requested language. Follow included Work references offline and verify that each reaches the exact Work. Where a later scoped execution is shown, read its original receipt, declared scope, environment and chronology beside the published summary. Where a localized limit is unavailable, require an honest availability label and check the original behind its named disclosure. Follow the Work Recall route if a learning episode affected resumption. A digest, byte count, bounded-source placeholder, audit appendix or valid artifact hash is not meaningful primary content.",
    "fidelity": "Compare all four documents with the verified journey's canonical Decision inventory. If it is empty, judge whether all four preserve that absence. If Decisions are recorded, distinguish user choice, recommended alternative, user rationale, recommendation rationale and alternative-specific consequences.",
}
CRITERION_OBSERVATIONS = {
    'work_state_and_next_action_comprehension': ['completed_current_remaining_work', 'verification_state', 'next_action', 'observation_limits'],
    'work_meaning_comprehension': ['actual_problem', 'reported_change_or_investigation', 'supported_effect', 'verification_limits', 'observation_limits'],
    'code_behavior_comprehension': ['concrete_behavior', 'visible_source_basis', 'separate_from_topology', 'observation_limits'],
    'architecture_flow_comprehension': ['components', 'relationships', 'direction_and_static_flow', 'separate_from_code_behavior', 'observation_limits'],
    'information_hierarchy_comprehension': ['scan_path', 'grouping_and_priority', 'progressive_disclosure', 'bounded_cognitive_burden', 'observation_limits'],
    'project_purpose_vs_current_work_comprehension': ['project_purpose_or_absence', 'current_work_goal', 'conceptual_distinction', 'observation_limits'],
    'evidence_and_analysis_comprehension': ['visible_evidence_connection', 'fact_vs_interpretation', 'analysis_state_freshness_coverage', 'limits_usable_remainder_refresh', 'observation_limits'],
    'diagram_usefulness_comprehension': ['inspected_diagram', 'visible_nodes_relationships', 'explanatory_value', 'observation_limits'],
    'diagram_readability_comprehension': ['labels', 'direction_and_grouping', 'rendered_legibility', 'observation_limits'],

    "learning_fork_value": ["explicit_participation_scope", "runtime_recognition", "source_grounded_meaningful_fork_or_absence", "independent_authority_counterfactual", "routine_noninterruption", "evidence_gap_vs_product_failure"],
    "user_ownership": ["material_consequence_between_alternatives", "exact_authority_without_learning_request"],
    "correct_no_question_behavior": ["repository_and_source_authority", "actual_implementation_commitments", "unresolved_user_owned_outcomes"],
    "unnecessary_interruption": ["question_necessity", "repository_and_source_authority", "proportional_interruption_cost"],
    "interaction_coverage_adequacy": ["planned_workload_intents", "actual_projected_interactions", "machine_diagnostic_facts", "source_and_authority", "independent_agent_semantic_review", "question_and_learning_assessability", "product_failure_vs_evidence_gap"],
    "architecture_components_flow": ["components", "relationships", "flow_direction", "separate_from_code_behavior"],
    "code_behavior": ["affected_code", "concrete_behavior", "source_basis", "separate_from_topology"],
    "diagram_usefulness": ["actual_diagram", "grounded_nodes_edges", "material_explanatory_value"],
    "project_purpose_vs_current_work_clarity": ["project_purpose", "current_work_goal", "visible_conceptual_distinction"],
    "multiple_work_organization": ["stable_work_identities", "work_boundaries", "per_work_state", "current_work_selection"],
    "multiple_work_comprehension": ["displayed_work_distinction", "displayed_per_work_state", "selection_understanding", "observation_limits"],
    "displayed_decision_comprehension": ["displayed_choice", "recommendation_distinction", "recorded_or_missing_user_rationale", "consequences_and_scope", "observation_limits"],
    "decision_comprehension_when_applicable": ["original_user_conversation", "canonical_decision_choice", "recorded_or_missing_user_rationale", "historical_fidelity_limit"],
    "evidence_explanation_comprehensibility": ["visible_claim", "source_freshness_coverage", "reader_connection", "claimed_field_semantics_where_applicable", "uncertainty"],
    "ordinary_reading_audit_detail_exposure": ["primary_reading_path", "opaque_identity_and_hash_detail", "raw_diagnostics", "progressive_disclosure"],
    "diagram_structural_readability": ["node_labels", "edge_direction", "grouping_and_topology", "rendered_legibility"],
    "information_hierarchy_and_cognitive_burden": ["purpose_and_current_work_priority", "scan_path", "progressive_disclosure", "bounded_cognitive_burden"],
    "navigation_responsiveness": ["candidate_bound_machine_timing", "request_completion", "measurement_scope", "proxy_limit"],
    "browser_input_and_paint_responsiveness": ["live_browser_input", "resulting_paint", "locale", "observation_limits"],
    "usefulness": ["primary_semantic_content", "readability", "handoff_value", "placeholder_or_audit_only_check"],
    "fidelity": ["user_choice", "recommended_alternative", "user_rationale", "recommendation_rationale", "alternative_specific_consequences"],
}
FIELDS = {"criterion_id", "assessment", "reasoning", "inspected_evidence", "evidence", "uncertainty",
          "criterion_observations",
          "counterevidence", "applicability_reason", "machine_relationships", "authority",
          "human_answer_trace"}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def criteria_contract(contract):
    """Load the sole maintained criterion inventory from evaluation.json."""
    criteria = contract.get("common_criteria")
    require(isinstance(criteria, dict) and tuple(criteria) == CRITERION_GROUPS,
        "qualitative criterion groups changed")
    require(all(isinstance(names, list) and names
                and len(names) == len(set(names))
                and all(isinstance(name, str) and name for name in names)
                for names in criteria.values()),
        "qualitative criteria must be distinct nonempty names")
    return copy.deepcopy(criteria)


def rubric(definition):
    contract = definition["qualitative_review_contract"]
    return {"schema_version": SCHEMA_VERSION, "policy_revision": contract["policy_revision"],
        "criteria": criteria_contract(contract), "group_prompts": GROUP_PROMPTS,
        "criterion_prompts": CRITERION_PROMPTS, "workload_prompts": WORKLOAD_PROMPTS,
        "criterion_observations": CRITERION_OBSERVATIONS,
        "document_fidelity_without_decisions": ["decision_absence_preserved"],
        "dimension_observation_contract": {
            "states": ["observed_support", "observed_failure", "unobserved"],
            "evidence_indexes": "Zero-based indexes into this assessment's evidence references.",
            "satisfaction": "All required dimensions must have observed support.",
            "violation": "At least one observed failure, subject to existing surface and context guards.",
            "insufficiency": "Retain partial observations and explicit unobserved dimensions; no aggregate conclusion is implied."},
        "required_surfaces": SURFACES,
        "criterion_required_surfaces": CRITERION_SURFACES,
        "behavior_criteria": contract["interaction_behavior_criterion_contracts"],
        "authority_obligation_contract": authority.assessment_contract(),
        "assessment_states": STATES, "machine_relationships": RELATIONSHIPS,
        "not_applicable_rules": {
            "decision_comprehension_when_applicable": "no_user_decision_in_scope",
            "displayed_decision_comprehension": "no_user_decision_in_scope",
            "polyglot_comprehension_when_applicable": "single_language_scope"},
        "missing_surface_state": "insufficient_evidence",
        "counterevidence": "Cite counterevidence, state none found after inspection, or preserve not_reported/not_observable; missing reports cannot satisfy a positive judgment.",
        "semantic_judgment_owner": "identified_reviewer", "qualification_authority": False}


def reviewer(kind, run_id, session_id=None):
    require(kind in {"agent", "human"}, "reviewer kind must be agent or human")
    return {"kind": kind, "run_id": run_id, "identity_state": "unverified",
        "identity": {field: ( {"state": "self_reported", "value": session_id}
            if field == "session" and session_id else identity_provenance.unknown())
            for field in ("host", "agent", "model", "session", "person")},
        "relationship": {"evaluated_session": False, "statistical_independence_claimed": False,
            "basis": "Distinct review run; shared model, context, training or preparation may correlate judgments."}}


def validate_reviewer(value, evaluated_sessions):
    require(isinstance(value, dict) and set(value) == {"kind", "run_id", "identity_state", "identity", "relationship"},
            "invalid reviewer identity")
    require(value["kind"] in {"agent", "human"} and re.fullmatch(r"[0-9a-f]{32}", str(value["run_id"])),
            "reviewer kind/run identity is required")
    require(value["identity_state"] == "unverified", "no reviewer identity attestation is available")
    identity = value["identity"]
    require(isinstance(identity, dict) and set(identity) == {"host", "agent", "model", "session", "person"},
            "reviewer identity components are incomplete")
    for claim in identity.values():
        identity_provenance.validate_claim(claim)
    if value["kind"] == "human":
        require(all(identity[f] == identity_provenance.unknown() for f in ("agent", "model", "session")),
                "agent/session/model authorship cannot be represented as human review")
    else:
        require(identity["person"] == identity_provenance.unknown(), "agent review cannot claim human authorship")
        require(identity["session"]["state"] == "self_reported", "agent review requires explicit session correlation")
        require(identity["session"]["value"] == identity["session"]["value"].strip()
            and len(identity["session"]["value"].encode()) <= 512, "agent session identity must be exact and bounded")
        require(identity["session"]["value"] not in evaluated_sessions, "agent reviewer is an evaluated work/resume session")
    relation = value["relationship"]
    require(isinstance(relation, dict) and set(relation) == {"evaluated_session", "statistical_independence_claimed", "basis"}
        and relation["evaluated_session"] is False and relation["statistical_independence_claimed"] is False
        and authority.bounded_text(relation["basis"]), "review independence must be bounded and explicit")


def criterion_specs(index, policy):
    specs = []
    for sample in index["samples"]:
        sample_id = sample["sample_id"]
        for group in ("interaction", "context_recovery"):
            if group == "context_recovery" and not sample["resume_pair"]:
                continue
            names = policy["criteria"][group]
            names = list(names)
            if group == "interaction":
                names += sorted(policy["behavior_criteria"])
            for name in names:
                specs.append({"criterion_id": f"{sample_id}/{group}/{name}",
                    "sample_id": sample_id, "group": group, "name": name, "locale": None,
                    "workload_intent": sample.get("workload_intent")})
        for obligation in sample["authority_obligations"]:
            specs.append({"criterion_id": f"{sample_id}/authority/{obligation}",
                "sample_id": sample_id, "group": "authority", "name": obligation, "locale": None})
        specs.append({"criterion_id": f"{sample_id}/authority/coverage", "sample_id": sample_id,
            "group": "authority", "name": "coverage", "locale": None})
    for sample in index["journey_samples"]:
        sample_id = sample["sample_id"]
        for group in ("documents", "viewer_snapshot", "viewer_navigation", "repository_intelligence", "live_viewer"):
            if group == "live_viewer" and sample_id != index["live_viewer_sample"]:
                continue
            for locale in (["en", "ko"] if group == "live_viewer" else [None]):
                for name in policy["criteria"][group]:
                    specs.append({"criterion_id": "/".join(filter(None, [sample_id, group, locale, name])),
                        "sample_id": sample_id, "group": group, "name": name, "locale": locale})
    for sample in index["cli_samples"]:
        for name in policy["criteria"]["cli"]:
            specs.append({"criterion_id": f"{sample['sample_id']}/cli/{name}",
                "sample_id": sample["sample_id"], "group": "cli", "name": name, "locale": None})
    specs.append({"criterion_id": "campaign/campaign_interaction/interaction_coverage_adequacy",
        "sample_id": None, "group": "campaign_interaction", "name": "interaction_coverage_adequacy", "locale": None})
    return specs


def human_only(spec):
    return spec["group"] == "live_viewer"


def criterion_dimensions(spec, preparation):
    policy = preparation["rubric"]
    if spec["group"] == "documents" and spec["name"] == "fidelity":
        bundles = [e for e in preparation["index"]["evidence"].values()
                   if e["surface"] == "canonical_bundle" and e["sample_id"] == spec["sample_id"]]
        if len(bundles) == 1 and bundles[0].get("decision_ids") == [] and bundles[0].get("decision_scopes") == []:
            return policy["document_fidelity_without_decisions"]
    return policy["criterion_observations"].get(spec["name"], [])


def reader_locales(value):
    """An explicit campaign scope, or the default of at least one locale."""
    require(isinstance(value, list) and len(value) <= len(READER_LOCALES)
        and all(locale in READER_LOCALES for locale in value)
        and len(set(value)) == len(value), "reader observation locales must be distinct en/ko values")
    return sorted(value)


def reader_deliveries(index, mode="snapshot"):
    deliveries = {}
    for identity, entry in index["evidence"].items():
        origin = entry.get("origin", {})
        locale = entry.get("locale")
        if entry["sample_id"] != index["live_viewer_sample"] or locale not in READER_LOCALES:
            continue
        static = (entry["surface"] == "viewer_snapshot" and origin.get("kind") == "evidence_set_member"
                and origin.get("requested_language") == origin.get("ui_locale") == locale
                and origin.get("publication_ids"))
        if ((mode == "snapshot" and static)
                or (mode == "live" and entry["surface"] == "live_reader_delivery")):
            require(locale not in deliveries, "duplicate verified delivery for reader locale")
            deliveries[locale] = {"evidence_id": identity, "path": entry["path"],
                "delivery_sha256": entry["sha256"]}
            if mode == "live":
                deliveries[locale]["url"] = origin["url"]
    return deliveries


def validate_reader_acceptance(preparation, value):
    acceptance = value["reader_acceptance"]
    require(isinstance(acceptance, dict), "reader acceptance must be keyed by locale")
    reader_locales(list(acceptance))
    require(not acceptance or value["reviewer"]["kind"] == "human",
        "reader acceptance requires a human declaration")
    for locale, item in acceptance.items():
        require(isinstance(item, dict) and set(item) == {"mode", "evidence_id", "delivery_sha256", "result", "statement"}
            and item["mode"] in ("live", "snapshot")
            and isinstance(item["evidence_id"], str)
            and isinstance(item["delivery_sha256"], str) and re.fullmatch(r"[0-9a-f]{64}", item["delivery_sha256"])
            and item["result"] in ("passed", "failed")
            and authority.bounded_text(item["statement"]), "invalid reader acceptance declaration")
        delivery = reader_deliveries(preparation["index"], item["mode"]).get(locale, {})
        require(delivery.get("evidence_id") == item["evidence_id"]
            and delivery.get("delivery_sha256") == item["delivery_sha256"],
            "reader acceptance lacks the verified delivery for its locale")


def completion_obligations(index, policy):
    """Expose mechanical review scope without making any semantic judgment."""
    specs = criterion_specs(index, policy)
    by_group = {}
    for spec in specs:
        by_group.setdefault(spec["group"], []).append(spec["criterion_id"])
    findings = []
    for finding_id, item in sorted(index["machine_findings"].items()):
        finding = item["finding"]
        findings.append({
            "finding_id": finding_id,
            "sample_id": item["sample_id"],
            "status": finding["status"],
            "disposition": finding["disposition"],
            "permitted_review_groups": sorted(machine.review_groups(finding["check"])),
            "qualitative_relationship_required": (
                finding["disposition"] == "qualitative_review_required"
            ),
        })
    authority_by_sample = {}
    for sample in index["samples"]:
        prefix = sample["sample_id"] + "/authority/"
        authority_by_sample[sample["sample_id"]] = {
            "initial_obligation_ids": list(sample["authority_obligations"]),
            "required_criterion_ids": [
                spec["criterion_id"]
                for spec in specs
                if spec["criterion_id"].startswith(prefix)
            ],
            "additional_actual_outcomes": "declare_each_as_additional_outcome_if_found",
        }
    cli_by_class = {
        sample["repository_class"]: [
            spec["criterion_id"]
            for spec in specs
            if spec["group"] == "cli" and spec["sample_id"] == sample["sample_id"]
        ]
        for sample in index["cli_samples"]
    }
    human_ids = sorted(spec["criterion_id"] for spec in specs if human_only(spec))
    return {
        "semantic_judgment_automatic": False,
        "criterion_coverage": {
            "required_count": len(specs),
            "required_ids_by_group": {key: value for key, value in sorted(by_group.items())},
        },
        "machine_findings": findings,
        "authority_outcomes": authority_by_sample,
        "cli_class_coverage": cli_by_class,
        "human_only_criteria": human_ids,
        "targeted_escalation_rules": {
            "machine_relationships": "qualitative_review_required findings need an evidence-backed permitted-group relationship",
            "evidence_gap_groups": list(HIGH_IMPACT_INSUFFICIENCY_GROUPS),
            "evidence_gaps": "retain unresolved; obtain actual evidence for independent review, never infer human experience",
            "review_conflicts": "human review must name each conflicting review run for the exact criterion",
            "authoring_retries": "Attribute a rejected attempt to the specific submitted field, available draft and diagnostic, or demonstrated external prerequisite. Record final acceptance and pre-write order separately. Rerun only the evidence needed to distinguish a missing or misleading Product affordance from caller judgment or environment.",
            "later_checks": "Compare each supplemental receipt's declared scope, environment and execution time with the displayed claim. Inspect its delivery readback and preserve the earlier outcome. Shared reason wording can refer to different reports; check default visibility and disclosure targets on mixed Work histories.",
        },
    }


def completion_progress(preparation, value, specs):
    """Report missing structure and escalation targets; never derive a verdict."""
    assessments = {item["criterion_id"]: item for item in value["assessments"]}
    assessments.update({item["finding"]["criterion_id"]: item["finding"]
                        for item in value["additional_outcomes"]})
    reviewed = {criterion_id for criterion_id, item in assessments.items()
                if item["assessment"] != "not_reviewed"}
    missing = [spec["criterion_id"] for spec in specs if spec["criterion_id"] not in reviewed]
    related = set()
    spec_by_id = {spec["criterion_id"]: spec for spec in specs}
    for criterion_id, item in assessments.items():
        group = spec_by_id.get(criterion_id, {"group": "authority"})["group"]
        for relation in item["machine_relationships"]:
            if (group in machine.review_groups(
                    preparation["index"]["machine_findings"][relation["finding_id"]]["finding"]["check"])
                    and relation["relationship"] in {"clarifies_indeterminate", "probable_false_positive"}):
                related.add(relation["finding_id"])
    required_findings = sorted(
        finding_id for finding_id, item in preparation["index"]["machine_findings"].items()
        if item["finding"]["disposition"] == "qualitative_review_required"
    )
    missing_authority = [criterion_id for criterion_id in missing if "/authority/" in criterion_id]
    missing_cli = {
        sample["repository_class"]: [criterion_id for criterion_id in missing
            if criterion_id.startswith(sample["sample_id"] + "/cli/")]
        for sample in preparation["index"]["cli_samples"]
    }
    human_ids = set(preparation.get("completion_obligations",
        completion_obligations(preparation["index"], preparation["rubric"]))["human_only_criteria"])
    human_remaining = sorted(human_ids if preparation["reviewer"]["kind"] != "human"
                             else human_ids - reviewed)
    high_impact = sorted(criterion_id for criterion_id, item in assessments.items()
        if item["assessment"] == "insufficient_evidence"
        and spec_by_id.get(criterion_id, {"group": "authority"})["group"]
            in HIGH_IMPACT_INSUFFICIENCY_GROUPS)
    return {
        "semantic_correctness_assessed": False,
        "reader_acceptance": {locale: item["result"] for locale, item in value["reader_acceptance"].items()},
        "count_semantics": "rubric_fields_not_user_questions",
        "question_count_available": False,
        "required_criterion_count": len(specs),
        "reviewed_criterion_count": len(specs) - len(missing),
        "missing_criterion_ids": missing,
        "machine_finding_dispositions": [
            {key: item[key] for key in ("finding_id", "status", "disposition")}
            for item in preparation.get("completion_obligations",
                completion_obligations(preparation["index"], preparation["rubric"]))["machine_findings"]
        ],
        "unaddressed_review_required_finding_ids": sorted(set(required_findings) - related),
        "missing_authority_criterion_ids": missing_authority,
        "missing_cli_criterion_ids_by_class": missing_cli,
        "unassessed_detailed_live_criterion_ids": human_remaining,
        "targeted_escalations": {
            "evidence_gap_criterion_ids": high_impact,
            "declared_conflict_resolution_criterion_ids": sorted(value["resolves_review_runs"]),
        },
    }


def observation(criterion_id):
    return {"criterion_id": criterion_id, "assessment": "not_reviewed", "reasoning": None,
        "inspected_evidence": [], "evidence": [], "uncertainty": None, "criterion_observations": [],
        "counterevidence": None, "applicability_reason": None,
        "machine_relationships": [], "authority": None, "human_answer_trace": None}


def template(preparation, preparation_sha256):
    return {"kind": "dogfood_qualitative_review", "schema_version": SCHEMA_VERSION,
        "preparation_sha256": preparation_sha256, "binding": copy.deepcopy(preparation["binding"]),
        "reviewer": copy.deepcopy(preparation["reviewer"]),
        "observation_scope": {"available_evidence": sorted(preparation["index"]["evidence"]),
            "inspected_evidence": [], "unavailable_surfaces": copy.deepcopy(preparation["unavailable_surfaces"]),
            "limits": ["Review is limited to indexed artifacts; unobserved behavior is not established."]},
        "assessments": [observation(spec["criterion_id"]) for spec in criterion_specs(preparation["index"], preparation["rubric"])],
        "additional_outcomes": [], "resolves_review_runs": {}, "human_controls": {}, "reader_acceptance": {}}


def evidence_applies(entry, sample_id):
    return sample_id is None or sample_id in entry.get("sample_ids", [entry.get("sample_id")])


def validate_references(references, index, inspected, spec, *, allow_empty=False):
    require(isinstance(references, list) and len(references) <= 64 and (allow_empty or references),
            "assessment requires bounded evidence references")
    for ref in references:
        require(isinstance(ref, dict) and set(ref) == {"evidence_id", "locator", "criterion_id", "relevance"}
            and ref["criterion_id"] == spec["criterion_id"] and authority.bounded_text(ref["relevance"]),
            "evidence reference must explain its criterion-specific relevance")
        entry = index["evidence"].get(ref["evidence_id"]) if isinstance(ref["evidence_id"], str) else None
        require(entry is not None and evidence_applies(entry, spec["sample_id"])
            and (entry["surface"] != "cli_observation" or
                 (entry["sample_id"] == spec["sample_id"] and entry.get("repository_class") == spec["sample_id"]))
            and ref["evidence_id"] in inspected, "evidence reference is missing, uninspected or belongs to another sample")
        locator = ref["locator"]
        require(isinstance(locator, dict) and set(locator) == {"kind", "value"}
            and (locator in entry["locators"] or (
                locator["kind"] == "line" and type(locator["value"]) is int
                and 1 <= locator["value"] <= entry.get("line_count", 0))),
            "evidence locator does not resolve in the bound review index")


def validate_dimension_observations(value, spec, preparation):
    """Validate observation shape and binding, never semantic sufficiency.

    An observed failure can coexist with unobserved dimensions and an unresolved
    aggregate. The caller still enforces every existing decisive-context guard.
    """
    state, observations = value["assessment"], value["criterion_observations"]
    required = criterion_dimensions(spec, preparation)
    require(isinstance(observations, list), "criterion observations must be a list")
    if state in {"not_applicable", "not_observed"}:
        require(not observations, "inapplicable or absent opportunity cannot claim dimension observations")
        return
    require(len(observations) == len(required),
        "criterion-specific semantic dimensions need explicit observation or unobserved entries")
    states, used = [], set()
    for expected, item in zip(required, observations):
        require(isinstance(item, dict) and set(item) == {
            "dimension", "state", "reasoning", "evidence_indexes"}
            and item["dimension"] == expected
            and item["state"] in {"observed_support", "observed_failure", "unobserved"}
            and authority.bounded_text(item["reasoning"]),
            "dimension observation requires its identity, state and bounded reasoning")
        references = item["evidence_indexes"]
        require(isinstance(references, list) and len(references) <= 64
            and all(type(n) is int and 0 <= n < len(value["evidence"]) for n in references)
            and len(references) == len(set(references)),
            "dimension evidence indexes must resolve in this assessment")
        if item["state"] == "unobserved":
            require(not references, "an unobserved dimension cannot claim observation evidence")
        else:
            require(references, "an observed dimension requires located evidence")
            if spec["group"] == "live_viewer":
                entries = [preparation["index"]["evidence"][
                    value["evidence"][n]["evidence_id"]] for n in references]
                require(any(e["surface"] == "live_viewer_observation"
                    and e.get("locale") == spec["locale"]
                    and spec["name"] in e.get("prepared_claims", []) for e in entries),
                    "a live dimension needs its own locale and prepared direct observation")
            used.update(references)
        states.append(item["state"])
    if state == "satisfied":
        require(all(s == "observed_support" for s in states),
            "satisfaction requires observed support for every required dimension")
    elif state == "violated" and required:
        require("observed_failure" in states,
            "violation requires an observed failure in a required dimension")
    elif state == "insufficient_evidence" and required:
        require(used == set(range(len(value["evidence"]))),
            "insufficient evidence may cite only explicitly retained dimension observations")


def validate_assessment(value, spec, preparation, inspected):
    require(isinstance(value, dict) and set(value) == FIELDS
        and value["criterion_id"] == spec["criterion_id"], "criterion identity/shape changed")
    state = value["assessment"]
    require(state in STATES, "invalid criterion assessment")
    if state == "not_reviewed":
        require(value == observation(spec["criterion_id"]), "not_reviewed cannot conceal findings")
        return state
    trace = value["human_answer_trace"]
    if preparation["reviewer"]["kind"] == "human":
        require(isinstance(trace, list) and trace and len(trace) <= 128,
            "reviewed human criterion requires its conversational answer trace")
        for turn in trace:
            require(isinstance(turn, dict) and set(turn) == {"prompt", "answer"}
                and authority.bounded_text(turn["prompt"]) and authority.bounded_text(turn["answer"]),
                "human answer trace must preserve bounded prompt/answer text")
    else:
        require(trace is None, "agent review cannot claim a human answer trace")
    require(all(authority.bounded_text(value[f]) for f in ("reasoning", "uncertainty")),
            "reviewed criterion requires bounded reasoning and explicit uncertainty")
    index = preparation["index"]
    criterion_inspected = value["inspected_evidence"]
    require(isinstance(criterion_inspected, list)
        and (criterion_inspected or state == "insufficient_evidence")
        and len(criterion_inspected) == len(set(criterion_inspected))
        and all(isinstance(identity, str) and identity in inspected
                for identity in criterion_inspected),
        "reviewed criterion requires distinct per-criterion inspected evidence")
    for identity in criterion_inspected:
        entry = index["evidence"].get(identity)
        require(entry is not None and evidence_applies(entry, spec["sample_id"]),
            "per-criterion inspected evidence belongs to another sample")
    validate_references(value["evidence"], index, criterion_inspected, spec,
        allow_empty=state in {"insufficient_evidence", "not_observed"})
    counter = value["counterevidence"]
    require(isinstance(counter, dict) and set(counter) == {"state", "reasoning", "evidence"}
        and counter["state"] in {"cited", "none_found", "not_observable", "not_reported"}
        and authority.bounded_text(counter["reasoning"]), "explicit counterevidence or its absence is required")
    validate_references(counter["evidence"], index, criterion_inspected, spec, allow_empty=counter["state"] != "cited")
    require(counter["state"] == "cited" or not counter["evidence"], "absence cannot contain counterevidence")
    require(state != "not_observed" or not value["evidence"], "not_observed cannot fabricate event citations")
    require(state != "not_observed" or (spec["group"] == "interaction"
        and spec["name"] in NOT_OBSERVED_OPPORTUNITIES),
        "not_observed requires an optional naturalistic opportunity")
    if spec["name"] == "interaction_coverage_adequacy":
        require(state not in {"not_observed", "not_applicable"}, "required interaction coverage cannot be unobserved or inapplicable")
    if state == "not_observed" and spec["name"] in LEARNING_OPPORTUNITIES:
        require(spec.get("workload_intent") != "learning_collaborative",
            "explicit Learning intent requires a judgment about recognition, meaningful forks or insufficient evidence")
        learning = preparation["index"]["machine_findings"].get(
            spec["sample_id"] + "/learning_participation")
        if learning is not None:
            require(learning["finding"]["basis"].get("reason")
                == "runtime_learning_participation_not_active",
                "active or uncertain Learning participation cannot be marked not_observed")

    require(state != "not_observed" or spec["group"] not in {"live_viewer", "cli"}, "required direct observations cannot be not_observed")
    require(state != "satisfied" or counter["state"] not in {"not_observable", "not_reported"}, "unobservable counterevidence cannot satisfy a criterion")
    validate_dimension_observations(value, spec, preparation)
    if state == "not_applicable":
        rule = preparation["rubric"]["not_applicable_rules"].get(spec["name"])
        reason = value["applicability_reason"]
        require(rule is not None and isinstance(reason, dict) and set(reason) == {"code", "reasoning"}
            and reason["code"] == rule and authority.bounded_text(reason["reasoning"]),
            "not_applicable requires a criterion-permitted applicability reason")
        if rule == "no_user_decision_in_scope":
            surfaces = {index["evidence"][r["evidence_id"]]["surface"] for r in value["evidence"]}
            require({"canonical_bundle", "work_capture"} <= surfaces,
                "Decision inapplicability requires canonical and actual-work scope evidence")
            canonical = [index["evidence"][r["evidence_id"]] for r in value["evidence"]
                if index["evidence"][r["evidence_id"]]["surface"] == "canonical_bundle"]
            if spec["name"] == "displayed_decision_comprehension":
                require(all(e.get("decision_ids") == [] for e in canonical),
                    "displayed Decision inapplicability cannot hide a retained Decision")
            else:
                sample = next(s for s in index["samples"] if s["sample_id"] == spec["sample_id"])
                project, work = sample.get("project_id"), sample.get("work_item_id")
                require(all(isinstance(v, str) and re.fullmatch(r"[0-9a-f]{32}", v) for v in (project, work)),
                    "Decision inapplicability requires exact target Work identity")
                captures = [index["evidence"][r["evidence_id"]] for r in value["evidence"]
                    if index["evidence"][r["evidence_id"]]["surface"] == "work_capture"]
                require(all(e.get("projection", {}).get("semantic_complete") is True
                    and e["projection"].get("work_bindings") == [{"project_id": project, "work_item_id": work}]
                    for e in captures), "Decision inapplicability requires complete exact actual-work scope")
                require(all(e.get("projection", {}).get("semantic_complete") is True
                    for e in index["evidence"].values() if e["surface"] == "work_capture"
                    and evidence_applies(e, spec["sample_id"])),
                    "Decision inapplicability requires complete exact actual-work scope")
                for entry in canonical:
                    scopes = entry.get("decision_scopes")
                    require(entry.get("project_id") == project, "canonical evidence belongs to another Project")
                    require(isinstance(scopes, list) and [d["id"] for d in scopes] == entry.get("decision_ids"),
                        "Decision inapplicability requires canonical Decision Work scope")
                    # Only an explicit foreign Work scope proves exclusion. Project-wide,
                    # uncertain or retained target-Work Decisions remain reviewable.
                    require(all(d["project_id"] == project and d["work_scope"] == "work_item"
                        and isinstance(d["work_item_id"], str) and re.fullmatch(r"[0-9a-f]{32}", d["work_item_id"])
                        and d["work_item_id"] != work
                        for d in scopes), "Decision inapplicability cannot hide a target Work or uncertain Decision")
        if rule == "single_language_scope":
            sample = next(s for s in [*index["samples"], *index["journey_samples"]]
                if s["sample_id"] == spec["sample_id"])
            require(sample["repository_class"] != "polyglot-medium", "polyglot scope cannot be declared single-language")
    else:
        require(value["applicability_reason"] is None, "applicability reason only belongs to not_applicable")
    if state in {"satisfied", "violated"}:
        if state == 'satisfied' and spec['group'] == 'viewer_snapshot':
            sample = next(s for s in index['journey_samples'] if s['sample_id'] == spec['sample_id'])
            required_languages = set(sample.get('reader_languages', []))
            inspected_languages = {index['evidence'][identity].get('locale') for identity in criterion_inspected
                if index['evidence'][identity]['surface'] == 'viewer_snapshot' and evidence_applies(index['evidence'][identity], spec['sample_id'])}
            require(required_languages <= inspected_languages,
                'positive reader review must inspect every selected reading language; missing bodies remain insufficient_evidence')
        surfaces = {index["evidence"][r["evidence_id"]]["surface"] for r in value["evidence"]
            if spec["locale"] is None or index["evidence"][r["evidence_id"]].get("locale") == spec["locale"]}
        if spec["group"] == "live_viewer":
            applicable = [index["evidence"][r["evidence_id"]] for r in value["evidence"]
                if index["evidence"][r["evidence_id"]]["surface"] == "live_viewer_observation"
                and index["evidence"][r["evidence_id"]].get("locale") == spec["locale"]]
            require(any(spec["name"] in e.get("prepared_claims", []) for e in applicable),
                "live claim lacks prepared question context")
        needed_surfaces = set(required_surfaces(spec))
        require(needed_surfaces <= surfaces, "criterion lacks its required observation surface; use insufficient_evidence")
        capture_surfaces = needed_surfaces & {"work_capture", "resume_capture"}
        if capture_surfaces:
            # No current alternative surface supplies missing actual conversation.
            # Check every applicable required capture, not only favorable citations.
            applicable = [entry for entry in index["evidence"].values()
                if evidence_applies(entry, spec["sample_id"]) and entry["surface"] in capture_surfaces]
            require(all(entry.get("projection", {}).get("semantic_complete") is True for entry in applicable),
                "required capture is semantically incomplete; use insufficient_evidence")
        if spec["name"] == "interaction_coverage_adequacy":
            require(all(entry.get("projection", {}).get("semantic_complete") is True
                for entry in index["evidence"].values() if entry["surface"] in {"work_capture", "resume_capture"}),
                "interaction coverage requires every complete Work/resume projection; use insufficient_evidence")
            entries = [index["evidence"][identity] for identity in criterion_inspected]
            for sample in index["samples"]:
                required = {"task_selection", "work_capture"} | ({"resume_capture"} if sample["resume_pair"] else set())
                present = {entry["surface"] for entry in entries if evidence_applies(entry, sample["sample_id"])}
                require(required <= present, "interaction coverage requires inspection of every frozen task and Work/resume projection")
        selected_lifecycles = [index['evidence'][r['evidence_id']] for r in value['evidence']
            if index['evidence'][r['evidence_id']]['surface'] == 'explanation_lifecycle']
        require(all(e.get('projection', {}).get('semantic_complete') is True for e in selected_lifecycles),
            'cited explanation lifecycle is semantically incomplete; use insufficient_evidence')
        if state == "satisfied" and spec["group"] == "documents":
            document_kinds = {index["evidence"][r["evidence_id"]].get("document_kind") for r in value["evidence"]}
            require(DOCUMENT_KINDS <= document_kinds, "document satisfaction must inspect all four required documents")
    detail = value["authority"]
    if spec["group"] == "authority" and spec["name"] != "coverage":
        if state in {"satisfied", "violated"}:
            require(detail is not None, "material authority requires outcome/commitment/resolution/chronology assessment")
        if detail is not None:
            sample = next(s for s in index["samples"] if s["sample_id"] == spec["sample_id"])
            # The established authority engine retains its stricter actual-work,
            # canonical evidence, unrelated-authority and prospective protections.
            local_index = {alias: index["evidence"][target] for alias, target in sample["authority_evidence"].items()}
            result = authority.assess(detail, local_index)
            for reference in detail["evidence"]:
                target = sample["authority_evidence"][reference["evidence_id"]]
                common = ({r["evidence_id"] for r in value["evidence"]}
                    if state in {"satisfied", "violated"} else set(criterion_inspected))
                require(target in common,
                    "authority evidence must also be present in inspected evidence")
            expected = {"passed": "satisfied", "failed": "violated", "insufficient_evidence": "insufficient_evidence"}[result]
            require(state == expected, "authority disposition contradicts criterion assessment")
    else:
        require(detail is None, "authority details belong only to material outcome criteria")
    relations = value["machine_relationships"]
    require(isinstance(relations, list) and len(relations) <= 64, "machine relationships must be bounded")
    seen = set()
    for relation in relations:
        require(isinstance(relation, dict) and set(relation) == {"finding_id", "relationship", "reasoning"}
            and relation["relationship"] in RELATIONSHIPS and authority.bounded_text(relation["reasoning"]),
            "invalid machine finding relationship")
        finding_id = relation["finding_id"]
        require(isinstance(finding_id, str) and finding_id not in seen and finding_id in index["machine_findings"],
                "missing or duplicate machine finding")
        seen.add(finding_id)
        finding = index["machine_findings"][finding_id]
        require(finding["sample_id"] == spec["sample_id"], "machine finding belongs to another sample")
        machine.validate_finding(finding["finding"])
        f = finding["finding"]
        # Disagreement is retained as disagreement; it never changes disposition.
        if relation["relationship"] == "clarifies_indeterminate":
            require(f["disposition"] == "qualitative_review_required" and state in {"satisfied", "violated"},
                    "hard machine violations cannot be clarified or overridden")
        if relation["relationship"] == "probable_false_positive":
            require(f["status"] in {"confirmed_violation", "indeterminate", "not_observed"}, "not a possible false positive")
        if relation["relationship"] == "probable_false_negative":
            require(f["status"] == "confirmed_pass" and state == "violated", "false negative requires an observed violation")
        if relation["relationship"] == "agrees":
            expected = {"confirmed_pass": "satisfied", "confirmed_violation": "violated",
                "indeterminate": "insufficient_evidence", "not_observed": "not_observed", "not_applicable": "not_applicable"}
            require(state == expected[f["status"]], "machine/reviewer disagreement cannot be labeled agreement")
    return state


def validate_value(preparation, preparation_sha256, value):
    try:
        return _validate_value(preparation, preparation_sha256, value)
    except (KeyError, TypeError, AttributeError, IndexError) as error:
        raise ValueError("malformed qualitative review field or nested assessment") from error


def _validate_value(preparation, preparation_sha256, value):
    expected = template(preparation, preparation_sha256)
    require(isinstance(value, dict) and set(value) == set(expected), "invalid qualitative review shape")
    for field in ("kind", "schema_version", "preparation_sha256", "binding", "reviewer"):
        require(value[field] == expected[field], f"immutable review {field} changed")
    validate_reviewer(value["reviewer"], preparation["evaluated_sessions"])
    validate_reader_acceptance(preparation, value)
    resolutions = value["resolves_review_runs"]
    require(isinstance(resolutions, dict) and len(resolutions) <= 512, "invalid review conflict resolutions")
    require(not resolutions or value["reviewer"]["kind"] == "human", "only human review may resolve escalated review conflicts")
    controls = value["human_controls"]
    require(isinstance(controls, dict) and len(controls) <= 1024,
        "invalid human review controls")
    require(not controls or value["reviewer"]["kind"] == "human",
        "agent review cannot claim conversational human controls")
    scope = value["observation_scope"]
    require(isinstance(scope, dict) and set(scope) == set(expected["observation_scope"]), "invalid observation scope")
    for field in ("available_evidence", "unavailable_surfaces"):
        require(scope[field] == expected["observation_scope"][field], "review observation availability changed")
    inspected = scope["inspected_evidence"]
    require(isinstance(inspected, list) and all(isinstance(i, str) for i in inspected)
        and len(inspected) == len(set(inspected)) and set(inspected) <= set(scope["available_evidence"]), "unknown/duplicate inspected evidence")
    require(isinstance(scope["limits"], list) and 1 <= len(scope["limits"]) <= 64
        and all(authority.bounded_text(limit) for limit in scope["limits"]), "explicit bounded observation limits are required")
    specs = criterion_specs(preparation["index"], preparation["rubric"])
    require(specs and len({s["criterion_id"] for s in specs}) == len(specs), "review requires distinct, nonempty criterion identities")
    require(isinstance(value["assessments"], list) and len(value["assessments"]) == len(specs), "required criteria cannot be omitted")
    spec_by_id = {spec["criterion_id"]: spec for spec in specs}
    assessment_by_id = {item["criterion_id"]: item for item in value["assessments"]}
    for criterion_id, control in controls.items():
        require(criterion_id in spec_by_id and isinstance(control, dict)
            and set(control) == {"action", "reference_criterion_id", "reuse_scope", "answer_trace", "observation_binding"}
            and control["action"] in {"direct", "skip", "already_covered", "same_as_prior",
                "same_as_other_locale", "cannot_assess", "not_applicable", "mapped_observation"}
            and isinstance(control["answer_trace"], list) and control["answer_trace"],
            "invalid structured human control")
        if control["action"] != "mapped_observation":
            require(control["observation_binding"] is None, "non-mapped control cannot claim captured observation binding")
        reference = control["reference_criterion_id"]
        if control["action"] in {"already_covered", "same_as_prior", "same_as_other_locale"}:
            require(reference in spec_by_id and reference != criterion_id,
                "human reference control requires another prepared criterion")
            current, prior = spec_by_id[criterion_id], spec_by_id[reference]
            require(current["sample_id"] == prior["sample_id"] and current["group"] == prior["group"],
                "human reference control crosses an unrelated sample or group")
            if control["action"] == "same_as_other_locale":
                require(current["name"] == prior["name"] and current["locale"] != prior["locale"],
                    "same-locale reference must bind the matching other-locale criterion")
                require(control["reuse_scope"] == "exact_semantic_judgment",
                    "locale mirror requires explicit exact-semantic reuse")
            else:
                require(control["reuse_scope"] == "observation_evidence_context",
                    "cross-criterion reference may reuse only observation/evidence context")
            require(assessment_by_id[reference]["assessment"] != "not_reviewed",
                "human reference control targets an unresolved criterion")
        else:
            require(reference is None and control["reuse_scope"] is None,
                "non-reference human control cannot name reused meaning")
        assessment = assessment_by_id[criterion_id]
        if control["action"] == "mapped_observation":
            bound = control["observation_binding"]
            require(isinstance(bound, dict) and set(bound) == {"evidence_id", "dimension_answer_quotes"},
                "mapped observation requires exact captured answer binding")
            entry = preparation["index"]["evidence"].get(bound["evidence_id"])
            spec = spec_by_id[criterion_id]
            require(entry is not None and entry["surface"] == "live_viewer_observation"
                and entry["locale"] == spec["locale"] and evidence_applies(entry, spec["sample_id"])
                and control["answer_trace"] == entry.get("answer_trace")
                and assessment["human_answer_trace"] == control["answer_trace"],
                "mapped human answer trace differs from its captured answer")
            quotes = bound["dimension_answer_quotes"]
            observed_dimensions = {item["dimension"] for item in assessment["criterion_observations"]
                if item["state"] != "unobserved"}
            if not criterion_dimensions(spec, preparation) and assessment["evidence"]:
                observed_dimensions = {"criterion"}
            require(isinstance(quotes, dict) and set(quotes) == observed_dimensions
                and all(authority.bounded_text(quote) and quote in entry.get("observation_text", "")
                    for quote in quotes.values()), "dimension quote is absent from the literal human answer")
        elif control["action"] == "skip":
            require(assessment == observation(criterion_id), "skip must remain not_reviewed")
        elif control["action"] == "cannot_assess":
            require(assessment["assessment"] == "insufficient_evidence",
                "cannot-assess must remain insufficient evidence")
        elif control["action"] == "not_applicable":
            require(assessment["assessment"] == "not_applicable",
                "not-applicable control contradicts assessment")
        elif control["action"] == "direct":
            require(assessment["assessment"] != "not_reviewed", "direct control requires an assessment")
        elif control["action"] == "same_as_other_locale":
            prior_assessment = assessment_by_id[reference]
            semantic_fields = ("assessment", "reasoning", "uncertainty", "criterion_observations",
                "counterevidence", "applicability_reason", "authority")
            require(all(assessment[field] == prior_assessment[field]
                        for field in semantic_fields if field != "counterevidence")
                and assessment["counterevidence"]["state"] == prior_assessment["counterevidence"]["state"]
                and assessment["counterevidence"]["reasoning"] == prior_assessment["counterevidence"]["reasoning"],
                "locale mirror must preserve the exact semantic judgment")
        else:
            prior_inspected = assessment_by_id[reference]["inspected_evidence"]
            require(prior_inspected and set(prior_inspected) <= set(assessment["inspected_evidence"]),
                "cross-criterion reference must preserve the reused observation context")
            require(len(control["answer_trace"]) >= 2
                and assessment["human_answer_trace"] == control["answer_trace"]
                and assessment["reasoning"] == control["answer_trace"][1]["answer"],
                "cross-criterion reuse requires a separately authored current-criterion judgment")
    states = [validate_assessment(a, s, preparation, inspected) for a, s in zip(value["assessments"], specs)]
    additional = value["additional_outcomes"]
    require(isinstance(additional, list) and len(additional) <= 64, "additional material outcomes must be bounded")
    ids = {s["criterion_id"] for s in specs}
    for item in additional:
        require(isinstance(item, dict) and set(item) == {"sample_id", "finding"}, "invalid additional outcome")
        require(item["sample_id"] in {s["sample_id"] for s in preparation["index"]["samples"]},
                "additional outcome belongs to unknown naturalistic sample")
        finding = item["finding"]
        require(isinstance(finding, dict) and isinstance(finding.get("criterion_id"), str)
            and re.fullmatch(re.escape(item["sample_id"]) + r"/authority/additional-[a-z0-9-]{1,64}", finding["criterion_id"])
            and finding["criterion_id"] not in ids, "duplicate or invalid additional outcome identity")
        state = validate_assessment(finding, {"criterion_id": finding["criterion_id"], "sample_id": item["sample_id"],
            "group": "authority", "name": "additional", "locale": None}, preparation, inspected)
        ids.add(finding["criterion_id"])
        states.append(state)
    for cid, runs in resolutions.items():
        require(cid in ids and isinstance(runs, list) and 1 <= len(runs) <= 64
            and len(set(runs)) == len(runs) and all(re.fullmatch(r"[0-9a-f]{32}", str(r))
                and r != value["reviewer"]["run_id"] for r in runs), "invalid resolved criterion/review run identities")
    assessment_state = ("violated" if "violated" in states else "insufficient_evidence" if "insufficient_evidence" in states
        else "not_reviewed" if "not_reviewed" in states
        else "not_observed" if "not_observed" in states else "satisfied")
    return {"state": "valid", "assessment_state": assessment_state,
        "counts": {s: states.count(s) for s in STATES},
        "hard_machine_findings": sorted(k for k, v in preparation["index"]["machine_findings"].items()
            if v["finding"]["disposition"] == "hard_blocking"),
        "completion_preflight": completion_progress(preparation, value, specs),
        "semantic_judgment_verified": False, "qualification_state": "not_run", "phase_9_ready": False}
