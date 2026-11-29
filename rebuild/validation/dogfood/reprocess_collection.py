"""Orchestration for an independent collection replay over immutable evidence."""
import copy
from datetime import datetime, timezone
from pathlib import Path
import shutil
import tempfile

import campaign as c
import collection_runs as runs
import evidence_paths
import machine_findings as machine
from campaign_artifacts import (
    CampaignError, ROOT, copy_exact, load_inventory, read_json_object, register_artifact,
    verify_inventory, write_json,
)
from publication import publish_directory


def reprocessing_basis(source, campaign, raw_paths):
    """Use the retained first input without resetting a collected campaign."""
    if campaign['terminal_outcome'] is not None:
        raise CampaignError('reprocessing requires an immutable non-stopped source')
    if campaign['collection_state'] == 'pending':
        c.verify_frozen_campaign(source, campaign, verify_executables=False)
        return source, campaign, load_inventory(source)
    if campaign['collection_state'] != 'collected':
        raise CampaignError('reprocessing requires a pending or collected source')
    previous = c.load_evidence_set(source)
    run = read_json_object(source / 'collection/run.json')
    if run['mode'] != 'live':
        raise CampaignError('use the original live campaign for a later collection')
    if sorted(evidence_paths.sha256(p) for p in raw_paths) != sorted(x['sha256'] for x in previous['raw_inputs']):
        raise CampaignError('reprocessing requires the same collected raw inputs')
    inputs = source / 'collection/inputs/source'
    frozen = read_json_object(inputs / 'campaign.json')
    if (frozen.get('collection_state') != 'pending' or frozen.get('terminal_outcome') is not None
            or any(frozen.get(key) != campaign.get(key) for key in (
                'campaign_id', 'campaign_root', 'candidate_head', 'candidate_artifacts', 'candidate_binary'))):
        raise CampaignError('retained pre-collection campaign binding changed')
    # The original root still owns repository/Runtime identity and frozen tasks.
    # Only the new staging tree uses the retained pending input as its basis.
    c.verify_frozen_campaign(source, frozen, verify_executables=False)
    verify_inventory(inputs)
    return inputs, frozen, load_inventory(inputs)


def reprocess(source, raw_paths, output, *, source_sha256, rejected=(),
              exporter=None, documenter=None, snapshotter=None):
    """One immutable source; failures publish normalization plus one causal blocker."""
    source, output = source.resolve(), output.resolve()
    if output.is_relative_to(source) or source.is_relative_to(output) or output.exists():
        raise CampaignError("collection publication must be new and disjoint from source")
    c.require_current_candidate(c.harness.git_head(ROOT))
    campaign = c.load_campaign(source)
    if evidence_paths.sha256(source / "campaign.json") != source_sha256:
        raise CampaignError("source campaign hash mismatch")
    basis_root, basis_campaign, basis_inventory = reprocessing_basis(source, campaign, raw_paths)
    value, files, producers = runs.request(source, raw_paths, campaign, mode="reprocess", rejected=rejected)
    runs.verify_collector_revision(value)
    mapped = c.map_batch_rollouts(source, raw_paths)
    for rollout in mapped.values():
        failure = c.harness.activation_failure(rollout.capture)
        if failure is not None:
            raise CampaignError("required retained session activation is invalid")
    output.parent.mkdir(parents=True, exist_ok=True)
    stage = Path(tempfile.mkdtemp(prefix=".collection-", dir=output.parent))
    runtime_copies, runtime_before, repositories = {}, {}, {}
    try:
        for name in basis_inventory["artifacts"]:
            copy_exact(basis_root / name, stage / name)
        write_json(stage / "evidence-inventory.json", basis_inventory)
        staged = copy.deepcopy(basis_campaign)
        staged["campaign_root"] = str(stage)
        c.save_campaign(stage, staged)
        runs.retain(stage, value, files, producers)
        for (kind, work, role), rollout in mapped.items():
            destination = c.work_root(stage, kind, work) / "evidence" / f"{role}.rollout.jsonl"
            copy_exact(rollout.source, destination)
            register_artifact(stage, destination)
        c.resolve_batch_identities(stage, mapped)
        normalization = {"kind": "dogfood_retained_observations", "schema_version": 1,
            "collection_run_id": value["run_id"], "candidate_head": campaign["candidate_head"],
            "raw_inputs": c.document_realization.raw_binding(mapped),
            "works": c.load_campaign(stage)["works"],
            "execution_coverage": {c.session_slot_id(*slot): rollout.capture.execution_evidence()
                for slot, rollout in mapped.items()}}
        write_json(stage / "collection/normalization.json", normalization)
        register_artifact(stage, stage / "collection/normalization.json")
        blocker = None
        try:
            c.verify_candidate_artifacts(campaign)
            for identity, journey in campaign["journeys"].items():
                runtime, repository = Path(journey["runtime_home"]), Path(journey["repository_path"])
                if not (runtime / 'canonical.sqlite3').is_file():
                    raise CampaignError('original candidate canonical store unavailable: ' + str(runtime / 'canonical.sqlite3'))
                c.verify_static_codex_integration(repository, runtime, Path(campaign["candidate_binary"]))
                repositories[identity] = c.repository_state.observe(repository)[0]
                before = runs.tree_identity(runtime)
                runtime_before[str(runtime)] = before
                destination = stage / ".capabilities" / identity
                shutil.copytree(runtime, destination)
                if runs.tree_identity(destination) != before or runs.tree_identity(runtime) != before:
                    raise CampaignError("original Runtime changed during immutable copy: " + str(runtime))
                runtime_copies[str(runtime)] = destination
            write_json(stage / "collection/capabilities.json", {
                "phase": "post_session_collection", "candidate_artifacts": campaign["candidate_artifacts"],
                "runtime_inputs": runtime_before, "repository_inputs": repositories,
                "runtime_policy": "verified_private_copy_preserving_original_repository_binding",
                "expected_projects": {key: journey["project_id"] for key, journey in c.load_campaign(stage)["journeys"].items()}})
            register_artifact(stage, stage / "collection/capabilities.json")
            with runs.runtime_scope(runtime_copies, stage / "collection/post-session-processes"):
                c.explanation_evidence.require_ready(stage, campaign, mapped)
                # Frozen document binding uses the original campaign bytes.
                c.document_realization.require_batch_ready(source, campaign, mapped)
                for path in (stage / "collection/post-session-processes").rglob("*"):
                    if path.is_file():
                        register_artifact(stage, path)
                with c.candidate_artifact_use(campaign):
                    summary = c.normalize_batch(stage, mapped, exporter=exporter or runs.observed_export,
                        documenter=documenter or c.generate_document, snapshotter=snapshotter or runs.observed_snapshot)
            c.verify_final_repository_states_for_publication(stage)
        except (ValueError, OSError) as error:
            blocker = {"kind": type(error).__name__, "detail": str(error),
                "diagnostic": getattr(error, "diagnostic", None),
                "required_observation": "original-candidate post-session materialization; retained chats are not rerun"}
            summary = {"collection_state": "incomplete", "outcome": "evidence_failed"}
        # Source drift is an integrity rejection, never a publishable incomplete result.
        runs.unchanged(value, files, producers)
        for path, before in runtime_before.items():
            if runs.tree_identity(Path(path)) != before:
                raise CampaignError("source Runtime mutated during reprocessing: " + path)
        for identity, state in repositories.items():
            c.repository_state.verify(Path(campaign["journeys"][identity]["repository_path"]), state)
        c.require_current_candidate(value["collector_revision"])
        shutil.rmtree(stage / ".capabilities", ignore_errors=True)
        for path in (stage / "collection/post-session-processes").rglob("*"):
            if path.is_file() and c.relative(stage, path) not in load_inventory(stage)["artifacts"]:
                register_artifact(stage, path)
        publication = {"kind": "dogfood_collection_publication", "schema_version": 1,
            "collection_run_id": value["run_id"], "candidate_head": campaign["candidate_head"],
            "collector_revision": value["collector_revision"], "blocker": blocker,
            "collection_state": summary["collection_state"], "completed_at": datetime.now(timezone.utc).isoformat(),
            "evidence_set": c.load_campaign(stage).get("evidence_set") if blocker is None else None}
        if blocker is not None:
            # An incomplete publication has observations, no evidence-dependent claims.
            (stage / "evidence-set.json").unlink(missing_ok=True)
            final = c.load_campaign(stage)
            final.update(campaign_root=str(output), collection_state="incomplete", evidence_set=None,
                evaluation_state="not_run", qualification_state="not_run")
            c.save_campaign(stage, final)
            publication["dependent_stages"] = {name: {"status": "not_run", "invocation_count": 0,
                "prerequisite": {"stage": "collection", "run_id": value["run_id"], "reason": blocker}}
                for name in ("evaluation", "cli_observations", "review", "qualification", "result_lineage")}
        publication["publication_id"] = machine.digest(publication)
        write_json(stage / runs.PUBLICATION_PATH, publication)
        if blocker is None:
            c.read_collected_evidence(stage)
            final = c.load_campaign(stage)
            final["campaign_root"] = str(output)
            c.save_campaign(stage, final)
        # Include only indexed observation outputs, provenance and closed metadata.
        names = set(load_inventory(stage)["artifacts"]) | {"campaign.json", "evidence-inventory.json", runs.PUBLICATION_PATH}
        names = {n for n in names if (stage / n).is_file()}
        publish_directory(output, {name: stage / name for name in names})
        return {**publication, "publication_root": str(output)}
    finally:
        shutil.rmtree(stage)
