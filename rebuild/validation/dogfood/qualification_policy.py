"""Single Phase 8 qualification policy, independent of technical gate execution."""
import evidence_purpose
import resource_observer
from collections import Counter
from pathlib import Path
import secrets

import evaluation_runs
from evidence_paths import decode_json_object
import machine_findings as machine
import qualitative_review as review
import review_operations as operations
from publication import publish_directory

REVISION = "replacement-qualification-18"
COVERAGE_CRITERION = "campaign/campaign_interaction/interaction_coverage_adequacy"
MULTI_WORK_CRITERION = "journey-volicord/live_viewer/en/multiple_work_comprehension"

def multi_work_criteria():
    import harness
    locales = harness.load_definition()["qualitative_review_contract"]["live_viewer_locales"]
    return [f"journey-volicord/live_viewer/{locale}/multiple_work_comprehension"
        for locale in locales]

# Direct human/user observations cannot be inferred from an agent's artifact review.
HUMAN_CRITERIA = {"live_viewer/*"}
TOPOLOGY = {
    "repository_journeys": 3,
    "work_items": 5,
    "resume_pairs": 3,
    "fresh_sessions": 8,
    "work_distribution": {"volicord": 3, "small-python": 1, "polyglot-medium": 1},
    "resume_repository_classes": ["polyglot-medium", "small-python", "volicord"],
}
EXPECTED_WORKS = {
    ("volicord", "A", "journey-volicord-work-a", True),
    ("volicord", "B", "journey-volicord-work-b", False),
    ("volicord", "C", "journey-volicord-work-c", False),
    ("small-python", "A", "journey-small-python-work-a", True),
    ("polyglot-medium", "A", "journey-polyglot-medium-work-a", True),
}
EXPECTED_JOURNEYS = {
    ("volicord", "journey-volicord", ("journey-volicord-work-a", "journey-volicord-work-b", "journey-volicord-work-c")),
    ("small-python", "journey-small-python", ("journey-small-python-work-a",)),
    ("polyglot-medium", "journey-polyglot-medium", ("journey-polyglot-medium-work-a",)),
}
STRUCTURAL_RULES = {
    "journey_project_identity", "journey_work_identity", "journey_work_history",
    "journey_relation_consistency", "journey_resume_continuity", "journey_isolation",
}


def contract():
    return {"revision": REVISION, "human_required": sorted(HUMAN_CRITERIA),
        "human_rationale": "Direct reader acceptance uses a human declaration tied to the verified live delivery, or complete live human observation for the locale. Offline fidelity is reviewed independently. Unreported detailed claims stay unobserved. Historical Decision fidelity uses the original conversation and the canonical Decision.",
        "agent_permitted": "All other rubric criteria with required evidence surfaces and valid references.",
        "conflicts": "A human assessment must explicitly resolve the conflicting review run IDs.",
        "insufficient": "Unresolved evidence gaps require stronger actual evidence and independent review; human routing is for direct experience and explicit review conflicts.",
        "hard": "Integrity uncertainty and confirmed hard violations cannot be waived by any review or approval.",
        "technical": "Independently verified exact-candidate gate capsule/archive; no technical rerun.",
        "approval": "Explicit operator authorization bound to a complete qualification run and exact input hashes.",
        "interaction_coverage": {"criterion": COVERAGE_CRITERION,
            "required": True, "independent_agent_semantic_review_required": True,
            "satisfied": "may_qualify", "insufficient_evidence": "unresolved", "violated": "blocked",
            "not_observed_allowed": False, "count_thresholds": False},
        "campaign_topology": TOPOLOGY,
        "cli_scope": {"repository_classes": 3, "criteria_per_class": 7, "required_assessments": 21}}


def identity():
    return {"revision": REVISION, "sha256": machine.digest({"contract": contract(),
        "evaluation_policy": evaluation_runs.policy_identity(),
        "implementation_sha256": operations.digest(Path(__file__).read_bytes())})}


def human_required(spec):
    return review.human_only(spec)


def finding_id(scope, number):
    return f"{scope.get('work_slot_id') or scope['journey_id']}/{scope['findings'][number]['check']}"


def validate_topology(evaluation):
    works = evaluation.get("works")
    journeys = evaluation.get("journeys")
    review.require(isinstance(works, list) and isinstance(journeys, list),
        "qualification requires Work- and journey-scoped evaluation")
    actual_works = {
        (item.get("repository_class"), item.get("work"), item.get("work_slot_id"), item.get("resume_pair"))
        for item in works
    }
    actual_journeys = {
        (item.get("repository_class"), item.get("journey_id"), tuple(item.get("work_slot_ids", [])))
        for item in journeys
    }
    review.require(len(works) == 5 and actual_works == EXPECTED_WORKS,
        "qualification Work topology changed")
    review.require(len(journeys) == 3 and actual_journeys == EXPECTED_JOURNEYS,
        "qualification repository-journey topology changed")
    review.require(evaluation.get("coverage") == TOPOLOGY,
        "qualification session/resume coverage changed")
    return dict(TOPOLOGY)


def _criterion_state(result, required_ids):
    """A required exact set passes only when every member is resolved."""
    qualitative = result["qualitative_review"]
    required = set(required_ids)
    review.require(required, "summary requires at least one exact criterion")
    if required & set(qualitative["violated_criteria"]):
        return "violated"
    if required <= set(qualitative["resolved_criteria"]):
        return "satisfied"
    return "unresolved"


def browser_criteria():
    import harness
    locales = harness.load_definition()["qualitative_review_contract"]["live_viewer_locales"]
    return [f"journey-volicord/live_viewer/{locale}/browser_input_and_paint_responsiveness"
        for locale in locales]


def structural_state(checks):
    statuses = set(checks.values())
    if statuses == {"confirmed_pass"}:
        return "passed"
    if "confirmed_violation" in statuses:
        return "violated"
    return "unresolved"


def naturalistic_summary(result, evaluation, memory=None):
    resource = memory if memory is not None else {
        "kind": "dogfood_naturalistic_mcp_memory_evidence",
        "schema_version": 1,
        "status": "not_provided",
    }
    volicord = next(item for item in evaluation["journeys"]
        if item["journey_id"] == "journey-volicord")
    checks = {finding["check"]: finding["status"] for finding in volicord["findings"]
        if finding["check"] in STRUCTURAL_RULES}
    review.require(set(checks) == STRUCTURAL_RULES,
        "Volicord journey omitted structural continuity findings")
    return {
        "multi_work_structural_continuity": {
            "state": structural_state(checks),
            "evidence_class": "immutable_main_campaign_journey_structure",
            "journey_id": "journey-volicord",
            "checks": dict(sorted(checks.items())),
            "deterministic_fixture": "supporting_regression_only",
        },
        "multi_work_viewer_comprehension": {
            "state": _criterion_state(result,
                multi_work_criteria()),
            "evidence_class": "direct_human_live_viewer_observation",
            "criterion_ids": multi_work_criteria(),
        },
        "live_browser_input_and_paint": {
            "state": _criterion_state(result, browser_criteria()),
            "snapshot_export_proxy_may_substitute": False,
        },
        "naturalistic_resource": resource,
    }


# An absent naturalistic opportunity is recorded without claiming a pass. These
# criterion names describe optional events; core Work quality and direct human
# observations still require a judgment or remain incomplete.
OPTIONAL_OPPORTUNITY_CRITERIA = review.NOT_OBSERVED_OPPORTUNITIES


def nonblocking_not_observed(spec):
    return (spec["group"] == "interaction" and spec["name"] in OPTIONAL_OPPORTUNITY_CRITERIA
        and not (spec.get("workload_intent") == "learning_collaborative"
            and spec["name"] in review.LEARNING_OPPORTUNITIES))


def reader_acceptance_state(locales, required_locales):
    required = review.reader_locales(required_locales)
    review.require(isinstance(locales, dict) and set(locales) == set(review.READER_LOCALES)
        and all(state in ("passed", "failed", "not_observed") for state in locales.values()),
        "invalid reader acceptance locale results")
    passed = {locale for locale, state in locales.items() if state == "passed"}
    missing = sorted(set(required) - passed)
    state = ("failed" if "failed" in locales.values()
        else "passed" if passed and not missing else "unresolved")
    return {"state": state, "locales": locales, "required_locales": required,
        "missing_required_locales": missing}


def reader_locale_scope(repository_input, obligations):
    if obligations["schema_version"] == 1:
        return []  # The historical producer did not establish a required locale scope.
    scope = review.reader_locales(repository_input.get("required_reader_locales"))
    review.require(scope == obligations["reader_acceptance"]["required_locales"],
        "reader acceptance locale scope differs from preparation")
    return scope


def direct_reader_results(specs, reviews, resolved, violated, required_locales):
    locales = {}
    for locale in review.READER_LOCALES:
        detailed = {s["criterion_id"] for s in specs
            if s["group"] == "live_viewer" and s.get("locale") == locale}
        declarations = [r.get("reader_acceptance", {}).get(locale, {}) for r in reviews
            if r["reviewer"]["kind"] == "human"]
        declared = [item["result"] for item in declarations if item.get("mode") == "live"]
        if "failed" in declared or detailed.intersection(violated):
            locales[locale] = "failed"
        elif "passed" in declared or (detailed and detailed.issubset(resolved)):
            locales[locale] = "passed"
        else:
            locales[locale] = "not_observed"
    return reader_acceptance_state(locales, required_locales)


def combine(evaluation, specs, reviews, technical, *, evidence_validity="valid",
            naturalistic_resource=None, required_reader_locales=None):
    """Inputs have been identity/hash validated by the file boundary below.

    Every required criterion remains explicit, including those with no review.
    A machine observation is never erased by semantic adjudication.
    """
    purpose = evidence_purpose.validate(evaluation["evidence_purpose"])
    topology = validate_topology(evaluation)
    scopes = [*evaluation["works"], *evaluation["journeys"]]
    findings = {finding_id(scope, n): f for scope in scopes for n, f in enumerate(scope["findings"])}
    hard = sorted(k for k, f in findings.items() if f["disposition"] == "hard_blocking")
    criteria = {s["criterion_id"]: s for s in specs}
    review.require(COVERAGE_CRITERION in criteria, "qualification requires interaction coverage assessment")
    assessments = {}
    for value in reviews:
        run = value["reviewer"]["run_id"]
        for a in value["assessments"] + [v["finding"] for v in value["additional_outcomes"]]:
            if a["criterion_id"] not in criteria:
                criteria[a["criterion_id"]] = {"criterion_id": a["criterion_id"], "group": "authority", "name": "additional"}
            assessments.setdefault(a["criterion_id"], []).append((value, a))
    resolved, unresolved, escalated, violated, not_observed = [], [], [], [], []
    for cid, spec in sorted(criteria.items()):
        entries = [(r, a) for r, a in assessments.get(cid, []) if a["assessment"] != "not_reviewed"]
        humans = [(r, a) for r, a in entries if r["reviewer"]["kind"] == "human"]
        decisive = [(r, a) for r, a in entries if a["assessment"] in {"satisfied", "not_applicable", "violated"}]
        conflict = (len({a["assessment"] == "violated" for _, a in decisive}) > 1
            or ("not_observed" in {a["assessment"] for _, a in entries}
                and bool(decisive)))
        inapplicable_comprehension = (spec["name"] in {"decision_comprehension_when_applicable", "displayed_decision_comprehension"}
            and bool(entries) and all(a["assessment"] == "not_applicable" for _, a in entries))
        requires_human = (human_required(spec) and not inapplicable_comprehension) or conflict
        eligible = humans if requires_human else entries
        if conflict:
            eligible = [(r, a) for r, a in humans if
                {v["reviewer"]["run_id"] for v, _ in entries if v is not r}
                <= set(r.get("resolves_review_runs", {}).get(cid, []))]
        if spec["name"] == "interaction_coverage_adequacy":
            # A direct human review can resolve conflict, but cannot replace the
            # separately recorded independent agent semantic inspection.
            if not any(r["reviewer"]["kind"] == "agent" and a["assessment"] in {"satisfied", "violated", "insufficient_evidence"}
                       for r, a in entries):
                eligible = [(r, a) for r, a in eligible if a["assessment"] == "violated"]
        states = {a["assessment"] for _, a in eligible}
        if "violated" in states:
            violated.append(cid)
        elif states & {"satisfied", "not_applicable"}:
            resolved.append(cid)
        elif "not_observed" in states and nonblocking_not_observed(spec) and not requires_human:
            not_observed.append(cid)
        elif spec["group"] == "live_viewer" and not humans and not conflict:
            not_observed.append(cid)
        else:
            unresolved.append(cid)
            if requires_human:
                escalated.append(cid)
    # Semantic machine findings are inspectable support. Recorded qualitative
    # judgments own their interpretation; only deterministic hard findings block.
    review_support_findings = sorted(fid for fid, finding in findings.items()
        if finding["disposition"] == "qualitative_review_required")
    unresolved_findings = []
    acceptance = direct_reader_results(criteria.values(), reviews, set(resolved), set(violated),
        [] if required_reader_locales is None else required_reader_locales)
    complete = not unresolved and not unresolved_findings and not violated and acceptance["state"] == "passed"
    blocked = (evidence_validity != "valid" or bool(hard)
        or technical["state"] in {"failed", "candidate_mismatch", "invalid"} or bool(violated)
        or acceptance["state"] == "failed")
    status = "blocked" if blocked else "qualified" if complete and technical["state"] == "passed" and purpose == evidence_purpose.NATURALISTIC else "unresolved"
    result = {"evidence_purpose": purpose, "evidence_validity": evidence_validity, "campaign_topology": topology,
        "technical_gate": technical,
        "machine_summary": {"counts": dict(sorted(Counter(f["disposition"] for f in findings.values()).items())),
            "hard_findings": hard, "review_support_findings": review_support_findings,
            "unresolved_findings": unresolved_findings},
        "qualitative_review": {"state": "complete" if complete else "incomplete", "resolved_criteria": resolved,
            "violated_criteria": violated, "not_observed_criteria": not_observed, "unresolved_criteria": unresolved, "human_escalations": escalated},
        "reader_acceptance": acceptance,
        "operator_approval": {"state": "not_provided"}, "replacement_qualification": status,
        "replacement_pass_candidate": status == "qualified", "phase_9_ready": False}
    result["naturalistic_evidence"] = naturalistic_summary(result, evaluation, naturalistic_resource)
    return result


class TechnicalEvidence:
    """The observation and executable identities from the same verified capsule."""

    def __init__(self, observation, executables=None):
        self.observation = observation
        self._executables = executables

    def verify_executables(self, candidate_artifacts):
        if self.observation["state"] == "passed":
            review.require({name: binding["sha256"] for name, binding in candidate_artifacts.items()}
                == self._executables, "technical gate candidate executable mismatch")


def read_technical(candidate, capsule_path, archive_path):
    """Read and verify one retained gate snapshot without executing its owners."""
    if capsule_path is None and archive_path is None:
        return TechnicalEvidence({"state": "not_provided"})
    review.require(capsule_path is not None and archive_path is not None, "technical evidence requires capsule and archive")
    import runpy
    import campaign
    import gate_evidence
    from capsule_contract import capsule_contract_errors, complete_evidence_archive
    verifier = runpy.run_path(str(campaign.ROOT / "rebuild/scripts/verify-validation-archive"))
    verification, prior = verifier["verify_snapshot"](archive_path, candidate)
    artifact = gate_evidence.read_artifact(capsule_path)
    review.require(artifact.value is not None, "candidate gate capsule must be a bounded JSON object")
    capsule, capsule_hash = artifact.value, artifact.sha256
    errors = capsule_contract_errors(capsule)
    review.require(not errors, "candidate gate capsule contract failed: " + "; ".join(errors))
    review.require(capsule.get("validated_candidate_head") == candidate, "technical gate Product candidate mismatch")
    evidence = capsule["evidence_archive"]
    review.require(evidence["sha256"] == verification["archive_sha256"]
        and evidence["size_bytes"] == verification["archive_size_bytes"]
        and evidence["member_count"] == verification["member_count"]
        and evidence["verification_status"] == "passed", "technical capsule/archive binding mismatch")
    # The final capsule differs from its archived pre-verification snapshot only
    # by archive completion and, when ready, one successful publication check.
    expected = complete_evidence_archive(prior,
        {"path": archive_path, "candidate_head": candidate, "sha256": verification["archive_sha256"],
         "size_bytes": verification["archive_size_bytes"], "member_count": verification["member_count"]}, verification)
    if expected["phase_8_ready"] is True:
        expected["candidate_continuity_checks"].append({"boundary": gate_evidence.TERMINAL_CONTINUITY_BOUNDARY,
            **gate_evidence.candidate_continuity_check(candidate, candidate, 0, [])})
    # Compare the entire structure, including the unchanged continuity prefix.
    # JSON encoding also distinguishes booleans from numerically equal values.
    review.require(operations.encoded(capsule) == operations.encoded(expected),
        "final capsule differs from verified archive completion/publication")
    terminal = gate_evidence.read_artifact(capsule_path.with_name("gate-result.json")).value
    review.require(gate_evidence.terminal_result_matches(terminal, capsule, capsule_hash),
        "technical evidence lacks the matching terminal gate result")
    observation = {"rehearsal": {key: capsule["dogfood_rehearsal"][key]
            for key in ("contract", "status", "result_sha256")},
        "state": "passed" if capsule["phase_8_ready"] else "failed", "candidate_head": candidate,
        "capsule_sha256": capsule_hash, "archive_sha256": verification["archive_sha256"],
        "verification": "maintained_independent_archive_and_capsule_contract", "execution": "reused"}
    executables = capsule["dogfood_rehearsal"]["result"]["executables"] if capsule["phase_8_ready"] else None
    return TechnicalEvidence(observation, executables)


def verify_technical(candidate, capsule_path, archive_path, *, candidate_artifacts=None):
    evidence = read_technical(candidate, capsule_path, archive_path)
    if candidate_artifacts is not None:
        evidence.verify_executables(candidate_artifacts)
    return evidence.observation


def qualify(root, evaluation_path, output, *, candidate, review_roots=(), capsule_path=None, archive_path=None):
    import campaign
    manifest, evidence_data = campaign.read_evidence_set(root)
    publication = evaluation_runs.read_publication(evaluation_path)
    evaluation = publication.value
    evaluation_ref = {"run_id": evaluation["run_id"], "sha256": operations.digest(publication.data)}
    evidence_purpose.require_same(manifest, evaluation)
    evidence_hash = operations.digest(evidence_data)
    review.require(candidate == manifest["candidate_head"] == evaluation["candidate_head"], "Product candidate mismatch")
    review.require(evaluation["evidence_set"] == {"path": "evidence-set.json", "sha256": evidence_hash}, "evaluation evidence mismatch")
    _, index, _ = operations.select_evidence(root, manifest, evaluation, include_raw=False)
    specs = review.criterion_specs(index, review.rubric(campaign.harness.load_definition()))
    reviews, references, review_snapshots = [], [], []
    for path in review_roots:
        prep, sha, _, snapshot = operations.verified_package_bytes(path)
        operations.verify_campaign_work_scope(prep["index"], manifest)
        files = operations.recorded_files(path, prep, sha)
        review.require(files, "qualification consumes only immutable recorded reviews")
        review_snapshots.append((path, snapshot, files))
        value = operations.decode_review_json(files["recorded/review.json"])
        binding = value["binding"]
        evidence_purpose.require_same(manifest, binding)
        review.require(binding["candidate_head"] == candidate and binding["evidence_set"] == {"sha256": evidence_hash}, "review candidate/evidence mismatch")
        if binding["machine_evaluation"] is not None:
            review.require(binding["machine_evaluation"] == {**evaluation_ref,
                "recorded_policy": evaluation["policy"],
                "policy_verification": "recorded_identity_not_current_equivalence"}, "review binds a different machine run")
        review.require(review.criterion_specs(prep["index"], prep["rubric"]) == specs, "review criterion coverage differs from evidence")
        reviews.append(value)
        references.append({"run_id": value["reviewer"]["run_id"], "kind": value["reviewer"]["kind"],
            "review_sha256": operations.digest(files["recorded/review.json"]), "preparation_sha256": sha})
    review.require(len({r["run_id"] for r in references}) == len(references), "duplicate review run")
    consumed_ids = {r["run_id"] for r in references}
    for value in reviews:
        review.require(all(set(ids) <= consumed_ids for ids in value["resolves_review_runs"].values()),
            "human resolution references an unconsumed review run")
    technical = verify_technical(candidate, capsule_path, archive_path,
        candidate_artifacts=manifest["candidate_artifacts"])
    reader_scope = reader_locale_scope(campaign.read_prepared_repository_input(root, manifest),
        manifest["live_evidence_obligations"])
    result = {"kind": "phase8_dogfood_result", "schema_version": 3, "candidate_head": candidate,
        "evidence_set": evaluation["evidence_set"], "evaluator_revision": campaign.harness.git_head(campaign.ROOT),
        "policy": identity(), "evaluation_run": evaluation_ref,
        "qualitative_review_runs": sorted(references, key=lambda v: v["run_id"]), "run_nonce": secrets.token_hex(16),
        **combine(evaluation, specs, reviews, technical,
            naturalistic_resource=manifest.get("naturalistic_memory_evidence"),
            required_reader_locales=reader_scope)}
    result["run_id"] = machine.digest(result)
    validate_result(result)
    for path, snapshot, recorded in review_snapshots:
        prep, sha, _, current_bytes = operations.verified_package_bytes(path)
        review.require(current_bytes == snapshot and operations.recorded_files(path, prep, sha) == recorded,
            "review input changed during qualification")
    review.require(campaign.read_evidence_set(root)[1] == evidence_data
        and evaluation_runs.read_publication(evaluation_path) == publication, "qualification inputs changed during review")
    if output is not None:
        review.require(not output.resolve().is_relative_to(root.resolve()), "qualification output must be outside campaign")
        inputs = {"campaign_root": str(root.resolve()), "evaluation": str(evaluation_path.resolve()),
            "candidate": candidate, "review_roots": [str(p.resolve()) for p in review_roots],
            "capsule": str(capsule_path.resolve()) if capsule_path else None,
            "archive": str(archive_path.resolve()) if archive_path else None}
        publish_directory(output, {"qualification.json": operations.encoded(result),
            "inputs.json": operations.encoded(inputs)})
    return result


def validate_result(value, *, for_archive=False):
    """Archived integrity is distinct from current qualification/approval."""
    import re
    recorded = value.get('policy')
    review.require(value.get("kind") == "phase8_dogfood_result" and value.get("schema_version") == 3
        and isinstance(recorded, dict) and set(recorded) == {'revision', 'sha256'}
        and recorded['revision'] == REVISION
        and isinstance(recorded['sha256'], str) and re.fullmatch('[0-9a-f]{64}', recorded['sha256'])
        and (for_archive or recorded == identity()), "invalid qualification policy/schema")
    for field, size in (("candidate_head", 40), ("evaluator_revision", 40), ("run_nonce", 32)):
        review.require(re.fullmatch(f"[0-9a-f]{{{size}}}", str(value.get(field, ""))), "invalid qualification identity")
    review.require(value.get("run_id") == machine.digest({k: v for k, v in value.items() if k != "run_id"}), "qualification run hash changed")
    q, m, t = value["qualitative_review"], value["machine_summary"], value["technical_gate"]
    review.require(COVERAGE_CRITERION in set(q["resolved_criteria"] + q["unresolved_criteria"] + q["violated_criteria"])
        and COVERAGE_CRITERION not in q["not_observed_criteria"], "required interaction coverage was omitted or unobserved")
    purpose = evidence_purpose.validate(value.get("evidence_purpose"))
    naturalistic = value.get("naturalistic_evidence")
    structural = naturalistic.get("multi_work_structural_continuity") if isinstance(naturalistic, dict) else None
    comprehension = naturalistic.get("multi_work_viewer_comprehension") if isinstance(naturalistic, dict) else None
    review.require(value.get("campaign_topology") == TOPOLOGY
        and isinstance(naturalistic, dict)
        and set(naturalistic) == {"multi_work_structural_continuity", "multi_work_viewer_comprehension",
            "live_browser_input_and_paint", "naturalistic_resource"}
        and isinstance(structural, dict) and structural.get("evidence_class")
            == "immutable_main_campaign_journey_structure"
        and structural.get("journey_id") == "journey-volicord"
        and set(structural.get("checks", {})) == STRUCTURAL_RULES
        and structural.get("state") == structural_state(structural["checks"])
        and structural.get("deterministic_fixture") == "supporting_regression_only"
        and isinstance(comprehension, dict)
        and comprehension.get("state")
            == _criterion_state(value, multi_work_criteria())
        and comprehension.get("evidence_class") == "direct_human_live_viewer_observation"
        and comprehension.get("criterion_ids")
            == multi_work_criteria()
        and naturalistic["live_browser_input_and_paint"]["state"]
            == _criterion_state(value, browser_criteria())
        and naturalistic["live_browser_input_and_paint"]["snapshot_export_proxy_may_substitute"] is False
        and naturalistic["naturalistic_resource"].get("status")
            in resource_observer.STATUSES | {"not_provided"},
        "naturalistic evidence scope or qualification relationship changed")
    if naturalistic["naturalistic_resource"].get("status") != "not_provided":
        resource_observer.validate(naturalistic["naturalistic_resource"])
    acceptance = value.get("reader_acceptance")
    review.require(isinstance(acceptance, dict) and acceptance == reader_acceptance_state(
        acceptance.get("locales"), acceptance.get("required_locales")),
        "reader acceptance scope or result changed")
    complete = not (q["unresolved_criteria"] or q["violated_criteria"] or q["human_escalations"] or m["unresolved_findings"]) and acceptance["state"] == "passed"
    review.require("campaign_control_coverage" not in value
        and isinstance(q.get("not_observed_criteria"), list)
        and not set(q["not_observed_criteria"]) & (set(q["resolved_criteria"]) | set(q["violated_criteria"]) | set(q["unresolved_criteria"])),
        "qualitative not-observed state is not distinct")
    blocked = (value["evidence_validity"] != "valid" or bool(m["hard_findings"]) or bool(q["violated_criteria"])
        or t["state"] in {"failed", "invalid", "candidate_mismatch"} or acceptance["state"] == "failed")
    expected = "blocked" if blocked else "qualified" if complete and t["state"] == "passed" and purpose == evidence_purpose.NATURALISTIC else "unresolved"
    review.require(value["replacement_qualification"] == expected and value["replacement_pass_candidate"] is (expected == "qualified")
        and q["state"] == ("complete" if complete else "incomplete"), "qualification state contradicts mandatory evidence")
    if t["state"] == "passed":
        import rehearsal_contract
        proof = t.get("rehearsal")
        review.require(isinstance(proof, dict) and set(proof) == {"contract", "status", "result_sha256"}
            and proof["contract"] == rehearsal_contract.CONTRACT and proof["status"] == "passed"
            and re.fullmatch(r"[0-9a-f]{64}", str(proof["result_sha256"])),
            "technical qualification requires retained passed rehearsal identity")
        review.require(t["candidate_head"] == value["candidate_head"], "technical gate candidate mismatch")
    approval = value["operator_approval"]
    review.require(approval == {"state": "not_provided"} and value["phase_9_ready"] is False,
        "qualification alone cannot grant operator approval")


def approve(qualification_path, output, *, operator, statement):
    """Explicit operator action, never invoked by evaluation or reviewer recording."""
    value, data, inputs = read_qualification(qualification_path)
    review.require(value["replacement_qualification"] == "qualified", "operator approval cannot replace missing evidence or required review")
    review.require(review.authority.bounded_text(operator) and statement == "approve-phase-9", "explicit operator authorization is required")
    review.require(not output.resolve().is_relative_to(Path(inputs["campaign_root"]).resolve()), "approval must remain outside immutable campaign")
    result = approval_value(value, data, operator, statement)
    review.require(operations.bounded_read(qualification_path) == data, "qualification changed before approval publication")
    publish_directory(output, {"approval.json": operations.encoded(result), "qualification.json": data})
    return result


def approval_value(value, data, operator, statement):
    evidence_purpose.require_measured(value)
    result = {**value, "kind": "dogfood_operator_approval", "schema_version": 1, "policy": value['policy'],
        "candidate_head": value["candidate_head"], "evidence_set": value["evidence_set"],
        "qualification_run_id": value["run_id"], "qualification_sha256": operations.digest(data),
        "operator": {"identity": operator, "identity_state": "self_reported"}, "action": statement,
        "operator_approval": {"state": "approved"}, "replacement_qualification": "qualified", "phase_9_ready": True}
    result.pop("run_id", None)
    result["run_id"] = machine.digest(result)
    return result


def verify_qualification(path):
    return read_qualification(path)[0]


def read_qualification(path):
    data = operations.bounded_read(path)
    value = decode_json_object(data, path)
    validate_result(value)
    input_path = path.with_name("inputs.json")
    inputs = decode_json_object(operations.bounded_read(input_path), input_path)
    recomputed = qualify(Path(inputs["campaign_root"]), Path(inputs["evaluation"]), None,
        candidate=inputs["candidate"], review_roots=[Path(p) for p in inputs["review_roots"]],
        capsule_path=Path(inputs["capsule"]) if inputs["capsule"] else None,
        archive_path=Path(inputs["archive"]) if inputs["archive"] else None)
    for key in ("run_id", "run_nonce", "evaluator_revision"):
        recomputed[key] = value[key]
    review.require(value == recomputed, "qualification differs from verified evidence and recorded reviews")
    return value, data, inputs


def verify_approval(path, qualification_path):
    qualified, data, _ = read_qualification(qualification_path)
    return read_approval(path, qualified, data)[0]


def read_approval(path, qualified, data):
    approval_data = operations.bounded_read(path)
    value = decode_json_object(approval_data, path)
    review.require(qualified["replacement_qualification"] == "qualified", "approval cannot replace qualification")
    operator = value.get("operator")
    operator = operator.get("identity") if isinstance(operator, dict) else None
    review.require(review.authority.bounded_text(operator), "approval requires explicit operator identity")
    review.require(value == approval_value(qualified, data, operator, "approve-phase-9"), "approval state/hash or qualification binding changed")
    preserved = operations.bounded_read(path.with_name("qualification.json"))
    review.require(preserved == data, "approval's preserved qualification changed")
    return value, approval_data
