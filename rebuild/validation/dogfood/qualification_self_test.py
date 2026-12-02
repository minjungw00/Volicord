"""Qualification authority negative controls; no naturalistic passage claims."""
import copy
from functools import partial
from qualitative_review_self_test import dimensions
from review_operations_self_test import mapping_quotes
import json
import os
from pathlib import Path
from types import SimpleNamespace
import shutil
import signal
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

import machine_findings as m
import harness
import qualitative_review as review
import qualitative_review_self_test as fixtures
import qualification_policy as policy
import rehearsal_contract


def evaluation():
    works = [
        {"repository_class": repository_class, "work": work,
         "work_slot_id": work_slot_id, "resume_pair": resume_pair, "findings": [],
         }
        for repository_class, work, work_slot_id, resume_pair in sorted(policy.EXPECTED_WORKS)
    ]
    journeys = []
    for repository_class, journey_id, work_slot_ids in sorted(policy.EXPECTED_JOURNEYS):
        findings = [m.finding(rule, "confirmed_pass", {"journey_id": journey_id})
                    for rule in sorted(policy.STRUCTURAL_RULES)]
        journeys.append({"repository_class": repository_class, "journey_id": journey_id,
            "work_slot_ids": list(work_slot_ids), "findings": findings})
    return {"evidence_purpose": "naturalistic", "run_id": "a" * 64, "works": works, "journeys": journeys,
        "coverage": copy.deepcopy(policy.TOPOLOGY)}


def rehash_lineage_qualification(root, value):
    """Coherent internal rewrite: semantic controls must get past every hash."""
    import result_lineage
    ops = policy.operations
    value["run_id"] = m.digest({k: v for k, v in value.items() if k != "run_id"})
    policy.validate_result(value)
    data = ops.encoded(value)
    path = root / "qualification/qualification.json"
    path.chmod(0o600)
    path.write_bytes(data)
    index = json.loads((root / "index.json").read_bytes())
    index["qualification"].update(run_id=value["run_id"], sha256=ops.digest(data),
        replacement_qualification=value["replacement_qualification"], phase_9_ready=value["phase_9_ready"])
    index["lineage_id"] = m.digest({k: v for k, v in index.items() if k != "lineage_id"})
    index_data = ops.encoded(index)
    receipt = json.loads((root / "receipt.json").read_bytes())
    receipt.update(lineage_id=index["lineage_id"], index_sha256=ops.digest(index_data))
    receipt["artifacts"] = {name: result_lineage._binding((root / name).read_bytes())
        for name in receipt["artifacts"]}
    for name, content in (("index.json", index_data), ("receipt.json", ops.encoded(receipt))):
        (root / name).chmod(0o600)
        (root / name).write_bytes(content)


def promote_lineage_qualification(value, evaluation):
    """Structurally consistent success claim with no supporting review changes."""
    qualitative = value["qualitative_review"]
    qualitative["resolved_criteria"] = sorted(set(qualitative["resolved_criteria"]
        + qualitative["unresolved_criteria"] + qualitative["violated_criteria"]))
    for field in ("unresolved_criteria", "violated_criteria", "human_escalations"):
        qualitative[field] = []
    qualitative["state"] = "complete"
    value["reader_acceptance"] = policy.reader_acceptance_state(
        {"en": "passed", "ko": "passed"}, value["reader_acceptance"]["required_locales"])
    value["machine_summary"]["hard_findings"] = []
    value["technical_gate"] = {"state": "passed", "candidate_head": value["candidate_head"], "rehearsal": {"contract": rehearsal_contract.CONTRACT, "status": "passed", "result_sha256": "8" * 64}}
    value.update(evidence_validity="valid", replacement_qualification="qualified",
        replacement_pass_candidate=True)
    value["naturalistic_evidence"] = policy.naturalistic_summary(value, evaluation,
        value["naturalistic_evidence"]["naturalistic_resource"])


class LaunchReadinessTests(unittest.TestCase):
    """Environment scope controls, with authored Product-read expectations."""
    def setUp(self):
        import importlib.util
        import campaign
        self.temp = tempfile.TemporaryDirectory(prefix='volicord-readiness-')
        self.addCleanup(self.temp.cleanup)
        root = Path(self.temp.name)
        self.binary = root / 'install with spaces/bin/volicord'
        self.binary.parent.mkdir(parents=True)
        for name in ('volicord', 'volicord-mcp'):
            shutil.copy2('/bin/true', self.binary.with_name(name))
        self.repository = root / 'repository'; self.repository.mkdir()
        self.runtime = root / 'runtime'; self.runtime.mkdir()
        (self.runtime / 'canonical.sqlite3').write_bytes(b'support store identity')
        import campaign_self_test as support
        support.write_static_integration(self.repository, self.runtime, self.binary)
        path = campaign.ROOT / 'rebuild/validation/linux-codex-integration/launch_readiness.py'
        spec = importlib.util.spec_from_file_location('scope_readiness_test', path)
        self.owner = importlib.util.module_from_spec(spec); spec.loader.exec_module(self.owner)
        self.context = {'candidate_head': 'a' * 40, 'execution_channel': 'vscode_tool_shell',
            'host_version': 'authored-host-version', 'sandbox_mode': 'workspace-write',
            'sandbox_permissions': 'use_default', 'writable_roots': [str(self.runtime)],
            'workspace_trust': 'user_confirmed', 'hook_trust': 'user_confirmed',
            'permission_basis': 'authored-effective-policy'}
        self.hashes = [self.owner.digest(self.binary), self.owner.digest(self.binary.with_name('volicord-mcp'))]

    def probe(self, **kwargs):
        return self.owner.probe(self.binary, self.runtime, self.repository, *self.hashes,
            context=kwargs.pop('context', self.context), **kwargs)

    def first(self):
        with patch.object(self.owner, 'scoped_status', return_value=({'project_id': '1' * 32}, '2' * 64)) as status:
            value = self.probe()
            status.assert_called_once_with(self.binary, self.runtime, self.repository)
        self.assertEqual(value['execution'], 'checked')
        return value

    def test_unchanged_scope_reuses_numeric_hash_bound_result_without_execution(self):
        value = self.first()
        stdout = Path(self.temp.name) / 'stdout.log'
        stdout.write_text(json.dumps(value))
        result = Path(self.temp.name) / 'result.json'
        result.write_text(json.dumps({'exit_code': 0, 'termination': None,
            'stdout_sha256': self.owner.digest(stdout)}))
        previous = self.owner.retained_observation(stdout, result)
        with patch.object(self.owner.subprocess, 'run', side_effect=AssertionError('redundant subprocess')), \
             patch.object(self.owner.tempfile, 'TemporaryFile', side_effect=AssertionError('redundant permission write')):
            repeated = self.probe(previous=previous)
            self.assertEqual(repeated['execution'], 'reused')
            self.assertEqual(repeated['reused'], ['Runtime_write', 'scoped_status'])
            self.assertEqual(repeated['readback_sha256'], '2' * 64)
            self.assertEqual(self.probe(previous=repeated)['execution'], 'reused')
        for change in ({'exit_code': 1}, {'termination': 'timeout'}, {'stdout_sha256': 'f' * 64}):
            record = {'exit_code': 0, 'termination': None, 'stdout_sha256': self.owner.digest(stdout)}
            record.update(change); result.write_text(json.dumps(record))
            with self.assertRaises(ValueError): self.owner.retained_observation(stdout, result)

    def test_changed_host_candidate_permissions_or_trust_needs_only_scoped_probe(self):
        previous = self.first()
        for key, changed in (('candidate_head', 'b' * 40), ('execution_channel', 'codex_cli_tool_shell'),
                ('host_version', 'changed-version'), ('permission_basis', 'changed-effective-policy'),
                ('sandbox_permissions', 'require_escalated'), ('hook_trust', 'unverified')):
            context = {**self.context, key: changed}
            with self.subTest(key=key), patch.object(self.owner, 'scoped_status',
                    return_value=({'project_id': '1' * 32}, '3' * 64)) as status:
                self.assertEqual(self.probe(context=context, previous=previous)['execution'], 'checked')
                status.assert_called_once()
        for key, changed in (('sandbox_mode', 'read-only'), ('writable_roots', [])):
            with self.subTest(key=key), patch.object(self.owner.subprocess, 'run', side_effect=AssertionError('missing permission')):
                with self.assertRaisesRegex(ValueError, 'Runtime write permission missing'):
                    self.probe(context={**self.context, key: changed}, previous=previous)

    def test_relevant_configuration_and_filesystem_changes_invalidate_only_smoke(self):
        # Establish the baseline explicitly: a restrictive caller umask can
        # otherwise create the Runtime with the later 0700 mode already set.
        self.runtime.chmod(0o750)
        previous = self.first()
        config = self.repository / '.codex/config.toml'
        original = config.read_text()
        config.write_text('model = "unrelated-task-model"\n' + original)
        with patch.object(self.owner, 'scoped_status', side_effect=AssertionError('unrelated change')):
            self.assertEqual(self.probe(previous=previous)['execution'], 'reused')
        config.write_text(original.replace('timeout = 5', 'timeout = 6'))
        with patch.object(self.owner, 'scoped_status', return_value=({'project_id': '1' * 32}, '3' * 64)) as status:
            self.assertEqual(self.probe(previous=previous)['execution'], 'checked'); status.assert_called_once()
        config.write_text(original)
        self.runtime.chmod(0o700)
        with patch.object(self.owner, 'scoped_status', return_value=({'project_id': '1' * 32}, '3' * 64)) as status:
            self.assertEqual(self.probe(previous=previous)['execution'], 'checked'); status.assert_called_once()
        with patch.object(self.owner.tempfile, 'TemporaryFile', side_effect=PermissionError('sandbox denied')):
            with self.assertRaisesRegex(ValueError, 'Runtime write permission missing'): self.probe()

    def test_wrong_executable_runtime_or_submitted_observation_is_rejected(self):
        previous = self.first()
        self.binary.write_bytes(self.binary.read_bytes() + b'changed')
        with patch.object(self.owner.subprocess, 'run', side_effect=AssertionError('wrong bytes')):
            with self.assertRaisesRegex(ValueError, 'mismatch'): self.probe(previous=previous)
        shutil.copy2('/bin/true', self.binary)
        with self.assertRaisesRegex(ValueError, 'mismatch'):
            self.owner.probe(self.binary, Path(self.temp.name) / 'wrong', self.repository, *self.hashes)
        for changed in ({'status': 'failed'}, {'exit_code': 1}, {'project_id': None}, {'readback_sha256': None}):
            with self.subTest(changed=changed), self.assertRaises(ValueError): self.probe(previous={**previous, **changed})

    def test_inspection_stages_actual_hook_before_trust_without_product_or_writes(self):
        with patch.object(self.owner.subprocess, 'run', side_effect=AssertionError('inspection executed Product')), \
             patch.object(self.owner.tempfile, 'TemporaryFile', side_effect=AssertionError('inspection wrote Runtime')):
            value = self.probe(inspect=True)
        self.assertEqual(value['status'], 'unverified')
        self.assertIn(str(self.runtime), value['runtime_permission_config'])
        import shlex
        self.assertEqual(shlex.split(value['review_hook']),
            [str(self.binary), '--runtime', str(self.runtime), '--repository', str(self.repository), 'codex', 'hook'])
        with patch.object(self.owner, 'scoped_status', return_value=({'project_id': '1' * 32}, '2' * 64)):
            local = self.probe(context={**self.context, 'execution_channel': 'local_subprocess'})
        self.assertIn('other_host_tool_shell', local['unverified'])
        with patch.object(self.owner, 'scoped_status', return_value=({'project_id': '1' * 32}, '2' * 64)) as status:
            self.assertEqual(self.probe(previous=local)['execution'], 'checked'); status.assert_called_once()


class DefinitionDependencyTests(unittest.TestCase):
    def test_maintained_support_registers_every_readiness_scope_control(self):
        expected = {
            'test_unchanged_scope_reuses_numeric_hash_bound_result_without_execution',
            'test_changed_host_candidate_permissions_or_trust_needs_only_scoped_probe',
            'test_relevant_configuration_and_filesystem_changes_invalidate_only_smoke',
            'test_wrong_executable_runtime_or_submitted_observation_is_rejected',
            'test_inspection_stages_actual_hook_before_trust_without_product_or_writes',
        }
        # Inspect the maintained full registration independently of a focused
        # unittest invocation's global -k filter.
        with patch.object(unittest, 'defaultTestLoader', unittest.TestLoader()), \
             patch.object(unittest.TextTestRunner, 'run',
                return_value=SimpleNamespace(wasSuccessful=lambda: True)) as runner:
            run_contract_tests()
        names = {test.id().rsplit('.', 1)[-1] for group in runner.call_args.args[0] for test in group}
        self.assertTrue(expected <= names, 'maintained qualification support omitted readiness controls')

    def test_responsibility_matrix_and_scope_guidance_have_one_owner(self):
        import campaign
        root = campaign.ROOT / 'rebuild'
        owner = (root / 'docs/design/validation-plan.md').read_text()
        matrix = owner.split('### 3.2 Validation responsibility and evidence reuse\n', 1)[1].split('\n## ', 1)[0]
        categories = {line.split('|')[1].strip() for line in matrix.splitlines()
            if line.startswith('| ') and not line.startswith(('| Category', '| ---'))}
        self.assertEqual(categories, {'Focused tests', 'Ordered Final', 'Formal rehearsal',
            'Provider / V11 technical checks', 'Fixed browser / cost checks',
            'Current-installation smoke', 'Target / task qualification',
            'Optional Naturalistic telemetry', 'Raw integrity', 'Agent review',
            'Human observation', 'Final qualification'})
        for path in ('validation/README.md', 'docs/design/qualitative-review.md',
            'validation/dogfood/campaign-readiness.md', 'validation/dogfood/resource-observation.md'):
            text = (root / path).read_text()
            with self.subTest(path=path):
                self.assertIn('validation-plan.md#32-validation-responsibility-and-evidence-reuse', text)
                self.assertNotIn('| Category | Claim and identity/environment scope |', text)
                self.assertNotIn('resource schema 2', text)
        parser = campaign.parser()
        args = parser.parse_args(['prepare', '--campaign-root', '/unused', '--campaign-id', 'support',
            '--candidate-head', 'a' * 40, '--repositories', '/unused.json', '--tasks', '/unused-tasks.json'])
        self.assertFalse(args.observe_resources)
        self.assertIsNone(args.gate_capsule)
        self.assertIsNone(args.gate_archive)

    def test_definition_is_independent_of_v11_leaf_names_and_count(self):
        for leaves in (('new_v11_only_leaf',), ('renamed_technical_leaf', 'another_new_leaf')):
            with self.subTest(leaves=leaves), \
                 patch.object(harness, 'load_v11', return_value=SimpleNamespace(REQUIRED_STEPS=leaves)) as loader:
                definition = harness.load_definition()
            loader.assert_not_called()
            self.assertEqual(definition['technical_evidence_dependency'],
                harness.TECHNICAL_EVIDENCE_DEPENDENCY)
            self.assertNotIn('required_product_steps', definition)

    def test_technical_dependency_and_journey_topology_are_required(self):
        original = harness.load_definition()
        mutations = []
        for dependency in (None, 'unverified_gate_capsule', 'verified_prior_contract'):
            changed = copy.deepcopy(original)
            if dependency is None:
                changed.pop('technical_evidence_dependency')
            else:
                changed['technical_evidence_dependency'] = dependency
            mutations.append(changed)
        for field, value in (('journey_count', 4), ('work_count', 6),
                             ('resume_pair_count', 2), ('session_count', 9)):
            changed = copy.deepcopy(original)
            changed['campaign_topology'][field] = value
            mutations.append(changed)
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'evaluation.json'
            with patch.object(harness, 'DEFINITION', path):
                for changed in mutations:
                    with self.subTest(changed=changed.get('technical_evidence_dependency'),
                                      topology=changed['campaign_topology']):
                        path.write_text(json.dumps(changed), encoding='utf-8')
                        with self.assertRaises(ValueError):
                            harness.load_definition()


class PolicyTests(unittest.TestCase):
    def setUp(self):
        self.prep = fixtures.preparation()
        self.specs = review.criterion_specs(self.prep["index"], self.prep["rubric"])
        self.agent = fixtures.completed(self.prep)
        self.human_prep = fixtures.preparation("human")
        self.human_prep["reviewer"]["run_id"] = "b" * 32
        self.human = fixtures.completed(self.human_prep)
        self.evaluation = evaluation()
        self.technical = {"state": "passed", "candidate_head": "a" * 40, "rehearsal": {"contract": rehearsal_contract.CONTRACT, "status": "passed", "result_sha256": "8" * 64}}

    def result(self, reviews=None, technical=None):
        return policy.combine(self.evaluation, self.specs, reviews if reviews is not None else [self.agent, self.human], technical or self.technical)

    def test_scoped_reader_acceptance_keeps_detailed_browser_claims_unobserved(self):
        self.human["assessments"] = [review.observation(a["criterion_id"])
            for a in self.human["assessments"]]
        self.human["reader_acceptance"] = {"ko": {"result": "passed", "statement": "Reviewed the Korean delivery.",
            "mode": "live", "delivery_sha256": "f" * 64, "evidence_id": "viewer-ko"}}
        result = self.result()
        self.assertEqual(result["replacement_qualification"], "qualified")
        self.assertEqual(result["reader_acceptance"]["locales"], {"en": "not_observed", "ko": "passed"})
        self.assertNotIn(policy.MULTI_WORK_CRITERION, result["qualitative_review"]["resolved_criteria"])
        self.assertIn(policy.MULTI_WORK_CRITERION, result["qualitative_review"]["not_observed_criteria"])
        self.assertEqual(result["naturalistic_evidence"]["live_browser_input_and_paint"]["state"], "unresolved")

    def test_explicit_reader_locale_and_negative_observations_are_preserved(self):
        self.human["assessments"] = [review.observation(a["criterion_id"])
            for a in self.human["assessments"]]
        self.human["reader_acceptance"] = {"ko": {"result": "passed", "statement": "Reviewed the Korean delivery.",
            "mode": "live", "delivery_sha256": "f" * 64, "evidence_id": "viewer-ko"}}
        result = policy.combine(self.evaluation, self.specs, [self.agent, self.human], self.technical,
            required_reader_locales=["en", "ko"])
        self.assertEqual(result["replacement_qualification"], "unresolved")
        self.assertEqual(result["reader_acceptance"]["missing_required_locales"], ["en"])
        self.human["reader_acceptance"]["ko"]["result"] = "failed"
        self.assertEqual(self.result()["replacement_qualification"], "blocked")

    def test_historical_decision_fidelity_is_reviewable_without_user_repetition(self):
        decisions = {s["criterion_id"] for s in self.specs
            if s["name"] == "decision_comprehension_when_applicable"}
        result = self.result([self.agent])
        self.assertTrue(decisions <= set(result["qualitative_review"]["resolved_criteria"]))
        self.assertTrue(decisions.isdisjoint(result["qualitative_review"]["human_escalations"]))

    def test_qualification_rehash_cannot_normalize_missing_instance_sample(self):
        import qualification_policy as policy
        import machine_findings as m
        from resource_coverage_self_test import observation, omit
        value = {'kind': 'phase8_dogfood_result', 'schema_version': 3,
            'policy': policy.identity(), 'candidate_head': 'a' * 40,
            'evaluator_revision': 'b' * 40, 'run_nonce': 'c' * 32, **self.result()}
        resource = observation(2, purpose='naturalistic')
        value['naturalistic_evidence']['naturalistic_resource'] = resource
        value['run_id'] = m.digest(value)
        policy.validate_result(value)
        omit(resource)
        value['run_id'] = m.digest({k: v for k, v in value.items() if k != 'run_id'})
        with self.assertRaisesRegex(ValueError, 'running instance lacks tick sample'):
            policy.validate_result(value)


    def test_sparse_interaction_coverage_is_unresolved_not_product_failure(self):
        cid = "campaign/campaign_interaction/interaction_coverage_adequacy"
        for value in (self.agent, self.human):
            a = next(a for a in value["assessments"] if a["criterion_id"] == cid)
            a["assessment"] = "insufficient_evidence"
        result = self.result()
        self.assertEqual(result["replacement_qualification"], "unresolved")
        self.assertIn(cid, result["qualitative_review"]["unresolved_criteria"])
        self.assertEqual(result["qualitative_review"]["violated_criteria"], [])
        self.assertFalse(result["replacement_pass_candidate"])

    def test_interaction_coverage_requires_independent_agent_review_and_blocks_violation(self):
        cid = "campaign/campaign_interaction/interaction_coverage_adequacy"
        a = next(a for a in self.agent["assessments"] if a["criterion_id"] == cid)
        a["assessment"] = "not_reviewed"
        self.assertEqual(self.result()["replacement_qualification"], "unresolved")
        for value in (self.agent, self.human):
            next(a for a in value["assessments"] if a["criterion_id"] == cid)["assessment"] = "violated"
        self.assertEqual(self.result()["replacement_qualification"], "blocked")

    def test_coverage_gap_routes_to_evidence_review_without_inventing_human_experience(self):
        cid = policy.COVERAGE_CRITERION
        criterion = next(a for a in self.agent["assessments"] if a["criterion_id"] == cid)
        fixtures.fill(criterion, self.prep, "insufficient_evidence")
        handoff = review.validate_value(self.prep, "d" * 64, self.agent)["completion_preflight"]
        self.assertIn(cid, handoff["targeted_escalations"]["evidence_gap_criterion_ids"])
        result = self.result([self.agent])
        self.assertNotIn(cid, result['qualitative_review']['human_escalations'])
        self.assertIn(cid, result['qualitative_review']['unresolved_criteria'])
        stronger = copy.deepcopy(self.agent)
        stronger['reviewer']['run_id'] = 'c' * 32
        fixtures.fill(next(a for a in stronger['assessments'] if a['criterion_id'] == cid), self.prep)
        # Authored controls supply actual citations, not a confidence/count shortcut.
        result = self.result([self.agent, stronger, self.human])
        self.assertIn(cid, result['qualitative_review']['resolved_criteria'])
        self.assertNotIn(cid, result['qualitative_review']['human_escalations'])
        # Human-only experience still requires its own direct observation.
        self.assertEqual(self.result([self.agent, stronger])['reader_acceptance']['state'], 'unresolved')
        # A human assessment cannot supply the separate independent agent inspection.
        self.agent["assessments"][self.agent["assessments"].index(criterion)] = review.observation(cid)
        review.validate_value(self.prep, "d" * 64, self.agent)
        result = self.result()
        self.assertEqual(result["replacement_qualification"], "unresolved")
        self.assertIn(cid, result["qualitative_review"]["unresolved_criteria"])

    def test_required_interaction_criterion_cannot_be_omitted(self):
        with self.assertRaisesRegex(ValueError, "requires interaction coverage"):
            policy.combine(self.evaluation, [s for s in self.specs if s["name"] != "interaction_coverage_adequacy"],
                [self.agent, self.human], self.technical)

    def test_learning_intent_is_not_an_optional_not_observed_shortcut(self):
        spec = {"group": "interaction", "name": "learning_fork_value", "workload_intent": "learning_collaborative"}
        self.assertFalse(policy.nonblocking_not_observed(spec))
        spec["workload_intent"] = "routine_bounded"
        self.assertTrue(policy.nonblocking_not_observed(spec))

    def test_declared_qualification_contract_matches_executable_policy(self):
        definition = json.loads(Path(__file__).with_name("evaluation.json").read_text())
        self.assertEqual(definition["qualification_policy"], policy.contract())

    def test_agent_covers_semantics_human_only_targeted_observations(self):
        value = self.result([self.agent])
        self.assertTrue(value["qualitative_review"]["resolved_criteria"])
        self.assertTrue(all('/live_viewer/' in c
            or c.endswith('/decision_comprehension_when_applicable')
            for c in value["qualitative_review"]["human_escalations"]))
        self.assertEqual(value["naturalistic_evidence"]["multi_work_structural_continuity"]["state"],
            "passed")
        self.assertEqual(value["naturalistic_evidence"]["multi_work_viewer_comprehension"]["state"],
            "unresolved")
        self.assertEqual(value["replacement_qualification"], "unresolved")
        self.assertFalse(value["phase_9_ready"])
        required = {s["criterion_id"] for s in self.specs if review.human_only(s)}
        for i, a in enumerate(self.human["assessments"]):
            if a["criterion_id"] not in required:
                self.human["assessments"][i] = review.observation(a["criterion_id"])
        review.validate_value(self.human_prep, "d" * 64, self.human)
        self.assertEqual(self.result()["replacement_qualification"], "qualified")
        self.assertFalse(self.result()["phase_9_ready"])

    def test_semantic_disagreement_does_not_invalidate_campaign_integrity(self):
        criterion = next(a for a in self.agent["assessments"]
            if a["criterion_id"].endswith("/hidden_material_discovery_quality"))
        criterion["assessment"] = "violated"
        result = self.result()
        self.assertEqual(result["replacement_qualification"], "unresolved")
        self.assertNotIn("campaign_control_coverage", result)

    def test_not_observed_opportunity_is_distinct_and_nonblocking(self):
        criterion = next(a for a in self.agent["assessments"]
            if a["criterion_id"].endswith("/hidden_material_discovery_quality"))
        criterion["assessment"] = "not_observed"
        criterion["evidence"] = []
        criterion["criterion_observations"] = []
        human_criterion = next(a for a in self.human["assessments"]
            if a["criterion_id"] == criterion["criterion_id"])
        self.human["assessments"][self.human["assessments"].index(human_criterion)] = review.observation(criterion["criterion_id"])
        result = self.result()
        self.assertEqual(result["replacement_qualification"], "qualified")
        self.assertIn(criterion["criterion_id"], result["qualitative_review"]["not_observed_criteria"])
        self.assertNotIn(criterion["criterion_id"], result["qualitative_review"]["resolved_criteria"])
        self.assertNotIn(criterion["criterion_id"], result["qualitative_review"]["violated_criteria"])

    def test_hard_integrity_neither_agent_nor_human_can_override(self):
        self.evaluation["works"][0]["findings"] = [m.finding("raw_hash", "confirmed_violation", {"mismatch": True})]
        for reviews in ([self.agent], [self.human], [self.agent, self.human]):
            self.assertEqual(self.result(reviews)["replacement_qualification"], "blocked")
        self.assertEqual(policy.combine(self.evaluation, self.specs, [], self.technical, evidence_validity="invalid")["replacement_qualification"], "blocked")

    def test_semantic_machine_indeterminacy_is_review_support(self):
        finding = m.finding("appropriate_inquiry_outcome", "indeterminate", {"observed": "ambiguous"})
        self.evaluation["works"][0]["findings"] = [finding]
        value = self.result()
        self.assertEqual(value["replacement_qualification"], "qualified")
        self.assertIn(self.evaluation["works"][0]["work_slot_id"] + "/appropriate_inquiry_outcome",
            value["machine_summary"]["review_support_findings"])


    def test_structural_continuity_and_viewer_comprehension_are_independent(self):
        value = self.result()
        naturalistic = value["naturalistic_evidence"]
        self.assertEqual(naturalistic["multi_work_structural_continuity"]["state"], "passed")
        self.assertEqual(naturalistic["multi_work_viewer_comprehension"]["state"], "satisfied")
        journey = next(item for item in self.evaluation["journeys"]
                       if item["journey_id"] == "journey-volicord")
        finding = next(item for item in journey["findings"]
                       if item["check"] == "journey_work_history")
        journey["findings"][journey["findings"].index(finding)] = m.finding(
            "journey_work_history", "confirmed_violation", {"missing_checkpoint": True})
        value = self.result()
        self.assertEqual(value["naturalistic_evidence"]["multi_work_structural_continuity"]["state"],
            "violated")
        self.assertEqual(value["naturalistic_evidence"]["multi_work_viewer_comprehension"]["state"],
            "satisfied")
        self.assertEqual(value["replacement_qualification"], "blocked")

    def test_summary_uses_only_exact_volicord_multi_work_criterion(self):
        cid = policy.MULTI_WORK_CRITERION
        other = "journey-small-python/viewer_snapshot/multiple_work_organization"
        spec = copy.deepcopy(next(s for s in self.specs if s["criterion_id"] == cid))
        spec.update(criterion_id=other, sample_id="journey-small-python", group="viewer_snapshot", name="multiple_work_organization", locale=None)
        self.specs.append(spec)
        assessment = copy.deepcopy(next(a for a in self.agent["assessments"] if a["criterion_id"] == cid))
        assessment.update(criterion_id=other, assessment="satisfied")
        self.agent["assessments"].append(assessment)
        for value in (self.agent, self.human):
            next(a for a in value["assessments"] if a["criterion_id"] == cid)["assessment"] = "not_reviewed"
        result = self.result()
        self.assertIn("journey-small-python/viewer_snapshot/multiple_work_organization",
            result["qualitative_review"]["resolved_criteria"])
        self.assertEqual(result["naturalistic_evidence"]["multi_work_viewer_comprehension"]["state"],
            "unresolved")
        self.assert_valid_summary(result, "multi_work_viewer_comprehension")

    def test_browser_summary_requires_every_exact_locale_and_preserves_violation(self):
        ids = policy.browser_criteria()
        self.assertEqual(set(ids), {s["criterion_id"] for s in self.specs
            if s["group"] == "live_viewer" and s["name"] == "browser_input_and_paint_responsiveness"})
        for cid in ids:
            next(a for a in self.agent["assessments"] if a["criterion_id"] == cid)["assessment"] = "not_reviewed"
        for states, expected in ((("satisfied", "not_reviewed"), "unresolved"),
                (("satisfied", "violated"), "violated"),
                (("not_reviewed", "violated"), "violated"),
                (("satisfied", "satisfied"), "satisfied")):
            with self.subTest(states=states):
                for cid, state in zip(ids, states):
                    next(a for a in self.human["assessments"] if a["criterion_id"] == cid)["assessment"] = state
                result = self.result()
                self.assertEqual(result["naturalistic_evidence"]["live_browser_input_and_paint"]["state"], expected)
                self.assert_valid_summary(result, "live_browser_input_and_paint")
        # Neither another repository nor a similar locale can supply a required ID.
        for impostor in (ids[1].replace("journey-volicord", "journey-small-python"),
                ids[1].replace("/ko/", "/ko-extra/")):
            result = self.result()
            result["qualitative_review"]["resolved_criteria"].remove(ids[1])
            result["qualitative_review"]["resolved_criteria"].append(impostor)
            self.assertEqual(policy._criterion_state(result, ids), "unresolved")

    def assert_valid_summary(self, result, summary):
        value = {"kind": "phase8_dogfood_result", "schema_version": 3,
            "policy": policy.identity(), "candidate_head": "a" * 40,
            "evaluator_revision": "b" * 40, "run_nonce": "c" * 32, **result}
        value["run_id"] = m.digest(value)
        policy.validate_result(value)
        value["naturalistic_evidence"][summary]["state"] = "satisfied" if (
            value["naturalistic_evidence"][summary]["state"] != "satisfied") else "unresolved"
        value["run_id"] = m.digest({k: v for k, v in value.items() if k != "run_id"})
        with self.assertRaisesRegex(ValueError, "naturalistic evidence"):
            policy.validate_result(value)

    def test_exact_journey_work_resume_and_session_topology_is_mandatory(self):
        mutations = []
        duplicate = copy.deepcopy(self.evaluation)
        duplicate["works"][-1] = copy.deepcopy(duplicate["works"][0])
        mutations.append(duplicate)
        missing_resume = copy.deepcopy(self.evaluation)
        next(item for item in missing_resume["works"]
             if item["work_slot_id"] == "journey-small-python-work-a")["resume_pair"] = False
        mutations.append(missing_resume)
        wrong_sessions = copy.deepcopy(self.evaluation)
        wrong_sessions["coverage"]["fresh_sessions"] = 9
        mutations.append(wrong_sessions)
        for changed in mutations:
            with self.assertRaises(ValueError):
                policy.combine(changed, self.specs, [self.agent, self.human], self.technical)

    def test_legitimate_decision_absence_is_separate_from_required_missing_authority(self):
        agent = copy.deepcopy(self.agent)
        human = copy.deepcopy(self.human)
        for a in agent["assessments"]:
            if a["criterion_id"].endswith("/displayed_decision_comprehension"):
                fixtures.fill(a, self.prep, "not_applicable")
                a["applicability_reason"] = {"code": "no_user_decision_in_scope",
                    "reasoning": "Authored fixture: actual Work scope legitimately required no user Decision."}
        for i,a in enumerate(human["assessments"]):
            if a["criterion_id"].endswith("/displayed_decision_comprehension"):
                human["assessments"][i] = review.observation(a["criterion_id"])
        review.validate_value(self.prep, "d" * 64, agent)
        result = self.result([agent, human])
        ids = [s["criterion_id"] for s in self.specs if s["name"] == "displayed_decision_comprehension"]
        self.assertTrue(set(ids) <= set(result["qualitative_review"]["resolved_criteria"]))
        missing = copy.deepcopy(agent)
        for a in missing["assessments"]:
            if a["criterion_id"] in ids:
                fixtures.fill(a, self.prep, "insufficient_evidence")
                a["applicability_reason"] = None
        result = self.result([missing, human])
        self.assertTrue(set(ids) <= set(result["qualitative_review"]["not_observed_criteria"]))
        self.assertEqual(result["reader_acceptance"]["state"], "unresolved")
        # Even an independently legitimate display absence cannot waive required authority.
        authority = next(a for a in agent["assessments"] if "/authority/" in a["criterion_id"])
        authority["assessment"] = "violated"
        result = self.result([agent])
        self.assertIn(authority["criterion_id"], result["qualitative_review"]["violated_criteria"])
        self.assertEqual(result["replacement_qualification"], "blocked")

    def test_insufficient_and_missing_technical_gate_cannot_pass(self):
        for a in self.agent["assessments"]:
            a["assessment"] = "insufficient_evidence"
            a["evidence"] = []
        self.assertEqual(self.result([self.agent])["replacement_qualification"], "unresolved")
        self.assertEqual(self.result([self.human], {"state": "not_provided"})["replacement_qualification"], "unresolved")
        self.assertEqual(self.result([self.human], {"state": "failed"})["replacement_qualification"], "blocked")

    def test_completed_qualitative_reviews_cannot_manufacture_technical_success(self):
        for technical, expected in (({'state': 'not_provided'}, 'unresolved'),
                                    ({'state': 'failed'}, 'blocked')):
            with self.subTest(technical=technical):
                result = self.result([self.agent, self.human], technical)
                self.assertEqual(result['qualitative_review']['state'], 'complete')
                self.assertEqual(result['replacement_qualification'], expected)
                self.assertFalse(result['replacement_pass_candidate'])

    def test_one_missing_repository_class_cli_observation_is_a_bounded_gap(self):
        missing = copy.deepcopy(self.agent)
        for assessment in missing["assessments"]:
            if assessment["criterion_id"].startswith("polyglot-medium/cli/"):
                assessment["assessment"] = "insufficient_evidence"
                assessment["evidence"] = []
        human = copy.deepcopy(self.human)
        for index, assessment in enumerate(human["assessments"]):
            if "/cli/" in assessment["criterion_id"]:
                human["assessments"][index] = review.observation(assessment["criterion_id"])
        result = self.result([missing, human])
        gaps = [cid for cid in result["qualitative_review"]["unresolved_criteria"]
                if cid.startswith("polyglot-medium/cli/")]
        self.assertEqual(len(gaps), 7)
        self.assertEqual(result["qualitative_review"]["unresolved_criteria"], gaps)
        self.assertEqual(result["replacement_qualification"], "unresolved")

    def test_conflict_requires_explicit_targeted_human_resolution(self):
        cid = self.agent["assessments"][0]["criterion_id"]
        negative = copy.deepcopy(self.agent)
        negative["reviewer"]["run_id"] = "c" * 32
        negative["assessments"][0]["assessment"] = "violated"
        result = self.result([self.agent, negative, self.human])
        self.assertIn(cid, result["qualitative_review"]["human_escalations"])
        self.human["resolves_review_runs"] = {cid: [self.agent["reviewer"]["run_id"], negative["reviewer"]["run_id"]]}
        self.assertEqual(self.result([self.agent, negative, self.human])["replacement_qualification"], "qualified")
        self.agent["resolves_review_runs"] = self.human["resolves_review_runs"]
        with self.assertRaisesRegex(ValueError, "only human"):
            review.validate_value(self.prep, "d" * 64, self.agent)

    def test_additional_outcome_insufficiency_retains_evidence_gap_without_human_escalation(self):
        cid = "journey-volicord-work-a/authority/additional-durability"
        agent_extra = fixtures.fill(review.observation(cid), self.prep, "insufficient_evidence")
        agent_extra["authority"] = fixtures.assessment()
        agent_extra["authority"]["authority_relation_to_outcome"] = "uncertain"
        self.agent["additional_outcomes"] = [{"sample_id": "journey-volicord-work-a", "finding": agent_extra}]
        review.validate_value(self.prep, "d" * 64, self.agent)

        human_extra = fixtures.fill(review.observation(cid), self.human_prep)
        human_extra["authority"] = fixtures.assessment()
        self.human["additional_outcomes"] = [{"sample_id": "journey-volicord-work-a", "finding": human_extra}]
        gap = self.result([self.agent])
        self.assertIn(cid, gap['qualitative_review']['unresolved_criteria'])
        self.assertNotIn(cid, gap['qualitative_review']['human_escalations'])
        self.human["resolves_review_runs"] = {cid: [self.agent["reviewer"]["run_id"]]}
        review.validate_value(self.human_prep, "d" * 64, self.human)
        result = self.result()
        self.assertEqual(result["replacement_qualification"], "qualified")
        self.assertFalse(result["phase_9_ready"])

    def test_explicit_operator_action_is_append_only_and_binds_complete_state(self):
        import review_operations as ops
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            path = root / 'qualification.json'
            value = {"kind": "phase8_dogfood_result", "schema_version": 3, "policy": policy.identity(),
                "candidate_head": "a" * 40, "evaluator_revision": "b" * 40, "run_nonce": "c" * 32,
                "evidence_set": {"path": "evidence-set.json", "sha256": "d" * 64},
                "evaluation_run": {"run_id": "e" * 64, "sha256": "f" * 64}, "qualitative_review_runs": [],
                **self.result()}
            value["run_id"] = m.digest(value)
            policy.validate_result(value)
            original = ops.encoded(value)
            path.write_bytes(original)
            (root / 'inputs.json').write_bytes(ops.encoded({"campaign_root": str(root / 'source-campaign')}))
            inputs = {"campaign_root": str(root / 'source-campaign')}
            with patch.object(policy, 'read_qualification', return_value=(value, original, inputs)) as verify:
                approval = policy.approve(path, root / 'approval', operator='synthetic operator', statement='approve-phase-9')
                verify.assert_called_once_with(path)
                self.assertTrue(approval['phase_9_ready'])
                self.assertEqual(policy.verify_approval(root / 'approval/approval.json', path), approval)
                self.assertEqual(approval['qualification_sha256'], ops.digest(original))
                self.assertEqual((root / 'approval/qualification.json').read_bytes(), original)
                with self.assertRaises(ValueError):
                    policy.approve(path, root / 'approval', operator='synthetic operator', statement='approve-phase-9')
            self.assertEqual(path.read_bytes(), original)
            value['phase_9_ready'] = True
            value['run_id'] = m.digest({k: v for k,v in value.items() if k != 'run_id'})
            with self.assertRaises(ValueError):
                policy.validate_result(value)

    def test_approval_refuses_missing_required_review(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'qualification.json'
            path.write_text(json.dumps({"replacement_qualification": "unresolved"}))
            with patch.object(policy, 'read_qualification', return_value=({"replacement_qualification": "unresolved"}, b'{}', {})):
                with self.assertRaisesRegex(ValueError, 'cannot replace'):
                    policy.approve(path, Path(directory) / 'approval', operator='operator', statement='approve-phase-9')
            self.assertFalse((Path(directory) / 'approval').exists())


class GateTechnicalBoundaryTests(unittest.TestCase):
    """Actual gate entrypoint/archive/consumer flow with synthetic expensive owners."""

    @classmethod
    def setUpClass(cls):
        import contextlib
        import io
        import runpy

        root = Path(__file__).resolve().parents[3]
        entrypoint = root / 'rebuild/validation/end-to-end/multi-repository/gate_entrypoint_self_test.py'
        cls.temp = tempfile.TemporaryDirectory(prefix='volicord-technical-boundary-')
        cls.addClassCleanup(cls.temp.cleanup)
        parent = Path(cls.temp.name)
        import campaign
        import campaign_self_test as campaign_fixtures
        cls.binary = parent / 'bin/volicord'
        campaign_fixtures.write_fake_binary(cls.binary)
        cls.artifacts = campaign.bind_candidate_artifacts(cls.binary)
        entrypoint_fixture = runpy.run_path(str(entrypoint))
        candidate, _, _, _ = entrypoint_fixture['make_candidate'](parent)
        # Stage the evidence producer and validator under the same candidate
        # root so every process receipt uses the same checkout coordinates.
        owners_path = entrypoint_fixture['copy_gate_result_fixtures'](candidate)
        # The reuse consumer also publishes a collector revision witness. Its
        # isolated Git commit must contain the exact retained producer bytes,
        # rather than the entrypoint fixture's deliberately stubbed owners.
        import collection_runs
        cls.collector_producers = {}
        for name, source in collection_runs.producer_paths().items():
            target = candidate / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, target)
            cls.collector_producers[name] = target
        shutil.copy2(root / 'rebuild/scripts/check-validation-report',
            candidate / 'rebuild/scripts/check-validation-report')
        cls.collector_repository = candidate
        assert entrypoint_fixture['git'](candidate, 'add', '.').returncode == 0
        assert entrypoint_fixture['git'](candidate, '-c', 'user.name=Validation Fixture',
            '-c', 'user.email=validation@example.invalid', 'commit', '-qm',
            'maintained V11 validator fixture').returncode == 0
        runner = runpy.run_path(str(candidate / 'rebuild/scripts/validate'))
        namespace = runner['run_gate'].__globals__
        gate = runner['load_gate_module']()
        archive_builder = runner['load_evidence_archive_module']()
        collect = archive_builder.create_review_archive
        creation_signal = None

        def archive(**kwargs):
            try:
                if creation_signal is not None:
                    os.kill(os.getpid(), creation_signal)
                return collect(**kwargs)
            except (OSError, RuntimeError, ValueError) as error:
                raise AssertionError('synthetic archive fixture invalid') from error
        with patch.object(sys, 'path', [str(owners_path.parent), *sys.path]):
            owners_fixture = runpy.run_path(str(owners_path))
        fixtures = owners_fixture['admission_overrides'].__globals__
        cls.candidate = entrypoint_fixture['git'](
            candidate, 'rev-parse', 'HEAD').stdout.strip()
        owners = owners_fixture['Owners'](candidate / 'rebuild/.local/validation/synthetic-owners')
        admitted = gate.evaluate_admission(
            authorization_assertion=gate.AUTHORIZATION_ASSERTION,
            provider_authorization_assertion=gate.PROVIDER_AUTHORIZATION_ASSERTION,
            provider_model='synthetic-model', external_network='available',
            artifact_root=parent / 'admission', command_runner=owners_fixture['unused_command_runner'],
            runner_path=candidate / 'rebuild/scripts/validate',
            overrides={**owners_fixture['admission_overrides'](),
                'candidate_identity_and_clean_worktree': gate.repository_check()[0]},
            environment_evidence=owners_fixture['synthetic_environment_evidence'](),
            dependency_evidence=gate.dependency_snapshot(cls.candidate))
        assert admitted['eligible'], admitted
        blocked_admission = gate.evaluate_admission(
            authorization_assertion=gate.AUTHORIZATION_ASSERTION,
            provider_authorization_assertion=gate.PROVIDER_AUTHORIZATION_ASSERTION,
            provider_model='synthetic-model', external_network='unavailable',
            artifact_root=parent / 'blocked-admission',
            command_runner=owners_fixture['unused_command_runner'],
            runner_path=candidate / 'rebuild/scripts/validate',
            overrides={**owners_fixture['admission_overrides'](),
                'candidate_identity_and_clean_worktree': gate.repository_check()[0]},
            environment_evidence=owners_fixture['synthetic_environment_evidence'](),
            dependency_evidence=gate.dependency_snapshot(cls.candidate))
        assert not blocked_admission['eligible']
        original_orchestrate = gate.orchestrate
        rehearsal_fixtures = runpy.run_path(str(root / 'rebuild/validation/dogfood/rehearsal_test_support.py'))
        stopped_directory = None
        admission_control = None

        def orchestrate(**kwargs):
            if admission_control:
                receipt = kwargs['gate_directory'] / 'admission.json'
                if admission_control == 'missing':
                    receipt.unlink()
                else:
                    value = json.loads(receipt.read_bytes())
                    value.update(status='blocked', eligible=False, blocking_classification='authorization_blocked')
                    runner['write_json'](receipt, value)
            return original_orchestrate(**kwargs,
                contract_execution_owner=lambda summary: rehearsal_fixtures['fake_contract_evidence'](
                    summary['commands'], gate.gate_evidence.qualification_input(
                        admitted, gate.gate_evidence.COVERAGE_MAPPING_PATH)))

        interrupt_rehearsal_publication = False

        def capture_rehearsal(directory, argv, env):
            import rehearsal as rehearsal_runner

            owners.counts['rehearsal'] += 1
            head = argv[argv.index('--candidate-head') + 1]
            final = Path(argv[argv.index('--final-artifact') + 1])
            output = Path(argv[argv.index('--output') + 1])
            value, execution, path = rehearsal_fixtures['fake_owner'](
                output, head, gate.sha256(final), directory.parent.name, env[gate.final_evidence.BINDING_HASH_ENV])
            value.update(gate.REHEARSAL['expected_from_dependencies'](admitted['dependency_snapshot']['dogfood_rehearsal']))
            # Bind the authored result to the executables used by the actual preparation consumer.
            hashes = {name: binding['sha256'] for name, binding in cls.artifacts.items()}
            value['executables'] = value['pipeline']['executables'] = hashes
            boundaries = value['pipeline']['boundary_evidence']
            boundaries['retention']['result']['candidate_cli_sha256'] = hashes['volicord']
            for route in boundaries['launch']['routes']:
                route.update(cli_sha256=hashes['volicord'], mcp_sha256=hashes['volicord-mcp'])
            boundaries['resource']['result']['candidate_mcp_sha256'] = hashes['volicord-mcp']
            receipt = io.StringIO()
            atomic = rehearsal_runner.c.atomic_write_bytes

            def write_with_interrupt(destination, body, *, before_replace=None):
                if destination == path and before_replace is not None:
                    def interrupt():
                        os.kill(os.getpid(), signal.SIGTERM)
                        before_replace()
                    return atomic(destination, body, before_replace=interrupt)
                return atomic(destination, body, before_replace=before_replace)

            publication = (patch.object(rehearsal_runner.c, 'atomic_write_bytes', side_effect=write_with_interrupt)
                           if interrupt_rehearsal_publication else contextlib.nullcontext())
            with contextlib.redirect_stdout(receipt), publication:
                rehearsal_runner.publish_rehearsal(path.parent, value,
                    SimpleNamespace(records=value['processes'], teardown_errors=[]), None)
            if interrupt_rehearsal_publication:
                assert value['status'] == 'failed' and value['failure_kind'] == 'TerminationSignal'
                execution.update(outcome='failed', exit_code=1, wrapper_exit_code=1)
            else:
                assert value['status'] == 'passed', (path.parent / 'failure.txt').read_text()
            stdout = receipt.getvalue().encode()
            Path(execution['stdout']).write_bytes(stdout)
            execution['streams']['stdout'] = gate.gate_evidence.bytes_identity(stdout)
            execution.update(working_directory=str(candidate), argv=list(argv))
            (directory / 'result.json').write_text(json.dumps(execution))
            return execution

        final_control = None

        def aggregate(label, commands):
            assert label == 'final' and commands == namespace['FINAL_COMMANDS']
            summary, path = owners.final()
            summary['working_directory'] = str(candidate)
            summary['failure_count'] = sum(command['exit_code'] != 0
                for command in summary['commands'])
            for index, command in enumerate(summary['commands'], start=1):
                command['working_directory'] = str(candidate)
                directory = path.parent / f'{index:02d}'
                directory.mkdir()
                command['artifact_directory'] = str(directory)
                for stream in gate.gate_evidence.STREAM_NAMES:
                    stream_path = directory / f'{stream}.log'
                    stream_path.write_bytes(b'')
                    command[stream] = str(stream_path)
            if final_control in ('interrupted', 'interrupted_summary_write_failed'):
                summary.update(outcome='interrupted', command_count=2, failure_count=1,
                    stop_cause={'kind': 'interruption', 'signal': 15},
                    unstarted_commands=[list(argv) for argv in commands[2:]])
                del summary['commands'][2:]
                summary['commands'][1].update(outcome='terminated', wrapper_exit_code=143,
                    stop_cause=summary['stop_cause'])
                if final_control == 'interrupted_summary_write_failed':
                    raise gate.gate_evidence.SummaryWriteError(path.parent, summary)
                runner['write_json'](path, summary)
                raise runner['ValidationInterrupted'](15, summary, path.parent)
            if final_control == 'summary_write_failed':
                raise gate.gate_evidence.SummaryWriteError(path.parent, summary)
            if final_control == 'build_boundary_refused':
                summary.update(outcome='failed', failure_count=1)
                summary['commands'][0].update(outcome='build_boundary_refused', wrapper_exit_code=2)
            elif final_control == 'late_leaf':
                summary['commands'][-1]['ended_monotonic_ns'] = 181_500_000_000
            for command in summary['commands']:
                directory = Path(command['artifact_directory'])
                runner['write_json'](directory / 'result.json', {
                    key: value for key, value in command.items() if key != 'artifact_directory'})
            runner['write_json'](path, summary)
            if final_control == 'missing_result':
                path.unlink()
            elif final_control == 'invalid_result':
                path.write_bytes(b'{"partial":')
            return summary, path.parent

        def json_command(command_runner, directory, argv):
            # Replace only costly owners; run_gate still owns their sequencing,
            # Final binding, publication checks, collection and independent verification.
            if directory.name == stopped_directory:
                return None, command_runner(directory, argv)
            if '--live' in argv:
                value, execution, path = owners.provider(cls.candidate)
                target = Path(argv[argv.index('--evidence-output') + 1])
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(path, target)
                return value, retain_wrapper(directory, argv, execution)
            if argv[1] == 'preflight':
                value, execution = owners.preflight(cls.candidate, Path(argv[-1]), directory.parent.name)
                execution = {**execution, 'wrapper_exit_code': execution['exit_code'],
                    'outcome': 'succeeded' if execution['exit_code'] == 0 else 'failed',
                    'cleanup': {'complete': True, 'signals_sent': [], 'error_kinds': []}}
                return value, retain_wrapper(directory, argv, execution)
            assert argv[1] == 'credential-audit', argv
            value, execution = owners.audit(Path(argv[-1]))
            return value, retain_wrapper(directory, argv, execution)

        def retain_wrapper(directory, argv, execution):
            directory.mkdir(parents=True, exist_ok=True)
            stage_directories = [value[0] for value in gate.gate_evidence.STAGE_INVOCATIONS.values()]
            minute = stage_directories.index(directory.name) + 1
            receipt = {**execution, 'argv': list(argv), 'working_directory': str(candidate),
                'started_at': f'2026-08-21T00:0{minute}:00.000000+00:00',
                'ended_at': f'2026-08-21T00:0{minute}:00.001000+00:00', 'duration_ms': 1.0,
                'started_monotonic_ns': minute * 60_000_000_000,
                'ended_monotonic_ns': minute * 60_000_000_000 + 1_000_000}
            runner['write_json'](directory / 'result.json', receipt)
            return receipt

        original_run = namespace['run_in_directory']
        real_aggregate = namespace['run_aggregate']
        damage_v11 = None
        verification_signal = None

        def run_command(directory, argv, *, env=None):
            if verification_signal is not None and directory.name == (
                    stopped_directory or 'evidence-archive-verification'):
                return original_run(directory, (sys.executable, '-c',
                    'import os, signal, sys, time; os.kill(os.getppid(), int(sys.argv[1])); time.sleep(30)',
                    str(verification_signal)), env=env)
            if argv[0] == str(gate.DOGFOOD_REHEARSAL):
                return capture_rehearsal(directory, argv, env)
            if argv[:2] == (str(gate.HARNESS), 'run'):
                value, execution = owners.v11(cls.candidate, owners.final_path,
                    Path(argv[argv.index('--output-dir') + 1]))
                if damage_v11 == 'publication_only':
                    value.update(status='failed', phase_8_ready=False)
                    value['qualification']['status'] = 'failed'
                    value['qualification']['publication'].update(status='failed', build_source_valid=False)
                    runner['write_json'](owners.v11_root / 'result.json', value)
                    execution.update(exit_code=1, wrapper_exit_code=1, outcome='failed')
                elif damage_v11:
                    (owners.v11_root / 'result.json').write_bytes(b'{"partial":')
                if damage_v11 == 'result_and_final_stdout':
                    final = json.loads(owners.final_path.read_bytes())
                    Path(final['commands'][-1]['stdout']).write_bytes(b'different Final output')
                return retain_wrapper(directory, argv, execution)
            return original_run(directory, argv, env=env)

        stdout, stderr = io.StringIO(), io.StringIO()
        with patch.dict(fixtures, HEAD=cls.candidate, FINAL_COMMANDS=namespace['FINAL_COMMANDS']), \
                patch.dict(namespace, load_gate_module=lambda: gate,
                    load_evidence_archive_module=lambda: archive_builder, run_aggregate=aggregate,
                    run_in_directory=run_command), \
                patch.object(archive_builder, 'create_review_archive', side_effect=archive), \
                patch.object(gate, 'evaluate_admission', return_value=admitted), \
                patch.object(gate, 'orchestrate', side_effect=orchestrate), \
                patch.object(gate, 'run_json_command', side_effect=json_command), \
                contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            arguments = [
                '--external-network', 'available', '--authorize-external-transmission',
                gate.AUTHORIZATION_ASSERTION, '--authorize-provider-source-transmission',
                gate.PROVIDER_AUTHORIZATION_ASSERTION, '--provider-model', 'synthetic-model']
            code = runner['run_gate'](arguments)
            assert owners.counts == {'rehearsal': 1, 'final': 1, 'provider': 1, 'preflight': 1, 'v11': 1, 'audit': 1}
            invalid_stdout, invalid_stderr = io.StringIO(), io.StringIO()
            damage_v11 = 'result'
            with contextlib.redirect_stdout(invalid_stdout), contextlib.redirect_stderr(invalid_stderr):
                invalid_code = runner['run_gate'](arguments)
            assert invalid_code == 1 and owners.counts['audit'] == 2
            damaged_final_stdout, damaged_final_stderr = io.StringIO(), io.StringIO()
            damage_v11 = 'result_and_final_stdout'
            with contextlib.redirect_stdout(damaged_final_stdout), contextlib.redirect_stderr(damaged_final_stderr):
                damaged_final_code = runner['run_gate'](arguments)
            damaged_final_path = Path(next(line.removeprefix('evidence capsule: ')
                for line in damaged_final_stderr.getvalue().splitlines() if line.startswith('evidence capsule: ')))
            cls.final_drift_after_v11 = damaged_final_code, damaged_final_path
            publication_stderr = io.StringIO()
            damage_v11 = 'publication_only'
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(publication_stderr):
                publication_code = runner['run_gate'](arguments)
            publication_path = Path(next(line.removeprefix('evidence capsule: ')
                for line in publication_stderr.getvalue().splitlines() if line.startswith('evidence capsule: ')))
            cls.v11_publication_failure = publication_code, publication_path
            damage_v11 = None
            interrupt_rehearsal_publication = True
            before = owners.counts.copy()
            trace = io.StringIO()
            previous_handler = signal.getsignal(signal.SIGTERM)
            runner['process_capture'].install_cli_termination_handler()
            try:
                with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(trace):
                    interrupted_code = runner['run_gate'](arguments)
            finally:
                signal.signal(signal.SIGTERM, previous_handler)
                interrupt_rehearsal_publication = False
            cls.interrupted_rehearsal_publication_path = Path(next(line.removeprefix('evidence capsule: ')
                for line in trace.getvalue().splitlines() if line.startswith('evidence capsule: ')))
            assert interrupted_code == 1 and owners.counts == {
                **before, 'final': before['final'] + 1, 'rehearsal': before['rehearsal'] + 1}
            cls.admission_controls = {}
            for admission_control in ('modified', 'missing'):
                trace = io.StringIO()
                with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(trace):
                    refused = runner['run_gate'](arguments)
                path = Path(next(line.removeprefix('evidence capsule: ')
                    for line in trace.getvalue().splitlines() if line.startswith('evidence capsule: ')))
                cls.admission_controls[admission_control] = refused, path
            admission_control = None
            cls.final_controls = {}
            for final_control in ('interrupted', 'missing_result', 'invalid_result', 'build_boundary_refused',
                                  'summary_write_failed', 'interrupted_summary_write_failed', 'late_leaf'):
                result_stdout, result_stderr = io.StringIO(), io.StringIO()
                prior = owners.counts.copy()
                with contextlib.redirect_stdout(result_stdout), contextlib.redirect_stderr(result_stderr):
                    blocked_code = runner['run_gate'](arguments)
                assert blocked_code == (143 if final_control.startswith('interrupted') else 1)
                assert owners.counts == {**prior, 'final': prior['final'] + 1}
                result_path = Path(next(line.removeprefix('evidence capsule: ')
                    for line in result_stderr.getvalue().splitlines() if line.startswith('evidence capsule: ')))
                result_archive = Path(json.loads((result_path.parent / 'evidence-archive.json').read_bytes())['path'])
                cls.final_controls[final_control] = (result_path, result_archive, json.loads(result_stdout.getvalue()))
            final_control = None
            cls.archive_interruptions = {}
            previous_term = signal.getsignal(signal.SIGTERM)
            runner['process_capture'].install_cli_termination_handler()
            try:
                for verification_signal in (signal.SIGINT, signal.SIGTERM):
                    result_stdout, result_stderr = io.StringIO(), io.StringIO()
                    with contextlib.redirect_stdout(result_stdout), contextlib.redirect_stderr(result_stderr):
                        exit_code = runner['run_gate'](arguments)
                    result_path = Path(next(line.removeprefix('evidence capsule: ')
                        for line in result_stderr.getvalue().splitlines() if line.startswith('evidence capsule: ')))
                    cls.archive_interruptions[verification_signal] = (exit_code, result_path)
            finally:
                signal.signal(signal.SIGTERM, previous_term)
                verification_signal = None
            cls.stage_stops = {}
            cls.receipt_failures = {}
            cls.creation_stops = {}
            run_root = candidate / 'rebuild/.local/validation'
            runner['process_capture'].install_cli_termination_handler()
            try:
                for stopped_directory in ('dogfood-rehearsal-invocation', 'live-provider-qualification',
                        'v11-preflight', 'official-v11-invocation', 'credential-retention-audit'):
                    verification_signal = signal.SIGTERM
                    before = set(run_root.glob('*v11-gate-*'))
                    with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                        exit_code = runner['run_gate'](arguments)
                    completed_run, = set(run_root.glob('*v11-gate-*')) - before
                    cls.stage_stops[stopped_directory] = (exit_code, completed_run)
                verification_signal = stopped_directory = None
                for creation_signal in (signal.SIGINT, signal.SIGTERM):
                    before = set(run_root.glob('*v11-gate-*'))
                    with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                        exit_code = runner['run_gate'](arguments)
                    completed_run, = set(run_root.glob('*v11-gate-*')) - before
                    cls.creation_stops[creation_signal] = (exit_code, completed_run)
            finally:
                signal.signal(signal.SIGTERM, previous_term)
                verification_signal = stopped_directory = creation_signal = None

            real_write = runner['write_json']
            capture = runner['process_capture'].capture_command
            for failure in ('02', 'evidence-archive-verification'):
                def refuse_receipt(path, value, **kwargs):
                    if path.name == 'result.json' and path.parent.name == failure:
                        raise OSError('local receipt persistence failure')
                    return real_write(path, value, **kwargs)

                def bounded_local_capture(argv, **kwargs):
                    # Run harmless stand-ins for the expensive Final commands while
                    # retaining the maintained wrapper and its exact command metadata.
                    if argv[0] == 'cargo':
                        argv = [sys.executable, '-c', 'pass']
                    return capture(argv, **kwargs)

                prior = set(run_root.glob('*v11-gate-*'))
                overrides = {'write_json': refuse_receipt}
                if failure == '02':
                    overrides['run_aggregate'] = real_aggregate
                with patch.dict(namespace, overrides), \
                     patch.object(runner['process_capture'], 'capture_command', side_effect=bounded_local_capture), \
                     contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                    exit_code = runner['run_gate'](arguments)
                completed_run, = set(run_root.glob('*v11-gate-*')) - prior
                cls.receipt_failures[failure] = (exit_code, completed_run)
            cls.lifecycle_failures = {}
            check_repository = gate.pre_final_repository_check
            sync = os.fsync
            publication_checks = 0

            def signal_assessment(*args):
                os.kill(os.getpid(), signal.SIGTERM)
                raise AssertionError('SIGTERM did not interrupt assessment')

            def signal_publication(*args):
                nonlocal publication_checks
                publication_checks += 1
                if publication_checks == 2:
                    os.kill(os.getpid(), signal.SIGTERM)
                return check_repository(*args)

            def refuse_setup(path, value, *, interrupt=False, **kwargs):
                if path.parent.name == 'evidence-archive-verification' and path.name == 'command.json':
                    if interrupt:
                        os.kill(os.getpid(), signal.SIGTERM)
                    raise OSError('local verification command setup failure')
                return real_write(path, value, **kwargs)

            def refuse_terminal(path, value, **kwargs):
                if path.name == 'gate-result.json' and value.get('status') == 'passed':
                    capsule_path = path.with_name('capsule.json')
                    cls.uncommitted_capsule = capsule_path.read_bytes()
                    cls.pending_result = path.read_bytes()
                    raise OSError('local terminal verdict storage failure')
                return real_write(path, value, **kwargs)

            def signal_after_final_capsule(path, value, **kwargs):
                real_write(path, value, **kwargs)
                if path.name == 'capsule.json' and value.get('phase_8_ready') is True:
                    os.kill(os.getpid(), signal.SIGTERM)

            def signal_before_terminal_replace(path, value, *, fail_flush=False, **kwargs):
                if path.name != 'gate-result.json' or value.get('status') != 'passed':
                    return real_write(path, value, **kwargs)

                def sync_then_signal(descriptor):
                    sync(descriptor)
                    os.kill(os.getpid(), signal.SIGTERM)
                    if fail_flush:
                        raise OSError('local terminal sync failure')

                with patch.object(os, 'fsync', side_effect=sync_then_signal):
                    return real_write(path, value, **kwargs)

            def drift_before_terminal_replace(path, value, *, change, **kwargs):
                if path.name != 'gate-result.json' or value.get('status') != 'passed':
                    return real_write(path, value, **kwargs)
                if change in ('worktree', 'hidden_worktree'):
                    source = candidate / 'rebuild/scripts/check-validation-report'
                elif change in ('final', 'final_stdout'):
                    binding = json.loads(path.with_name('final-binding.json').read_bytes())
                    source = Path(binding['final_artifact'])
                    if change == 'final_stdout':
                        source = Path(json.loads(source.read_bytes())['commands'][-1]['stdout'])
                else:
                    identity = json.loads(path.with_name('evidence-archive.json').read_bytes())
                    source = Path(identity['path'])
                original = source.read_bytes()

                def sync_then_change(descriptor):
                    sync(descriptor)
                    if change == 'hidden_worktree':
                        relative = str(source.relative_to(candidate))
                        assert entrypoint_fixture['git'](candidate, 'update-index', '--assume-unchanged', relative).returncode == 0
                    if change == 'archive_missing':
                        source.unlink()
                    else:
                        source.write_bytes(original + b'\n')
                    if change == 'hidden_worktree':
                        assert not entrypoint_fixture['git'](candidate, 'status', '--porcelain=v1').stdout

                try:
                    with patch.object(os, 'fsync', side_effect=sync_then_change):
                        return real_write(path, value, **kwargs)
                finally:
                    source.write_bytes(original)
                    if change == 'hidden_worktree':
                        relative = str(source.relative_to(candidate))
                        assert entrypoint_fixture['git'](candidate, 'update-index', '--no-assume-unchanged', relative).returncode == 0

            replace = Path.replace

            def signal_after_terminal_replace(path, value, **kwargs):
                if path.name != 'gate-result.json' or value.get('status') != 'passed':
                    return real_write(path, value, **kwargs)

                def replace_then_signal(temporary, target):
                    destination = replace(temporary, target)
                    os.kill(os.getpid(), signal.SIGTERM)
                    return destination

                with patch.object(Path, 'replace', replace_then_signal):
                    return real_write(path, value, **kwargs)

            runner['process_capture'].install_cli_termination_handler()
            try:
                for label, injection in (
                    ('assessment', patch.object(gate, 'read_v11_result', side_effect=signal_assessment)),
                    ('publication', patch.object(gate, 'pre_final_repository_check', side_effect=signal_publication)),
                    ('setup', patch.dict(namespace, write_json=refuse_setup)),
                    ('setup_signal', patch.dict(namespace, write_json=partial(refuse_setup, interrupt=True))),
                    ('terminal', patch.dict(namespace, write_json=refuse_terminal)),
                    ('draft_signal', patch.dict(namespace, write_json=signal_after_final_capsule)),
                    ('terminal_flush_signal', patch.dict(namespace, write_json=signal_before_terminal_replace)),
                    ('terminal_flush_failure_signal', patch.dict(namespace,
                        write_json=partial(signal_before_terminal_replace, fail_flush=True))),
                ):
                    prior = set(run_root.glob('*v11-gate-*'))
                    with injection, contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                        exit_code = runner['run_gate'](arguments)
                    completed_run, = set(run_root.glob('*v11-gate-*')) - prior
                    cls.lifecycle_failures[label] = (exit_code, completed_run)
                cls.publication_drift = {}
                for change in ('worktree', 'hidden_worktree', 'final', 'final_stdout', 'archive', 'archive_missing'):
                    prior = set(run_root.glob('*v11-gate-*'))
                    injection = partial(drift_before_terminal_replace, change=change)
                    with patch.dict(namespace, write_json=injection), \
                         contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                        exit_code = runner['run_gate'](arguments)
                    completed_run, = set(run_root.glob('*v11-gate-*')) - prior
                    cls.publication_drift[change] = exit_code, completed_run
                prior = set(run_root.glob('*v11-gate-*'))
                committed_stdout, committed_stderr = io.StringIO(), io.StringIO()
                with patch.dict(namespace, write_json=signal_after_terminal_replace), \
                     contextlib.redirect_stdout(committed_stdout), contextlib.redirect_stderr(committed_stderr):
                    exit_code = runner['run_gate'](arguments)
                completed_run, = set(run_root.glob('*v11-gate-*')) - prior
                cls.committed_with_signal = (exit_code, completed_run, committed_stdout.getvalue(),
                    committed_stderr.getvalue())
            finally:
                signal.signal(signal.SIGTERM, previous_term)
            owners.final_passes = False
            failed_stdout, failed_stderr = io.StringIO(), io.StringIO()
            with contextlib.redirect_stdout(failed_stdout), contextlib.redirect_stderr(failed_stderr):
                failed_code = runner['run_gate'](arguments)
            assert failed_code == 1
            blocked_stdout, blocked_stderr = io.StringIO(), io.StringIO()
            counts = owners.counts.copy()
            with patch.object(gate, 'evaluate_admission', return_value=blocked_admission), \
                    contextlib.redirect_stdout(blocked_stdout), contextlib.redirect_stderr(blocked_stderr):
                blocked_code = runner['run_gate'](arguments)
            assert blocked_code == 1 and owners.counts == counts
        if code != 0:
            runs = candidate / 'rebuild/.local/validation'
            verifier = runpy.run_path(str(candidate / 'rebuild/scripts/verify-validation-archive'))
            first_archive = min(runs.glob('*/validation-evidence-*.tar.gz'), key=lambda path: path.parent.name)
            verifier['verify'](first_archive, cls.candidate)
            raise AssertionError((code, stderr.getvalue()))
        cls.capsule = json.loads(stdout.getvalue())
        cls.path = Path(next(line.removeprefix('evidence capsule: ')
            for line in stderr.getvalue().splitlines() if line.startswith('evidence capsule: ')))
        identity = json.loads((cls.path.parent / 'evidence-archive.json').read_bytes())
        cls.archive = Path(identity['path'])
        cls.gate = gate
        cls.archive_builder = archive_builder
        cls.owners = owners
        cls.failed_path = Path(next(line.removeprefix('evidence capsule: ')
            for line in failed_stderr.getvalue().splitlines() if line.startswith('evidence capsule: ')))
        cls.failed_capsule = json.loads(failed_stdout.getvalue())
        cls.failed_archive = Path(json.loads(
            (cls.failed_path.parent / 'evidence-archive.json').read_bytes())['path'])

        cls.invalid_path = Path(next(line.removeprefix('evidence capsule: ')
            for line in invalid_stderr.getvalue().splitlines() if line.startswith('evidence capsule: ')))
        cls.invalid_capsule = json.loads(invalid_stdout.getvalue())
        cls.invalid_archive = Path(json.loads(
            (cls.invalid_path.parent / 'evidence-archive.json').read_bytes())['path'])

        cls.blocked_path = Path(next(line.removeprefix('evidence capsule: ')
            for line in blocked_stderr.getvalue().splitlines() if line.startswith('evidence capsule: ')))
        cls.blocked_archive = Path(json.loads(
            (cls.blocked_path.parent / 'evidence-archive.json').read_bytes())['path'])

    def test_missing_technical_evidence_is_not_verified(self):
        self.assertEqual(policy.verify_technical(self.candidate, None, None)['state'],
            'not_provided')
        for capsule, archive in ((self.path, None), (None, self.archive)):
            with self.assertRaisesRegex(ValueError, 'requires capsule and archive'):
                policy.verify_technical(self.candidate, capsule, archive)

    def test_blocked_producer_evidence_is_non_passing(self):
        self.assertEqual(policy.verify_technical(self.candidate, self.blocked_path,
            self.blocked_archive)['state'], 'failed')

    def test_failed_producer_evidence_cannot_be_promoted(self):
        result = policy.verify_technical(self.candidate, self.failed_path, self.failed_archive)
        self.assertEqual(result['state'], 'failed')
        self.assertFalse(self.failed_capsule['phase_8_ready'])
        self.assertFalse(self.failed_capsule['evidence_archive']['prerequisites_passed'])
        self.assertNotIn('archive_publication', [entry['boundary']
            for entry in self.failed_capsule.get('candidate_continuity_checks', [])])
        changed = copy.deepcopy(self.failed_capsule)
        changed['phase_8_ready'] = True
        changed['evidence_archive']['prerequisites_passed'] = True
        changed.setdefault('candidate_continuity_checks', []).append({'boundary': 'archive_publication',
            **self.gate.candidate_continuity_check(self.candidate, self.candidate, 0, [])})
        path = self.path.parent / 'forged-readiness.json'
        path.write_bytes(policy.operations.encoded(changed))
        with self.assertRaises(ValueError):
            policy.verify_technical(self.candidate, path, self.failed_archive)

    def test_malformed_v11_retains_verifiable_failure(self):
        self.assertEqual(self.invalid_capsule['blocking_classification'], 'v11_failed')
        self.assertEqual(self.invalid_capsule['official_v11']['result_error'], 'invalid_result')
        self.assertEqual(self.invalid_capsule['evidence_archive']['verification_status'], 'passed')
        self.assertEqual(policy.verify_technical(self.candidate, self.invalid_path,
            self.invalid_archive)['state'], 'failed')

    def test_archive_interruption_keeps_terminal_gate_result(self):
        import runpy
        reporter = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        for number, (exit_code, path) in self.archive_interruptions.items():
            with self.subTest(signal=number):
                capsule = json.loads(path.read_bytes())
                archive = capsule['evidence_archive']
                result = json.loads((path.parent / 'gate-result.json').read_bytes())
                execution = json.loads((path.parent / 'evidence-archive-verification/result.json').read_bytes())
                interruption = archive['verification_interruption']
                self.assertEqual(exit_code, 128 + number)
                self.assertEqual(result['verification_interruption'], interruption)
                self.assertEqual(interruption, self.gate.gate_evidence.process_view(execution))
                self.assertEqual(interruption['stop_signal'], number)
                self.assertTrue(interruption['cleanup']['complete'])
                self.assertEqual(result['evidence_archive_status'], 'verification_failed')
                self.assertEqual(result['blocking_classification'], 'evidence_archive_verification_failed')
                self.assertFalse(capsule['phase_8_ready'])
                self.assertFalse((path.parent / 'evidence-archive.json').exists())
                self.assertEqual(reporter['capsule_contract_errors'](capsule), [])
                contradictory = copy.deepcopy(capsule)
                contradictory['evidence_archive']['verification_interruption']['wrapper_exit_code'] = 0
                self.assertTrue(reporter['capsule_contract_errors'](contradictory))
                with self.assertRaisesRegex(ValueError, 'capsule/archive binding mismatch'):
                    policy.verify_technical(self.candidate, path, path.parent / archive['filename'])

    def test_intermediate_stage_stops_retain_terminal_gate_evidence(self):
        import runpy
        reporter = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        stages = ('dogfood_rehearsal', 'live_provider_qualification', 'preflight', 'official_v11',
                  'credential_retention_audit')
        reached = (1, 2, 3, 4, 4)
        for stage, observations, (directory, (exit_code, root)) in zip(stages, reached, self.stage_stops.items(), strict=True):
            with self.subTest(stage=stage):
                capsule = json.loads((root / 'capsule.json').read_bytes())
                result = json.loads((root / 'gate-result.json').read_bytes())
                receipt = json.loads((root / directory / 'result.json').read_bytes())
                stop = capsule['execution_stop']
                self.assertEqual(exit_code, 143)
                self.assertEqual(stop['stage'], stage)
                self.assertEqual(stop['reason'], 'interrupted')
                self.assertEqual(stop['execution'], self.gate.gate_evidence.process_view(receipt))
                self.assertTrue(stop['execution']['cleanup']['complete'])
                self.assertEqual(result['execution_stop'], stop)
                self.assertEqual(result['evidence_archive_status'], 'not_run')
                self.assertFalse(capsule['phase_8_ready'])
                self.assertEqual(reporter['capsule_contract_errors'](capsule), [])
                self.assertEqual([value['boundary'] for value in capsule['candidate_continuity_checks']],
                                 list(self.gate.gate_evidence.ARCHIVE_CONTINUITY_BOUNDARIES[:observations]))
                flow = capsule['gate_configuration']['same_session_artifact_flow']
                if stage == 'preflight':
                    self.assertEqual(result['invocation_counts']['preflight'], 1)
                    self.assertFalse(flow['v11_preflight_consumed_same_gate_final_artifact'])
                if stage == 'official_v11':
                    self.assertEqual(result['invocation_counts']['official_v11'], 1)
                    self.assertTrue(flow['v11_preflight_consumed_same_gate_final_artifact'])
                    self.assertFalse(flow['official_v11_consumed_same_gate_final_artifact'])
                    self.assertIsNone(capsule['official_v11']['qualification'])
                    self.assertEqual(capsule['credential_retention_audit']['status'], 'not_run')
                    self.assertEqual(result['invocation_counts']['credential_audit'], 0)

    def test_command_receipt_write_errors_preserve_actual_outcome_and_block(self):
        import runpy
        reporter = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        for directory, (exit_code, root) in self.receipt_failures.items():
            with self.subTest(directory=directory):
                capsule = json.loads((root / 'capsule.json').read_bytes())
                result = json.loads((root / 'gate-result.json').read_bytes())
                stop = capsule['execution_stop']
                self.assertEqual(exit_code, 2)
                self.assertEqual(stop['reason'], 'command_receipt_write_failed')
                self.assertEqual(stop['execution']['outcome'], 'succeeded')
                self.assertEqual(stop['execution']['exit_code'], 0)
                self.assertEqual(result['execution_stop'], stop)
                self.assertFalse(capsule['phase_8_ready'])
                if directory == '02':
                    self.assertEqual(stop['stage'], 'final')
                    final = capsule['final_aggregate']
                    self.assertEqual(final['result_error'], stop['reason'])
                    self.assertEqual(final['command_count'], 2)
                    self.assertEqual(len(final['unstarted_commands']), 2)
                    self.assertEqual(result['evidence_archive_status'], 'not_run')
                else:
                    self.assertEqual(stop['stage'], 'archive_verification')
                    self.assertEqual(result['evidence_archive_status'], 'verification_failed')
                self.assertEqual(reporter['capsule_contract_errors'](capsule), [])

    def test_archive_creation_interruption_keeps_terminal_gate_result(self):
        import runpy
        reporter = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        for number, (exit_code, root) in self.creation_stops.items():
            with self.subTest(signal=number):
                capsule = json.loads((root / 'capsule.json').read_bytes())
                result = json.loads((root / 'gate-result.json').read_bytes())
                archive = capsule['evidence_archive']
                self.assertEqual(exit_code, 128 + number)
                self.assertEqual(result['creation_interruption'], {'signal': number, 'exit_code': exit_code})
                self.assertEqual(archive['creation_interruption'], result['creation_interruption'])
                self.assertEqual(result['evidence_archive_status'], 'creation_failed')
                self.assertEqual(result['blocking_classification'], 'evidence_archive_creation_failed')
                self.assertFalse(capsule['phase_8_ready'])
                self.assertFalse((root / 'evidence-archive.json').exists())
                self.assertFalse((root / 'evidence-archive-verification').exists())
                self.assertEqual(reporter['capsule_contract_errors'](capsule), [])

    def test_gate_lifecycle_faults_retain_actual_progress_and_block(self):
        expected = {
            'assessment': (143, 'v11_assessment', 'interrupted', 'not_run'),
            'publication': (143, 'archive_publication', 'interrupted', 'publication_failed'),
            'setup': (2, 'archive_verification', 'command_setup_failed', 'verification_failed'),
            'setup_signal': (143, 'archive_verification', 'interrupted', 'verification_failed'),
            'terminal': (2, 'terminal_publication', 'local_io_failed', 'publication_failed'),
            'draft_signal': (143, 'terminal_publication', 'interrupted', 'publication_failed'),
            'terminal_flush_signal': (143, 'terminal_publication', 'interrupted', 'publication_failed'),
            'terminal_flush_failure_signal': (143, 'terminal_publication', 'interrupted', 'publication_failed'),
        }
        for label, (exit_code, root) in self.lifecycle_failures.items():
            with self.subTest(fault=label):
                capsule = json.loads((root / 'capsule.json').read_bytes())
                result = json.loads((root / 'gate-result.json').read_bytes())
                failure = result['lifecycle_failure']
                self.assertEqual((exit_code, failure['phase'], failure['reason'],
                    result['evidence_archive_status']), expected[label])
                self.assertFalse(capsule['phase_8_ready'])
                self.assertEqual(capsule['lifecycle_failure'], failure)
                self.assertEqual(result['status'], 'blocked')
                self.assertEqual(result['invocation_counts']['credential_audit'], 1)
                self.assertEqual(capsule['command_receipts']['credential_retention_audit']['outcome'], 'succeeded')
                if label in ('setup', 'setup_signal'):
                    self.assertEqual(failure['setup_artifact'], 'command.json')
                    self.assertNotIn('archive_verification', capsule['command_receipts'])
                if label == 'publication':
                    self.assertEqual(capsule['command_receipts']['archive_verification']['outcome'], 'succeeded')

    def test_signal_after_terminal_replacement_preserves_committed_verdict(self):
        exit_code, root, stdout, stderr = self.committed_with_signal
        archive, = root.glob('validation-evidence-*.tar.gz')
        self.assertEqual(exit_code, 0)
        self.assertTrue(json.loads(stdout)['phase_8_ready'])
        self.assertIn(str(root / 'capsule.json'), stderr)
        self.assertEqual(policy.verify_technical(self.candidate, root / 'capsule.json', archive)['state'], 'passed')

    def test_commit_time_changes_to_candidate_or_final_block_ready_verdict(self):
        import runpy
        report_checker = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        failures = {'worktree': 'pre_final_candidate_identity_and_clean_worktree',
                    'hidden_worktree': 'build_source_continuity',
                    'final': 'final_artifact_continuity', 'final_stdout': 'final_artifact_continuity'}
        for change, reason in failures.items():
            exit_code, root = self.publication_drift[change]
            with self.subTest(change=change):
                path = root / 'capsule.json'
                capsule = self.gate.gate_evidence.read_artifact(path)
                terminal = json.loads(root.joinpath('gate-result.json').read_bytes())
                self.assertEqual(exit_code, 1)
                self.assertFalse(capsule.value['phase_8_ready'])
                self.assertEqual(terminal['status'], 'blocked')
                self.assertEqual(terminal['blocking_classification'], 'candidate_changed_during_qualification')
                self.assertEqual(terminal['capsule_sha256'], capsule.sha256)
                self.assertIn(('archive_publication', reason, 'environment_blocked'),
                    [(check['boundary'], check['name'], check['status'])
                     for check in capsule.value['candidate_continuity_checks']])
                self.assertEqual(report_checker['capsule_contract_errors'](capsule.value), [])
                archive, = root.glob('validation-evidence-*.tar.gz')
                with self.assertRaisesRegex(ValueError, 'differs from verified archive'):
                    policy.verify_technical(self.candidate, path, archive)

    def test_post_v11_final_drift_is_detected_when_v11_has_invalid_result(self):
        import runpy
        exit_code, path = self.final_drift_after_v11
        capsule = json.loads(path.read_bytes())
        archive, = path.parent.glob('validation-evidence-*.tar.gz')
        reporter = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        self.assertEqual(exit_code, 1)
        self.assertEqual(capsule['official_v11']['status'], 'failed')
        self.assertEqual(capsule['blocking_classification'], 'candidate_changed_during_qualification')
        self.assertIn(('final_artifact_publication', 'final_artifact_continuity', 'environment_blocked'),
            [(entry['boundary'], entry['name'], entry['status']) for entry in capsule['candidate_continuity_checks']])
        self.assertEqual(reporter['capsule_contract_errors'](capsule), [])
        self.assertEqual(policy.verify_technical(self.candidate, path, archive)['state'], 'failed')

    def test_v11_publication_failure_keeps_end_in_capsule_report_and_reuse(self):
        import runpy
        exit_code, path = self.v11_publication_failure
        capsule = json.loads(path.read_bytes())
        archive, = path.parent.glob('validation-evidence-*.tar.gz')
        reporter = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        qualification = capsule['official_v11']['qualification']
        self.assertEqual(exit_code, 1)
        self.assertEqual(qualification['status'], 'failed')
        self.assertEqual({key: value['status'] for key, value in qualification['observations'].items()},
                         {'start': 'passed', 'end': 'passed', 'publication': 'failed'})
        self.assertEqual(self.archive_payloads(archive)['capsule.json']['official_v11']['qualification'], qualification)
        self.assertEqual(reporter['capsule_contract_errors'](capsule), [])
        self.assertEqual(policy.verify_technical(self.candidate, path, archive)['state'], 'failed')

    def test_unassessed_decision_evidence_is_bound_through_archive_and_reuse(self):
        import runpy
        _, path = self.v11_publication_failure
        archive, = path.parent.glob('validation-evidence-*.tar.gz')
        evidence = self.gate.gate_evidence
        register = evidence.DECISION_REGISTER_PATH
        verifier = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/verify-validation-archive'))
        reporter = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        malformed = evidence.qualification_input_identity(register, b'corrupt Decision register')
        for label, input_body, digest, keep_inventory, diagnostic in (
            ('malformed', b'corrupt Decision register', malformed['sha256'], True, None),
            ('empty', b'', evidence.bytes_identity(b'')['sha256'], True, None),
            ('unavailable', None, None, False, None),
            ('different-source', b'corrupt Decision register', '0' * 64, True, 'candidate Decision register'),
            ('missing-source', b'corrupt Decision register', None, True, 'candidate Decision register'),
            ('missing-inventory', b'corrupt Decision register', malformed['sha256'], False, 'tracked file'),
            ('missing-admission-input', None, None, True, 'tracked file'),
        ):
            with self.subTest(label=label):
                payload = self.archive_payloads(archive)
                pending = payload['capsule.json']
                tracked = payload['tracked-files.json']['files']
                entry = next(row for row in tracked if row['path'] == register)
                inputs = pending['dependency_snapshot']['qualification_inputs']
                if input_body is None:
                    del inputs[register]
                else:
                    identity = evidence.qualification_input_identity(register, input_body)
                    inputs[register] = identity
                    entry.update(qualification_input=identity, sha256=identity['sha256'])
                if not keep_inventory:
                    tracked.remove(entry)
                pending.update(decision_revisit_trigger_assessment=evidence.FAILED_REVISIT_ASSESSMENT,
                    active_decision_revisit_triggers=None)
                pending['decision_revisit_trigger_source'].update(content_sha256=digest,
                    assessed_decision_ids=[], assessed_decision_count=0)
                payload['gate-result.json'] = evidence.gate_result_projection(pending)
                target = self.path.parent / f'unassessed-decision-{label}' / archive.name
                target.parent.mkdir()
                archive_identity = self.write_archive(target, payload)
                if diagnostic:
                    if diagnostic == 'candidate Decision register':
                        self.assertTrue(any(diagnostic in error for error in reporter['capsule_contract_errors'](pending)))
                    with self.assertRaisesRegex(ValueError, diagnostic):
                        verifier['verify_snapshot'](target, self.candidate)
                    with self.assertRaisesRegex(ValueError, diagnostic):
                        policy.verify_technical(self.candidate, path, target)
                    continue
                verified, prior = verifier['verify_snapshot'](target, self.candidate)
                terminal = self.gate.complete_evidence_archive(prior, archive_identity, verified)
                self.assertEqual(reporter['capsule_contract_errors'](terminal), [])
                capsule_path = target.with_name('capsule.json')
                body = evidence.encoded(terminal)
                capsule_path.write_bytes(body)
                capsule_path.with_name('gate-result.json').write_bytes(evidence.encoded({
                    **evidence.gate_result_projection(terminal), 'capsule_sha256': evidence.bytes_identity(body)['sha256'],
                }))
                self.assertEqual(policy.verify_technical(self.candidate, capsule_path, target)['state'], 'failed')

    def test_commit_time_archive_loss_blocks_ready_verdict(self):
        import runpy
        checker = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        for change in ('archive', 'archive_missing'):
            with self.subTest(change=change):
                exit_code, root = self.publication_drift[change]
                path = root / 'capsule.json'
                capsule = self.gate.gate_evidence.read_artifact(path)
                terminal = json.loads(root.joinpath('gate-result.json').read_bytes())
                archive = capsule.value['evidence_archive']
                self.assertEqual(exit_code, 1)
                self.assertFalse(capsule.value['phase_8_ready'])
                self.assertEqual(archive['publication_status'], 'archive_changed_or_unavailable')
                self.assertEqual(terminal['evidence_archive_status'], 'verification_failed')
                self.assertEqual(terminal['publication_status'], archive['publication_status'])
                self.assertEqual(terminal['blocking_classification'], 'evidence_archive_verification_failed')
                self.assertEqual(terminal['capsule_sha256'], capsule.sha256)
                self.assertFalse((root / 'evidence-archive.json').exists())
                self.assertEqual(checker['capsule_contract_errors'](capsule.value), [])
                restored = root / archive['filename']
                with self.assertRaisesRegex(ValueError, 'capsule/archive binding mismatch'):
                    policy.verify_technical(self.candidate, path, restored)

    def test_both_gate_readers_reject_malformed_or_contradictory_terminal_verdicts(self):
        import runpy
        report_checker = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        with tempfile.TemporaryDirectory() as local:
            capsule = Path(local) / 'capsule.json'
            capsule.write_bytes(self.path.read_bytes())
            terminal = capsule.with_name('gate-result.json')
            valid = self.path.with_name('gate-result.json').read_bytes()
            terminal.write_bytes(valid)
            self.assertTrue(report_checker['copied_capsule'](capsule)['phase_8_ready'])
            self.assertEqual(policy.verify_technical(self.candidate, capsule, self.archive)['state'], 'passed')
            for field in (b'"status":"blocked"', b'"annotation":NaN', b'"annotation":1e999',
                          b'"publication_status":"archive_changed_or_unavailable"',
                          b'"execution_stop":{"stage":"official_v11","reason":"interrupted"}'):
                with self.subTest(field=field):
                    terminal.write_bytes(b'{' + field + b',' + valid[1:])
                    with self.assertRaisesRegex(ValueError, 'matching terminal gate result'):
                        report_checker['copied_capsule'](capsule)
                    with self.assertRaisesRegex(ValueError, 'matching terminal gate result'):
                        policy.verify_technical(self.candidate, capsule, self.archive)
            verdict = json.loads(valid)
            for bad_counts in (dict.fromkeys(verdict['invocation_counts'], 0),
                               {**verdict['invocation_counts'], 'final': True}):
                terminal.write_text(json.dumps({**verdict, 'invocation_counts': bad_counts}))
                with self.assertRaisesRegex(ValueError, 'matching terminal gate result'):
                    report_checker['copied_capsule'](capsule)
                with self.assertRaisesRegex(ValueError, 'matching terminal gate result'):
                    policy.verify_technical(self.candidate, capsule, self.archive)

    def test_technical_reuse_requires_the_committed_terminal_verdict(self):
        import runpy
        report_checker = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        _, root = self.lifecycle_failures['terminal']
        archive, = root.glob('validation-evidence-*.tar.gz')
        directory = Path(self.temp.name) / 'uncommitted-technical-evidence'
        directory.mkdir()
        capsule = directory / 'capsule.json'
        capsule.write_bytes(self.uncommitted_capsule)
        self.assertTrue(json.loads(self.uncommitted_capsule)['phase_8_ready'])
        terminal = directory / 'gate-result.json'
        with self.assertRaisesRegex(ValueError, 'matching terminal gate result'):
            policy.verify_technical(self.candidate, capsule, archive)
        with self.assertRaisesRegex(ValueError, 'matching terminal gate result'):
            report_checker['copied_capsule'](capsule)
        terminal.write_bytes(self.pending_result)
        with self.assertRaisesRegex(ValueError, 'matching terminal gate result'):
            policy.verify_technical(self.candidate, capsule, archive)
        with self.assertRaisesRegex(ValueError, 'matching terminal gate result'):
            report_checker['copied_capsule'](capsule)
        different_commit = self.path.with_name('gate-result.json').read_bytes()
        terminal.write_bytes(different_commit)
        with self.assertRaisesRegex(ValueError, 'matching terminal gate result'):
            policy.verify_technical(self.candidate, capsule, archive)

    def test_failed_and_interrupted_final_keep_verifiable_gate_reports(self):
        for reason, (path, archive, capsule) in self.final_controls.items():
            with self.subTest(reason=reason):
                self.assertEqual(capsule['blocking_classification'], 'final_failed')
                self.assertEqual(policy.verify_technical(self.candidate, path, archive)['state'], 'failed')
                final = capsule['final_aggregate']
                if reason.startswith('interrupted'):
                    self.assertEqual(final['status'], 'interrupted')
                    self.assertEqual([r['outcome'] for r in final['commands']], ['succeeded', 'terminated'])
                    self.assertEqual(len(final['unstarted_commands']), 2)
                elif reason == 'build_boundary_refused':
                    self.assertEqual(final['commands'][0]['outcome'], reason)
                    self.assertEqual(final['commands'][0]['exit_code'], 0)
                elif reason == 'summary_write_failed':
                    self.assertEqual(final['status'], 'failed')
                    self.assertEqual(final['failure_count'], 0)
                    self.assertEqual(len(final['commands']), 4)
                else:
                    self.assertEqual(final['result_error'], 'invalid_result' if reason == 'late_leaf' else reason)
                    self.assertEqual(final['commands'], [])
                if reason.endswith('summary_write_failed'):
                    self.assertEqual(final['result_error'], 'summary_write_failed')
                    self.assertIsNone(capsule['final_summary_sha256'])

    def test_gate_refuses_to_archive_changed_or_missing_admission_receipt(self):
        import runpy
        reporter = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        for condition, (code, path) in self.admission_controls.items():
            with self.subTest(condition=condition):
                capsule = json.loads(path.read_bytes())
                terminal = json.loads(path.with_name('gate-result.json').read_bytes())
                self.assertEqual(code, 1)
                self.assertFalse(capsule['phase_8_ready'])
                self.assertEqual(capsule['blocking_classification'], 'evidence_archive_creation_failed')
                self.assertEqual(terminal['status'], 'blocked')
                self.assertEqual(reporter['capsule_contract_errors'](capsule), [])
                self.assertFalse(list(path.parent.glob('validation-evidence-*.tar.gz')))

    def archive_payloads(self, path):
        with tarfile.open(path) as archive:
            return {member.name.split('/', 1)[1]: json.load(archive.extractfile(member))
                    for member in archive if member.isfile()
                    and not member.name.endswith(('/archive-manifest.json', '/file-modes.json'))}

    def write_archive(self, target, payloads):
        return self.archive_builder.write_archive(target, candidate_head=self.candidate, payloads=payloads,
            source_final_summary_sha256=payloads['capsule.json']['final_summary_sha256'])

    def test_captured_wrapper_streams_reach_campaign_reuse(self):
        import runpy
        root = self.path.parent / 'captured-wrapper'
        shared = self.gate.gate_evidence
        runner = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/validate'))
        raw = runner['run_in_directory'](root / 'capture', (
            sys.executable, '-c', 'import sys; print("stdout"); print("stderr", file=sys.stderr)'))
        stored = json.loads((root / 'capture/result.json').read_bytes())
        self.assertEqual(raw, stored)
        self.assertTrue(shared.command_passed(stored))
        self.assertEqual(shared.read_bound_stream(stored, 'stdout'), b'stdout\n')
        self.assertEqual(shared.read_bound_stream(stored, 'stderr'), b'stderr\n')
        for field in ('termination', 'streams'):
            damaged = copy.deepcopy(stored)
            del damaged[field]
            self.assertFalse(shared.command_passed(damaged))
            portable = self.archive_builder.sanitized_execution(
                damaged, self.collector_repository, self.path.parent, capture_only=True)
            if field == 'streams':
                self.assertEqual(portable['streams'], {'stdout': None, 'stderr': None})
            else:
                self.assertNotIn('termination', portable)

        payloads = self.archive_payloads(self.archive)
        prior = payloads['capsule.json']
        prior['official_v11']['streams'] = shared.stage_view(True, 'passed', stored)['streams']
        wrapper = next(p for p in payloads['processes.json']['processes']
                       if p['artifact'] == 'official-v11-invocation/result.json')
        wrapper['streams'] = stored['streams']
        archive_path = root / self.archive.name
        identity = self.write_archive(archive_path, payloads)
        verifier = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/verify-validation-archive'))
        verified, prior = verifier['verify_snapshot'](archive_path, self.candidate)
        capsule = self.gate.complete_evidence_archive(prior, identity, verified)
        capsule['candidate_continuity_checks'].append({'boundary': shared.TERMINAL_CONTINUITY_BOUNDARY,
            **shared.candidate_continuity_check(self.candidate, self.candidate, 0, [])})
        capsule_path = root / 'capsule.json'
        capsule_path.write_bytes(shared.encoded(capsule))
        capsule_path.with_name('gate-result.json').write_bytes(shared.encoded({
            **shared.gate_result_projection(capsule), 'capsule_sha256': shared.read_artifact(capsule_path).sha256}))
        self.assertEqual(policy.verify_technical(self.candidate, capsule_path, archive_path)['state'], 'passed')

    def test_reuse_rejects_contradictory_stage_wrappers(self):
        for stage, (directory, _) in self.gate.gate_evidence.STAGE_INVOCATIONS.items():
            for mutation in ('exit', 'cleanup', 'spawn', 'stop', 'missing', 'duplicate',
                             'missing-termination', 'missing-streams', 'missing-stdout', 'changed-stderr'):
                with self.subTest(stage=stage, mutation=mutation):
                    payloads = self.archive_payloads(self.archive)
                    processes = payloads['processes.json']['processes']
                    receipt = next(value for value in processes if value['artifact'] == directory + '/result.json')
                    if mutation == 'exit':
                        receipt.update(outcome='failed', exit_code=1, wrapper_exit_code=1)
                    elif mutation == 'cleanup':
                        receipt['cleanup']['signals_sent'] = [15]
                    elif mutation == 'spawn':
                        receipt['spawn']['status'] = 'failed'
                    elif mutation == 'stop':
                        receipt['stop_cause'] = {'kind': 'wait_failure'}
                    elif mutation == 'missing':
                        processes.remove(receipt)
                    elif mutation == 'missing-termination':
                        del receipt['termination']
                    elif mutation == 'missing-streams':
                        del receipt['streams']
                    elif mutation == 'missing-stdout':
                        receipt['streams']['stdout'] = None
                    elif mutation == 'changed-stderr':
                        receipt['streams']['stderr']['sha256'] = '0' * 64
                    else:
                        processes.append(receipt)
                    target = self.path.parent / f'{stage}-{mutation}.tar.gz'
                    self.write_archive(target, payloads)
                    with self.assertRaisesRegex(ValueError, stage):
                        policy.verify_technical(self.candidate, self.path, target)

    def test_reuse_keeps_incomplete_cleanup_a_failed_rehearsal(self):
        import runpy
        shared = self.gate.gate_evidence
        verifier = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/verify-validation-archive'))
        report = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        payloads = self.archive_payloads(self.archive)
        capsule = payloads['capsule.json']
        stage = capsule['dogfood_rehearsal']
        result = stage['result']
        result.pop('pipeline')
        result.update(status='failed', teardown='failed', failure_kind='ProcessTeardownError')
        process = result['processes'][0]
        process['cleanup'].update(complete=False, error_kinds=['TimeoutExpired'])
        process['outcome'] = 'failed'
        stage['status'] = 'failed'
        stage['execution']['process'].update(outcome='failed', exit_code=1, wrapper_exit_code=1)
        capsule.update(blocking_classification='dogfood_rehearsal_failed',
            authenticated_codex_outcomes=[], decision_revisit_trigger_assessment='not_run',
            active_decision_revisit_triggers=None, decision_revisit_trigger_source=None)
        capsule['evidence_archive']['prerequisites_passed'] = False
        directories = {directory for directory, _ in shared.STAGE_INVOCATIONS.values()}
        for name in shared.STAGE_INVOCATIONS:
            capsule[name] = {'status': 'not_run'}
        capsule['official_v11'].update(required_step_count=0, status_counts={}, phase_8_ready=False)
        capsule['credential_retention_audit'].update(dict.fromkeys(shared.AUDIT_COUNTS, 0))
        capsule['gate_configuration']['same_session_artifact_flow'] = shared.same_session_artifact_flow(capsule)
        processes = payloads['processes.json']['processes']
        processes[:] = [p for p in processes if p['artifact'].split('/')[0] not in directories]
        wrapper = next(p for p in processes if p['artifact'] == 'dogfood-rehearsal-invocation/result.json')
        wrapper.update(outcome='failed', exit_code=1, wrapper_exit_code=1)
        for label, teardown, cleanup_claim, diagnostic in (
                ('truthful', 'failed', False, None),
                ('false-teardown', 'completed', False, 'completed teardown has incomplete'),
                ('false-cleanup', 'completed', True, 'invalid rehearsal process observation')):
            with self.subTest(label=label):
                process['cleanup']['complete'] = cleanup_claim
                result['teardown'] = teardown
                result['result_id'] = rehearsal_contract.digest({k: v for k, v in result.items() if k != 'result_id'})
                stage['result_sha256'] = shared.evidence_sha256(result)
                payloads['dogfood-rehearsal.json'] = result
                payloads['gate-result.json'] = shared.gate_result_projection(capsule)
                archive_path = self.path.parent / ('incomplete-cleanup-' + label) / self.archive.name
                identity = self.write_archive(archive_path, payloads)
                if diagnostic:
                    self.assertTrue(any(diagnostic in error for error in report['capsule_contract_errors'](capsule)))
                    for reader in (lambda: verifier['verify_snapshot'](archive_path, self.candidate),
                                   lambda: policy.verify_technical(self.candidate, self.path, archive_path)):
                        with self.assertRaisesRegex(ValueError, diagnostic):
                            reader()
                    continue
                self.assertEqual(report['capsule_contract_errors'](capsule), [])
                verified, prior = verifier['verify_snapshot'](archive_path, self.candidate)
                terminal = self.gate.complete_evidence_archive(prior, identity, verified)
                capsule_path = archive_path.with_name('capsule.json')
                capsule_path.write_bytes(shared.encoded(terminal))
                capsule_path.with_name('gate-result.json').write_bytes(shared.encoded({
                    **shared.gate_result_projection(terminal), 'capsule_sha256': shared.read_artifact(capsule_path).sha256}))
                self.assertEqual(policy.verify_technical(self.candidate, capsule_path, archive_path)['state'], 'failed')

    def test_reuse_preserves_rehearsal_failure_when_publication_was_interrupted(self):
        import runpy
        shared = self.gate.gate_evidence
        path = self.interrupted_rehearsal_publication_path
        capsule = shared.read_artifact(path).value
        stage = capsule['dogfood_rehearsal']
        raw = shared.read_artifact(path.parent / shared.REHEARSAL_OUTPUT / 'result.json')
        self.assertIsNone(raw.error)
        self.assertEqual(raw.value['failure_kind'], 'TerminationSignal')
        self.assertEqual(raw.value['teardown'], 'completed')
        self.assertEqual((raw.sha256, raw.value), (stage['result_sha256'], stage['result']))
        self.assertEqual(stage['parent_binding_sha256'], self.gate.sha256(path.parent / 'final-binding.json'))
        self.assertEqual(capsule['blocking_classification'], 'dogfood_rehearsal_failed')
        archive = path.parent / capsule['evidence_archive']['filename']
        verifier = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/verify-validation-archive'))
        self.assertEqual(verifier['verify_snapshot'](archive, self.candidate)[0]['status'], 'passed')
        observation = policy.verify_technical(self.candidate, path, archive)
        self.assertEqual(observation['state'], 'failed')
        self.assertEqual(observation['rehearsal']['result_sha256'], raw.sha256)

    def test_failed_rehearsal_binding_survives_storage_and_reuse(self):
        import contextlib
        import io
        import runpy
        import rehearsal
        shared = self.gate.gate_evidence
        path = self.interrupted_rehearsal_publication_path
        completed = shared.read_artifact(path).value
        original = shared.read_artifact(path.parent / shared.REHEARSAL_OUTPUT / 'result.json').value
        original_archive = path.parent / completed['evidence_archive']['filename']
        wrapper_directory = shared.QUALIFICATION_WRAPPER_DIRECTORIES['dogfood_rehearsal']
        execution = shared.read_artifact(path.parent / wrapper_directory / 'result.json').value
        report = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        verifier = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/verify-validation-archive'))

        with tempfile.TemporaryDirectory(prefix='volicord-rehearsal-bindings-') as directory:
            root = Path(directory)
            early_output = root / 'early'
            args = SimpleNamespace(output=early_output, candidate_head=self.candidate, bin_dir=None,
                final_artifact=root / 'final.json')
            # This invokes the real rehearsal before any install/process work, with no parent binding.
            with patch.object(rehearsal.c, 'require_current_candidate'), patch.dict(os.environ, {}, clear=True), \
                    contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(rehearsal.run_rehearsal(args), 1)
            early = shared.read_artifact(early_output / 'result.json').value
            self.assertIsNone(early['gate_binding'])
            self.assertEqual(early['processes'], [])
            self.assertEqual(early['failure_kind'], 'ValueError')
            original_binding = original['gate_binding']
            partial = {key: value for key, value in original.items() if key != 'pipeline'}
            disagreement = 'binding disagrees with this gate invocation or Final'
            cases = (
                ('before-binding', early, None),
                ('missing-result', None, None),
                ('other-invocation', original | {'gate_binding': original_binding |
                    {'gate_invocation': 'foreign-' + completed['gate_invocation']}}, disagreement),
                ('other-final', original | {'gate_binding': original_binding |
                    {'final_sha256': rehearsal_contract.digest(completed['final_summary_sha256'])}}, disagreement),
                ('other-parent-digest', original | {'gate_binding': original_binding |
                    {'binding_sha256': rehearsal_contract.digest(original_binding['binding_sha256'])}},
                    'binding digest differs from the gate-issued digest'),
                ('missing-after-work', original | {'gate_binding': None}, 'result has no gate-parent binding'),
                ('non-string-binding-hash', original | {'gate_binding': original_binding |
                    {'binding_sha256': int('1' * 64)}}, 'invalid bounded gate binding'),
                ('null-failure-kind', early | {'failure_kind': None}, 'invalid failed rehearsal receipt'),
                ('non-string-executable-hash', partial | {'executables': partial['executables'] |
                    {'volicord': int('1' * 64)}}, 'invalid rehearsal executable identities'),
            )
            archive_payloads = self.archive_payloads(original_archive)
            for label, result, diagnostic in cases:
                with self.subTest(label=label):
                    case = root / label
                    case.mkdir()
                    raw_path = case / 'result.json'
                    if result is not None:
                        result['result_id'] = rehearsal_contract.digest(
                            {key: value for key, value in result.items() if key != 'result_id'})
                        raw_path.write_bytes(shared.encoded(result))
                    pending = copy.deepcopy(archive_payloads['capsule.json'])
                    stage = rehearsal_contract.stage_evidence(execution, raw_path, self.candidate,
                        pending['final_summary_sha256'], pending['gate_invocation'],
                        pending['dependency_snapshot']['dogfood_rehearsal'],
                        parent_binding_sha256=pending['dogfood_rehearsal']['parent_binding_sha256'])
                    self.assertEqual(stage['status'], 'failed')
                    self.assertEqual(stage['execution'], pending['dogfood_rehearsal']['execution'])
                    retained = None if diagnostic else result
                    retained_hash = None if retained is None else shared.evidence_sha256(retained)
                    self.assertEqual((stage['result'], stage['result_sha256']), (retained, retained_hash))
                    pending['dogfood_rehearsal'] = stage
                    self.assertEqual(report['capsule_contract_errors'](pending), [])
                    payloads = archive_payloads | {'capsule.json': pending}
                    payloads.pop('dogfood-rehearsal.json')
                    if diagnostic:
                        # Bypass the producer and coherently rehash a foreign receipt for the independent readers.
                        stage.update(result=result, result_sha256=shared.evidence_sha256(result))
                        self.assertTrue(any(diagnostic in error for error in report['capsule_contract_errors'](pending)))
                    if stage['result'] is not None:
                        payloads['dogfood-rehearsal.json'] = stage['result']
                    payloads['gate-result.json'] = shared.gate_result_projection(pending)
                    archive = case / original_archive.name
                    identity = self.write_archive(archive, payloads)
                    if diagnostic:
                        with self.assertRaisesRegex(ValueError, diagnostic):
                            verifier['verify_snapshot'](archive, self.candidate)
                        with self.assertRaisesRegex(ValueError, diagnostic):
                            policy.verify_technical(self.candidate, path, archive)
                        continue
                    verified, prior = verifier['verify_snapshot'](archive, self.candidate)
                    terminal = self.gate.complete_evidence_archive(prior, identity, verified)
                    capsule_path = case / 'capsule.json'
                    capsule_path.write_bytes(shared.encoded(terminal))
                    capsule_path.with_name('gate-result.json').write_bytes(shared.encoded({
                        **shared.gate_result_projection(terminal), 'capsule_sha256': shared.read_artifact(capsule_path).sha256}))
                    observation = policy.verify_technical(self.candidate, capsule_path, archive)
                    self.assertEqual(observation['state'], 'failed')
                    self.assertEqual(observation['rehearsal']['result_sha256'], retained_hash)

    def test_malformed_capsule_types_are_rejected_by_report_archive_and_reuse(self):
        import runpy
        import subprocess
        shared = self.gate.gate_evidence
        report_script = self.collector_repository / 'rebuild/scripts/check-validation-report'
        make_report = runpy.run_path(str(report_script))['self_test_report']
        archive_script = self.collector_repository / 'rebuild/scripts/verify-validation-archive'
        mutations = (
            (('official_v11', 'required_step_count'), '55', 'required_step_count'),
            (('official_v11', 'status_counts', 'passed'), '55', 'status_counts'),
            (('official_v11', 'required_step_count'), True, 'required_step_count'),
            (('execution_environment', 'tools', 'git', 'status'), [], 'probe status'),
            (('dependency_snapshot', 'cargo_lock', 'status'), {}, 'identity status'),
            (('gate_configuration', 'argv_status'), [], 'argv_status'),
            (('gate_configuration', 'external_transmission', 'scope'), [[]], 'target scope'),
            (('official_v11', 'performance', 'observed', 'analysis_snapshot_count'), [], 'performance evidence'),
            (('official_v11', 'performance', 'observed', 'analysis_graph_item_count'), '1', 'performance evidence'),
        )
        directory = tempfile.TemporaryDirectory(prefix='volicord-copied-capsule-types-')
        self.addCleanup(directory.cleanup)
        root = Path(directory.name)
        report_path = root / 'report.md'
        report_path.write_text(make_report(self.capsule))
        capsule_path = root / 'capsule.json'
        archive = root / self.archive.name
        report_command = [sys.executable, report_script, report_path, '--capsule', capsule_path]
        archive_command = [sys.executable, archive_script, archive, '--expected-candidate', self.candidate]
        for fields, replacement, diagnostic in mutations:
            with self.subTest(fields=fields):
                payload = self.archive_payloads(self.archive)
                terminal = copy.deepcopy(self.capsule)
                for record in (payload['capsule.json'], terminal):
                    for key in fields[:-1]:
                        record = record[key]
                    record[fields[-1]] = replacement
                identity = self.write_archive(archive, payload)
                terminal['evidence_archive'].update(
                    {key: identity[key] for key in ('sha256', 'size_bytes', 'member_count')})
                body = shared.encoded(terminal)
                capsule_path.write_bytes(body)
                capsule_path.with_name('gate-result.json').write_bytes(shared.encoded({
                    **shared.gate_result_projection(terminal), 'capsule_sha256': shared.bytes_identity(body)['sha256']}))
                for argv in (report_command, archive_command):
                    observed = subprocess.run(argv, capture_output=True, text=True)
                    self.assertEqual(observed.returncode, 1, observed.stderr)
                    self.assertIn(diagnostic, observed.stderr)
                    self.assertNotIn('Traceback', observed.stderr)
                with self.assertRaisesRegex(ValueError, diagnostic):
                    policy.verify_technical(self.candidate, capsule_path, archive)
                archive.unlink()

    def test_reuse_rejects_conflicting_interrupted_final_leaves(self):
        path, archive, _ = self.final_controls['interrupted']
        for mutation, expected in (('outcome', 'Final counts'), ('order', 'retained execution or order'),
                                   ('missing-time', 'Final command 2 has an invalid execution interval')):
            with self.subTest(mutation=mutation):
                payloads = self.archive_payloads(archive)
                commands = payloads['final-summary.json']['commands']
                if mutation == 'outcome':
                    commands[1].update(outcome='succeeded', wrapper_exit_code=0)
                    del commands[1]['stop_cause']
                elif mutation == 'order':
                    commands.reverse()
                else:
                    del commands[1]['ended_monotonic_ns']
                target = self.path.parent / f'final-{mutation}.tar.gz'
                self.write_archive(target, payloads)
                with self.assertRaisesRegex(ValueError, expected):
                    policy.verify_technical(self.candidate, path, target)

    def test_reuse_rejects_conflicting_admission_and_pending_archive_verdicts(self):
        evidence = self.gate.gate_evidence
        for mutation, diagnostic in (
            ('receipt-blocked', 'admission receipt disagrees'),
            ('receipt-missing-check', 'admission receipt disagrees'),
            ('both-missing-authority', 'admission checks are incomplete'),
            ('pending-blocked', 'contradictory archive blocker'),
            ('missing-prerequisites', 'truthful pre-verification gate snapshot'),
        ):
            with self.subTest(mutation=mutation):
                values = self.archive_payloads(self.archive)
                admission, capsule = values['admission.json'], values['capsule.json']
                if mutation == 'receipt-blocked':
                    admission.update(status='blocked', eligible=False, blocking_classification='authorization_blocked')
                elif mutation == 'receipt-missing-check':
                    admission['checks'].pop()
                elif mutation == 'both-missing-authority':
                    for checks in (admission['checks'], capsule['admission_checks']):
                        checks[:] = [row for row in checks if row['name'] != 'operator_external_transmission_authorization']
                elif mutation == 'pending-blocked':
                    capsule['blocking_classification'] = 'authorization_blocked'
                    with self.assertRaisesRegex(ValueError, diagnostic):
                        self.gate.complete_evidence_archive(capsule, {}, {})
                else:
                    del capsule['evidence_archive']['prerequisites_passed']
                values['gate-result.json'] = evidence.gate_result_projection(capsule)
                target = self.path.parent / f'admission-{mutation}.tar.gz'
                self.write_archive(target, values)
                with self.assertRaisesRegex(ValueError, diagnostic):
                    policy.verify_technical(self.candidate, self.path, target)

    def test_final_cleanup_is_required_by_archive_report_and_reuse(self):
        import runpy
        evidence = self.gate.gate_evidence
        verifier = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/verify-validation-archive'))
        reporter = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        self.assertEqual(policy.verify_technical(self.candidate, self.path, self.archive)['state'], 'passed')
        for label, cleanup in (('missing', None), ('forced', {'complete': True, 'signals_sent': [15], 'error_kinds': []})):
            with self.subTest(label=label):
                payload = self.archive_payloads(self.archive)
                pending = payload['capsule.json']
                terminal = copy.deepcopy(self.capsule)
                leaves = (pending['final_aggregate']['commands'][0], terminal['final_aggregate']['commands'][0],
                          payload['final-summary.json']['commands'][0])
                for leaf in leaves:
                    if cleanup is None:
                        del leaf['cleanup']
                    else:
                        leaf['cleanup'] = cleanup
                payload['gate-result.json'] = evidence.gate_result_projection(pending)
                diagnostic = 'cooperative cleanup'
                self.assertTrue(any(diagnostic in error for error in reporter['capsule_contract_errors'](terminal)))
                target = self.path.parent / f'final-{label}-cleanup.tar.gz'
                self.write_archive(target, payload)
                with self.assertRaisesRegex(ValueError, diagnostic):
                    verifier['verify_snapshot'](target, self.candidate)
                with self.assertRaisesRegex(ValueError, diagnostic):
                    policy.verify_technical(self.candidate, self.path, target)

    def test_reuse_rejects_final_leaf_timeline_conflicts(self):
        import runpy
        report = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        for mutation, changes, diagnostic in (
            ('missing-time', {'ended_monotonic_ns': None}, 'invalid execution interval'),
            ('naive-time', {'ended_at': '2026-08-21T00:00:00.500000'}, 'invalid execution interval'),
            ('reversed', {'ended_monotonic_ns': 0}, 'invalid execution interval'),
            ('overlap', {'started_monotonic_ns': 1_000_000}, 'outside the aggregate interval'),
            ('after-official', {'ended_monotonic_ns': 181_500_000_000}, 'outside the aggregate interval'),
            ('snapshot-disagreement', {'ended_at': '2026-08-21T00:00:00.500000+00:00'}, 'disagrees with retained execution'),
        ):
            with self.subTest(mutation=mutation):
                values = self.archive_payloads(self.archive)
                values['final-summary.json']['commands'][-1].update(changes)
                if mutation != 'snapshot-disagreement':
                    values['capsule.json']['final_aggregate']['commands'][-1].update(changes)
                    terminal = copy.deepcopy(self.capsule)
                    terminal['final_aggregate']['commands'][-1].update(changes)
                    self.assertTrue(any(diagnostic in error for error in report['capsule_contract_errors'](terminal)))
                target = self.path.parent / f'final-timeline-{mutation}.tar.gz'
                self.write_archive(target, values)
                with self.assertRaisesRegex(ValueError, diagnostic):
                    policy.verify_technical(self.candidate, self.path, target)

    def test_reuse_accepts_wall_clock_rollback_with_ordered_monotonic_receipts(self):
        import runpy
        evidence = self.gate.gate_evidence
        report = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        verifier = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/verify-validation-archive'))
        values = self.archive_payloads(self.archive)
        rollback = '2025-08-20T23:59:59+00:00'
        for final in (values['final-summary.json'], values['capsule.json']['final_aggregate']):
            final['commands'][-1]['ended_at'] = rollback
            final['ended_at'] = rollback
        preflight = next(row for row in values['processes.json']['processes']
                         if row['artifact'] == 'v11-preflight/result.json')
        preflight.update(started_at=rollback, ended_at=rollback)
        target = self.path.parent / 'clock-rollback' / self.archive.name
        target.parent.mkdir()
        identity = self.write_archive(target, values)
        verified, pending = verifier['verify_snapshot'](target, self.candidate)
        terminal = self.gate.complete_evidence_archive(pending, identity, verified)
        terminal['candidate_continuity_checks'].append({'boundary': evidence.TERMINAL_CONTINUITY_BOUNDARY,
            **self.gate.candidate_continuity_check(self.candidate, self.candidate, 0, [])})
        capsule_path = target.with_name('capsule.json')
        capsule_bytes = evidence.encoded(terminal)
        capsule_path.write_bytes(capsule_bytes)
        capsule_path.with_name('gate-result.json').write_bytes(evidence.encoded({
            **evidence.gate_result_projection(terminal), 'capsule_sha256': evidence.bytes_identity(capsule_bytes)['sha256']}))
        self.assertEqual(report['capsule_contract_errors'](terminal), [])
        before = self.owners.counts.copy()
        self.assertEqual(policy.verify_technical(self.candidate, capsule_path, target)['state'], 'passed')
        self.assertEqual(self.owners.counts, before)

    def test_reuse_rejects_rehashed_provider_scope_or_incomplete_decision_clearance(self):
        import runpy
        evidence = self.gate.gate_evidence
        reporter = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        verifier = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/verify-validation-archive'))

        def mutate_provider(capsule, field, value):
            provider = capsule['live_provider_qualification']
            if value is None:
                del provider['evidence']['fixture'][field]
            else:
                provider['evidence']['fixture'][field] = value
            provider['evidence_sha256'] = evidence.evidence_sha256(provider['evidence'])

        for label, diagnostic, mutate in (
            ('source-count', 'bounded success/degradation', lambda c: mutate_provider(c, 'source_count', 2)),
            ('oversized', 'bounded success/degradation',
             lambda c: mutate_provider(c, 'transmitted_bytes', evidence.PROVIDER_MAX_SOURCE_BYTES + 1)),
            ('missing-size', 'bounded success/degradation', lambda c: mutate_provider(c, 'transmitted_bytes', None)),
            ('missing-original-size', 'bounded success/degradation', lambda c: mutate_provider(c, 'original_bytes', None)),
            ('longer-than-source', 'bounded success/degradation', lambda c: mutate_provider(
                c, 'transmitted_bytes', c['live_provider_qualification']['evidence']['fixture']['original_bytes'] + 1)),
            ('wrong-fixture-identity', 'bounded success/degradation',
             lambda c: mutate_provider(c, 'content_sha256', 'b' * 64)),
            ('wrong-authorization', 'matching authorization',
             lambda c: c['gate_configuration'].update(provider_authorization_assertion_id='other-assertion')),
            ('active-trigger', 'no active revisit triggers', lambda c: c['active_decision_revisit_triggers'].append(
                c['decision_revisit_trigger_source']['assessed_decision_ids'][0])),
            ('missing-triggers', 'no active revisit triggers', lambda c: c.pop('active_decision_revisit_triggers')),
            ('wrong-source-count', 'no active revisit triggers',
             lambda c: c['decision_revisit_trigger_source'].update(assessed_decision_count=True)),
            ('wrong-register-digest', 'candidate Decision register',
             lambda c: c['decision_revisit_trigger_source'].update(content_sha256='b' * 64)),
            ('incomplete-register-assessment', 'candidate Decision register',
             lambda c: c['decision_revisit_trigger_source'].update(
                 assessed_decision_ids=c['decision_revisit_trigger_source']['assessed_decision_ids'][:1],
                 assessed_decision_count=1)),
            ('missing-candidate-source', 'candidate Decision register',
             lambda c: c['dependency_snapshot']['qualification_inputs'].pop(evidence.DECISION_REGISTER_PATH)),
            ('incomplete-candidate-source', 'candidate Decision register',
             lambda c: c['dependency_snapshot']['qualification_inputs'][evidence.DECISION_REGISTER_PATH].pop('bytes')),
            ('unassessed-candidate-register', 'candidate Decision register',
             lambda c: c['dependency_snapshot']['qualification_inputs'][evidence.DECISION_REGISTER_PATH].update(
                 decision_register=None)),
        ):
            with self.subTest(label=label):
                terminal = copy.deepcopy(self.capsule)
                mutate(terminal)
                self.assertTrue(any(diagnostic in error for error in reporter['capsule_contract_errors'](terminal)))
                values = self.archive_payloads(self.archive)
                pending = values['capsule.json']
                mutate(pending)
                with self.assertRaisesRegex(ValueError, 'prerequisite state is inconsistent'):
                    self.gate.complete_evidence_archive(pending, {}, {})
                target = self.path.parent / f'stage-proof-{label}.tar.gz'
                self.write_archive(target, values)
                for read in (lambda: verifier['verify_snapshot'](target, self.candidate),
                             lambda: policy.verify_technical(self.candidate, self.path, target)):
                    with self.assertRaisesRegex(ValueError, 'prerequisite state is inconsistent|' + diagnostic):
                        read()

    def test_independent_archive_checks_the_candidate_inputs_and_failure_blocker(self):
        import runpy
        evidence = self.gate.gate_evidence
        verifier = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/verify-validation-archive'))
        reporter = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        for condition in ('both-register-claims', 'missing-tracked-register', 'failed-blocker',
                          'malformed-archive-state', 'empty-triggers-with-invalid-result'):
            with self.subTest(condition=condition):
                invalid_result = condition in ('failed-blocker', 'empty-triggers-with-invalid-result')
                original = self.invalid_archive if invalid_result else self.archive
                values = self.archive_payloads(original)
                capsule = values['capsule.json']
                if condition == 'both-register-claims':
                    capsule['decision_revisit_trigger_source']['content_sha256'] = 'b' * 64
                    capsule['dependency_snapshot']['qualification_inputs'][evidence.DECISION_REGISTER_PATH]['sha256'] = 'b' * 64
                elif condition == 'missing-tracked-register':
                    values['tracked-files.json']['files'] = [item for item in values['tracked-files.json']['files']
                        if item['path'] != evidence.DECISION_REGISTER_PATH]
                elif condition == 'malformed-archive-state':
                    capsule['evidence_archive']['status'] = []
                elif condition == 'empty-triggers-with-invalid-result':
                    capsule.update(active_decision_revisit_triggers=[],
                        decision_revisit_trigger_assessment=evidence.FAILED_REVISIT_ASSESSMENT)
                    terminal = copy.deepcopy(self.invalid_capsule)
                    terminal.update(active_decision_revisit_triggers=[],
                        decision_revisit_trigger_assessment=evidence.FAILED_REVISIT_ASSESSMENT)
                    self.assertTrue(any('without a usable official V11 result' in error
                                        for error in reporter['capsule_contract_errors'](terminal)))
                else:
                    capsule['blocking_classification'] = 'final_failed'
                    terminal = copy.deepcopy(self.invalid_capsule)
                    terminal['blocking_classification'] = 'final_failed'
                    diagnostic = 'official V11 blocker classification'
                    self.assertTrue(any(diagnostic in error for error in reporter['capsule_contract_errors'](terminal)))
                    with self.assertRaisesRegex(ValueError, diagnostic):
                        self.gate.complete_evidence_archive(capsule, {}, {})
                values['gate-result.json'] = evidence.gate_result_projection(capsule)
                target = self.path.parent / f'candidate-input-{condition}.tar.gz'
                self.write_archive(target, values)
                diagnostic = {'failed-blocker': 'official V11 blocker classification',
                              'empty-triggers-with-invalid-result': 'without a usable official V11 result',
                              'malformed-archive-state': 'invalid evidence archive lifecycle state'}.get(
                                  condition, 'qualification input differs from candidate tracked file')
                with self.assertRaisesRegex(ValueError, diagnostic):
                    verifier['verify_snapshot'](target, self.candidate)
                with self.assertRaisesRegex(ValueError, diagnostic):
                    policy.verify_technical(self.candidate, self.path, target)

    def test_mapped_coverage_requires_complete_bound_execution_receipts(self):
        import runpy
        reporter = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        verifier = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/verify-validation-archive'))
        diagnostic = 'mapped-test coverage lacks exact Final execution evidence'
        for label, mutate in (
            ('details', lambda stage: stage.pop('details')),
            ('count', lambda stage: stage['details'].update(mapped_test_count=0)),
            ('receipt', lambda stage: stage['details']['mapped_tests'][0].pop('execution_sha256')),
            ('different-receipt-hash', lambda stage: stage['details']['mapped_tests'][0].update(
                execution_sha256='9' * 64)),
            ('missing-execution', lambda stage: stage['details']['executions'].clear()),
            ('different-execution', lambda stage: stage['details']['executions'][0].update(binary_sha256='9' * 64)),
            ('failed-execution', lambda stage: stage['details']['executions'][0].update(exit_code=1)),
            ('mapping', lambda stage: stage['details'].update(mapping_sha256='b' * 64)),
            ('scope', lambda stage: stage['details'].update(receipt_scope='b' * 32)),
            ('package', lambda stage: stage['details']['mapped_tests'][0].update(package='other-package')),
            ('target', lambda stage: stage['details']['mapped_tests'][0].update(target='other-target')),
            ('stdout', lambda stage: stage['details']['test_stdout'].update(sha256='b' * 64)),
        ):
            with self.subTest(label=label):
                terminal = copy.deepcopy(self.capsule)
                mutate(terminal['contract_coverage_execution'])
                self.assertTrue(any(diagnostic in error for error in reporter['capsule_contract_errors'](terminal)))
                values = self.archive_payloads(self.archive)
                mutate(values['capsule.json']['contract_coverage_execution'])
                target = self.path.parent / f'mapped-coverage-{label}.tar.gz'
                self.write_archive(target, values)
                with self.assertRaisesRegex(ValueError, diagnostic):
                    verifier['verify_snapshot'](target, self.candidate)
                with self.assertRaisesRegex(ValueError, diagnostic):
                    policy.verify_technical(self.candidate, self.path, target)

    def test_reuse_rejects_changed_final_use_path_order_and_stream(self):
        for condition, expected in (("path", "retained Final artifact"),
                                    ("order", "preflight must complete before"),
                                    ("stream", "Final capsule command disagrees")):
            with self.subTest(condition=condition):
                values = self.archive_payloads(self.archive)
                receipts = {entry['artifact']: entry for entry in values['processes.json']['processes']}
                preflight = receipts['v11-preflight/result.json']
                official = receipts['official-v11-invocation/result.json']
                if condition == 'path':
                    official['argv'][5] = '<gate-artifact>/alternate/summary.json'
                elif condition == 'order':
                    preflight['ended_monotonic_ns'] = official['ended_monotonic_ns']
                else:
                    values['final-summary.json']['commands'][-1]['streams']['stdout']['sha256'] = '0' * 64
                target = self.path.parent / f'final-use-{condition}.tar.gz'
                self.write_archive(target, values)
                with self.assertRaisesRegex(ValueError, expected):
                    policy.verify_technical(self.candidate, self.path, target)

    def test_reuse_rejects_missing_continuity_and_inconsistent_qualification(self):
        import runpy
        reporter = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))

        def observations(capsule):
            return capsule['candidate_continuity_checks']

        def boundaries(capsule):
            return capsule['official_v11']['qualification']['observations']

        mutations = (
            ('missing', 'candidate continuity', lambda capsule: observations(capsule).clear()),
            ('missing-before-archive', 'candidate continuity', lambda capsule: observations(capsule).pop(4)),
            ('repeated', 'candidate continuity', lambda capsule: observations(capsule).insert(0, observations(capsule)[0])),
            ('reordered', 'candidate continuity', lambda capsule: observations(capsule).__setitem__(
                slice(0, 2), list(reversed(observations(capsule)[:2])))),
            ('other-candidate', 'clean exact-candidate', lambda capsule: observations(capsule)[0]['details'].update(
                observed_candidate_head='f' * 40)),
            ('dirty', 'clean exact-candidate', lambda capsule: observations(capsule)[3]['details'].update(
                dirty_entry_count=1, dirty_entries=['?? fixture'])),
            ('missing-publication', 'start, end and publication', lambda capsule: boundaries(capsule).pop('publication')),
            ('changed-publication', 'invalid V11 publication', lambda capsule: boundaries(capsule)['publication'].update(
                build_source_valid=False)),
        )
        for label, diagnostic, mutate in mutations:
            with self.subTest(label=label):
                terminal = copy.deepcopy(self.capsule)
                mutate(terminal)
                self.assertTrue(any(diagnostic in error for error in reporter['capsule_contract_errors'](terminal)))
                values = self.archive_payloads(self.archive)
                mutate(values['capsule.json'])
                target = self.path.parent / f'observation-{label}.tar.gz'
                self.write_archive(target, values)
                with self.assertRaisesRegex(ValueError, diagnostic):
                    policy.verify_technical(self.candidate, self.path, target)

    def test_reuse_rejects_stage_order_and_credential_audit_target(self):
        for label, diagnostic in (
            ('provider-preflight', 'preflight started before live_provider_qualification completed'),
            ('audit-order', 'credential_retention_audit started before official_v11 completed'),
            ('audit-target', 'credential audit must inspect the official V11 output directory'),
            ('both-targets', 'official V11 must identify its gate-owned output directory'),
            ('missing-time', 'preflight has an invalid execution interval'),
        ):
            with self.subTest(label=label):
                values = self.archive_payloads(self.archive)
                receipts = {entry['artifact']: entry for entry in values['processes.json']['processes']}
                provider = receipts['live-provider-qualification/result.json']
                preflight = receipts['v11-preflight/result.json']
                official = receipts['official-v11-invocation/result.json']
                audit = receipts['credential-retention-audit/result.json']
                if label == 'provider-preflight':
                    provider['ended_monotonic_ns'] = preflight['ended_monotonic_ns']
                elif label == 'audit-order':
                    audit.update(started_monotonic_ns=preflight['started_monotonic_ns'],
                                 ended_monotonic_ns=preflight['ended_monotonic_ns'])
                elif label == 'missing-time':
                    del preflight['ended_monotonic_ns']
                else:
                    alternate = '<gate-artifact>/different-v11-output'
                    audit['argv'][-1] = alternate
                    if label == 'both-targets':
                        official['argv'][official['argv'].index('--output-dir') + 1] = alternate
                target = self.path.parent / f'qualification-{label}.tar.gz'
                self.write_archive(target, values)
                with self.assertRaisesRegex(ValueError, diagnostic):
                    policy.verify_technical(self.candidate, self.path, target)

    def test_stage_routes_are_bound_from_gate_execution_to_reuse(self):
        import runpy
        shared = self.gate.gate_evidence
        verifier = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/verify-validation-archive'))
        routes = {
            'dogfood_rehearsal': ('--output', 'dogfood-rehearsal', 'rehearsal must identify'),
            'live_provider_qualification': ('--evidence-output', 'live-provider-qualification/evidence.json',
                                            'provider qualification must identify'),
            'official_v11': ('--output-dir', 'official-v11', 'official V11 must identify'),
            'credential_retention_audit': ('--artifact-dir', 'official-v11', 'credential audit must inspect'),
        }
        self.assertEqual(policy.verify_technical(self.candidate, self.path, self.archive)['state'], 'passed')
        for stage, (flag, relative, diagnostic) in routes.items():
            directory = shared.QUALIFICATION_WRAPPER_DIRECTORIES[stage]
            name = f'{directory}/result.json'
            raw = json.loads((self.path.parent / name).read_bytes())
            self.assertEqual(raw['argv'][raw['argv'].index(flag) + 1], str(self.path.parent / relative))
            for mutation in ('changed', 'missing'):
                with self.subTest(stage=stage, mutation=mutation):
                    values = self.archive_payloads(self.archive)
                    receipt = next(p for p in values['processes.json']['processes'] if p['artifact'] == name)
                    index = receipt['argv'].index(flag)
                    self.assertEqual(receipt['argv'][index + 1], '<gate-artifact>/' + relative)
                    if mutation == 'changed':
                        receipt['argv'][index + 1] = '<gate-artifact>/other-output'
                    else:
                        del receipt['argv'][index:index + 2]
                        receipt['non_structural_argument_roles'] = [
                            [offset - 2 if offset > index else offset, classification, role]
                            for offset, classification, role in receipt['non_structural_argument_roles']
                            if offset not in (index, index + 1)]
                    path = self.path.parent / f'output-route-{stage}-{mutation}.tar.gz'
                    self.write_archive(path, values)
                    expected_error = diagnostic if mutation == 'changed' else 'command-family grammar'
                    with self.assertRaisesRegex(ValueError, expected_error):
                        verifier['verify_snapshot'](path, self.candidate)
                    with self.assertRaisesRegex(ValueError, expected_error):
                        policy.verify_technical(self.candidate, self.path, path)

    def test_reuse_uses_the_verified_archive_snapshot(self):
        target = self.path.parent / self.archive.name
        # Give this control its own directory while retaining the bound basename.
        target = target.parent / 'snapshot-control' / target.name
        target.parent.mkdir()
        shutil.copyfile(self.archive, target)
        payloads = self.archive_payloads(self.archive)
        payloads['gate-result.json']['status'] = 'invalid-test-status'
        replacement = target.with_name('replacement.tar.gz')
        alternate = self.write_archive(replacement, payloads)

        shared = self.gate.gate_evidence
        read = shared.bounded_artifact_bytes
        reads = []

        def replace_after_read(path, *arguments):
            data = read(path, *arguments)
            if path == target:
                reads.append(path)
                replacement.replace(target)
            return data

        with patch.object(shared, 'bounded_artifact_bytes', side_effect=replace_after_read):
            result = policy.verify_technical(self.candidate, self.path, target)
        self.assertEqual(reads, [target])
        self.assertEqual(result['archive_sha256'], self.capsule['evidence_archive']['sha256'])
        self.assertNotEqual(result['archive_sha256'], alternate['sha256'])
        with self.assertRaisesRegex(ValueError, 'truthful pre-verification'):
            policy.verify_technical(self.candidate, self.path, target)

    def test_successful_producer_capsule_is_consumed(self):
        import runpy
        before = self.owners.counts.copy()
        run_path = runpy.run_path
        def independent_reader(path, *args, **kwargs):
            self.assertNotIn(Path(path).name, {'gate.py', 'check-validation-report'})
            return run_path(path, *args, **kwargs)

        with patch.object(runpy, 'run_path', side_effect=independent_reader):
            result = policy.verify_technical(self.candidate, self.path, self.archive)
        self.assertEqual(self.owners.counts, before, 'technical verification reran a gate owner')
        self.assertEqual(result['state'], 'passed')
        self.assertEqual(result['candidate_head'], self.candidate)
        self.assertEqual(self.capsule['candidate_continuity_checks'][-1]['boundary'], 'archive_publication')

    def test_captured_rehearsal_process_roundtrips_through_archive_and_reuse(self):
        import rehearsal
        import rehearsal_contract
        import runpy

        shared = self.gate.gate_evidence
        verifier = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/verify-validation-archive'))
        reporter = runpy.run_path(str(self.collector_repository / 'rebuild/scripts/check-validation-report'))
        directory = self.path.parent / 'rehearsal-process-roundtrip'
        logs = rehearsal.Processes(directory)
        self.assertEqual(logs.run(['sh', '-c', 'printf "real receipt\\n"']), b'real receipt\n')
        captured, = json.loads((directory / 'manifest.json').read_bytes())
        self.assertEqual(captured['stdout'], shared.bytes_identity((directory / 'process-0000.stdout').read_bytes()))
        for label in ('normal', 'missing-cleanup', 'forced-cleanup', 'changed-stop'):
            with self.subTest(label=label):
                payload = self.archive_payloads(self.archive)
                pending = payload['capsule.json']
                stage = pending['dogfood_rehearsal']
                process = copy.deepcopy(captured)
                if label == 'missing-cleanup':
                    del process['cleanup']
                elif label == 'forced-cleanup':
                    process['cleanup']['signals_sent'] = [15]
                elif label == 'changed-stop':
                    process['termination'] = 'timeout'
                result = stage['result']
                result['processes'].append(process)
                result['result_id'] = rehearsal_contract.digest({key: value for key, value in result.items()
                                                                 if key != 'result_id'})
                stage['result_sha256'] = shared.evidence_sha256(result)
                payload['dogfood-rehearsal.json'] = result
                payload['gate-result.json'] = shared.gate_result_projection(pending)
                target = directory / label / self.archive.name
                target.parent.mkdir()
                identity = self.write_archive(target, payload)
                if label != 'normal':
                    self.assertTrue(any('rehearsal process' in error for error in reporter['capsule_contract_errors'](pending)))
                    with self.assertRaisesRegex(ValueError, 'rehearsal process'):
                        verifier['verify_snapshot'](target, self.candidate)
                    with self.assertRaisesRegex(ValueError, 'rehearsal process'):
                        policy.verify_technical(self.candidate, self.path, target)
                    continue
                verified, prior = verifier['verify_snapshot'](target, self.candidate)
                terminal = self.gate.complete_evidence_archive(prior, identity, verified)
                terminal['candidate_continuity_checks'].append({'boundary': shared.TERMINAL_CONTINUITY_BOUNDARY,
                    **shared.candidate_continuity_check(self.candidate, self.candidate, 0, [])})
                self.assertEqual(reporter['capsule_contract_errors'](terminal), [])
                path = target.with_name('capsule.json')
                body = shared.encoded(terminal)
                path.write_bytes(body)
                path.with_name('gate-result.json').write_bytes(shared.encoded({
                    **shared.gate_result_projection(terminal), 'capsule_sha256': shared.bytes_identity(body)['sha256']}))
                self.assertEqual(policy.verify_technical(self.candidate, path, target)['state'], 'passed')

    def test_preparation_and_qualification_reuse_without_technical_execution(self):
        import campaign as c
        import collection_runs
        import campaign_self_test as support
        import resource_observer
        import result_lineage
        import subprocess
        import review_operations as ops
        from review_operations_self_test import insufficient_draft
        from functools import partial
        import contextlib
        import io
        import sys
        self.enterContext(patch.object(c, 'ROOT', self.collector_repository))
        self.enterContext(patch.object(collection_runs, 'producer_paths',
            return_value=self.collector_producers))
        before = self.owners.counts.copy()
        def entry(*arguments):
            stdout = io.StringIO()
            with patch.object(sys, 'argv', ['dogfood-campaign', *map(str, arguments)]), contextlib.redirect_stdout(stdout):
                self.assertEqual(c.main(), 0)
            return json.loads(stdout.getvalue())
        # Only support Product collection invokes its fake executables. The reuse
        # boundary itself may inspect Git identity but must execute no technical owner.
        original_run = subprocess.run
        original_popen = subprocess.Popen
        def read_only_spawn(argv, *args, **kwargs):
            if Path(argv[0]).name != 'git':
                raise AssertionError(f'process spawned during evidence reuse: {argv[0]}')
            return original_popen(argv, *args, **kwargs)
        def read_only_git(argv, *args, **kwargs):
            if Path(argv[0]).name != 'git':
                raise AssertionError(f'technical execution during evidence reuse: {argv[0]}')
            return original_run(argv, *args, **kwargs)
        with patch.object(resource_observer, 'observe', side_effect=AssertionError('observer started')), \
             patch.object(c, 'install_candidate', side_effect=AssertionError('candidate rebuilt')), \
             patch.object(subprocess, 'run', side_effect=read_only_git), \
             patch.object(subprocess, 'Popen', side_effect=read_only_spawn):
            # Fixture cloning and identity qualification are authored support;
            # prepare_campaign and verify_technical are the real consumers.
            with patch.object(harness, 'git_head', return_value=self.candidate):
                support.prepare(Path(self.temp.name) / 'reuse-campaign',
                    Path(self.temp.name) / 'reuse-sources', self.binary,
                    capsule_path=self.path, archive_path=self.archive)
        root = Path(self.temp.name) / 'reuse-campaign'
        prep = c.read_json(root / 'preparation.json')
        self.assertEqual(prep['technical_gate']['state'], 'passed')
        self.assertEqual(prep['technical_gate']['execution'], 'reused')
        self.assertEqual(prep['resource_observation'], 'not_selected')
        # Repeat unchanged preparation for a different campaign label. This
        # supplies no new candidate qualification or host-readiness claim.
        with patch.object(harness, 'git_head', return_value=self.candidate), \
             patch.object(c, 'install_candidate', side_effect=AssertionError('repeat rebuilt candidate')), \
             patch.object(subprocess, 'run', side_effect=read_only_git), \
             patch.object(subprocess, 'Popen', side_effect=read_only_spawn):
            support.prepare(Path(self.temp.name) / 'reuse-repeat-campaign',
                Path(self.temp.name) / 'reuse-repeat-sources', self.binary,
                capsule_path=self.path, archive_path=self.archive)
        self.assertEqual(self.owners.counts, before)
        # Build the explicitly authored raw support inputs before exercising
        # collection; fixture construction is not campaign execution.
        # Build/collect the eight raw support slots through maintained consumers.
        captures, bundles = [], {}
        with patch.object(harness, 'git_head', return_value=self.candidate), \
             patch.object(harness, 'git_clean', return_value=True), \
             patch.object(resource_observer, 'observe', side_effect=AssertionError('collection started observer')):
            for kind in c.CLASSES:
                for label in c.work_labels(kind):
                    _, work, resume, bundle = support.fixture_for(
                        Path(self.temp.name) / 'reuse-fixtures', kind, label, campaign_root=root)
                    captures.append(work)
                    if 'resume' in c.session_roles(kind, label): captures.append(resume)
                    bundles[c.work_key(kind, label)] = bundle
            with patch.object(c, 'run_checked', side_effect=support.fake_enable_command):
                activation = entry('activate-all', '--campaign-root', root)
            self.assertTrue(all(j['integration_execution'] == 'generated' for j in activation['journeys']))
            configs = {path: path.read_bytes() for path in root.glob('journeys/*/repository/.codex/*')}
            with patch.object(c, 'run_checked', side_effect=AssertionError('repeat changed reviewed integration')):
                activation = entry('activate-all', '--campaign-root', root)
            self.assertTrue(all(j['integration_execution'] == 'reused' for j in activation['journeys']))
            self.assertEqual(configs, {path: path.read_bytes() for path in configs})
            # A reviewed integration mismatch remains a blocker, with no hidden repair.
            path = next(path for path in configs if path.name == 'volicord-integration.json')
            original = path.read_bytes()
            changed = json.loads(original); changed['runtime'] = '/wrong-runtime'
            path.write_text(json.dumps(changed))
            with patch.object(c, 'run_checked', side_effect=AssertionError('silent repair')), self.assertRaises(ValueError):
                entry('activate-all', '--campaign-root', root)
            path.write_bytes(original)
            with patch.object(subprocess, 'run', side_effect=read_only_git), \
                 patch.object(subprocess, 'Popen', side_effect=read_only_spawn), \
                 patch.object(resource_observer, 'start_identity', side_effect=AssertionError('telemetry PID lookup')), \
                 patch.object(resource_observer, 'sample', side_effect=AssertionError('telemetry sampling')):
                collector = partial(c.collect_batch, exporter=support.batch_exporter(bundles),
                    documenter=support.documenter, snapshotter=support.snapshotter)
                with patch.object(c, 'collect_batch', collector):
                    entry('collect-batch', '--campaign-root', root,
                        *[argument for capture in captures for argument in ('--raw-rollout', capture)])
                evaluation = entry('evaluate', '--campaign-root', root)
        evaluation_path = root / evaluation['evaluation']
        target = Path(self.temp.name) / 'reuse-review'
        with patch.object(resource_observer, 'observe', side_effect=AssertionError('review started observer')):
            with patch.object(subprocess, 'run', side_effect=read_only_git), \
                 patch.object(subprocess, 'Popen', side_effect=read_only_spawn):
                entry('prepare-qualitative-review', '--campaign-root', root, '--output', target,
                    '--reviewer-kind', 'agent', '--review-session-id', 'independent-support-review',
                    '--machine-evaluation', evaluation_path)
                insufficient_draft(target)
                entry('record-qualitative-review', '--review-root', target, '--draft', target / 'draft.json')
        output = Path(self.temp.name) / 'reuse-qualification'
        with patch.object(subprocess, 'run', side_effect=read_only_git), \
             patch.object(subprocess, 'Popen', side_effect=read_only_spawn), \
             patch.object(resource_observer, 'observe', side_effect=AssertionError('qualification started observer')):
            value = entry('qualify', '--campaign-root', root, '--machine-evaluation', evaluation_path,
                '--output', output, '--candidate-head', self.candidate, '--review-root', target,
                '--gate-capsule', self.path, '--gate-archive', self.archive)
        self.assertEqual(value['technical_gate']['state'], 'passed')
        self.assertEqual(value['naturalistic_evidence']['naturalistic_resource']['status'], 'not_observed')
        self.assertEqual(value['naturalistic_evidence']['naturalistic_resource']['measurement']['peak_rss_bytes'], None)
        self.assertFalse(value['replacement_pass_candidate'])
        self.assertIn(policy.COVERAGE_CRITERION, value['qualitative_review']['unresolved_criteria'])
        self.assertEqual(value['reader_acceptance']['state'], 'unresolved')
        with patch.object(subprocess, 'run', side_effect=read_only_git), \
             patch.object(subprocess, 'Popen', side_effect=read_only_spawn):
            published = entry('publish-result-lineage', '--campaign-root', root,
                '--machine-evaluation', evaluation_path, '--review-root', target,
                '--qualification', output / 'qualification.json')
        copied = Path(self.temp.name) / 'reuse-copied'
        shutil.copytree(published['lineage_root'], copied)
        with patch.object(c, 'load_evidence_set', side_effect=AssertionError('original campaign used')):
            with patch.object(subprocess, 'run', side_effect=read_only_git), \
                 patch.object(subprocess, 'Popen', side_effect=read_only_spawn):
                entry('verify-result-lineage', '--lineage-root', copied)
        copied_value = json.loads((copied / 'qualification/qualification.json').read_bytes())
        self.assertEqual(copied_value['naturalistic_evidence']['naturalistic_resource']['status'], 'not_observed')
        self.assertEqual(self.owners.counts, before)

    def test_candidate_executable_binding_remains_required(self):
        self.assertEqual(policy.verify_technical(self.candidate, self.path, self.archive,
            candidate_artifacts=self.artifacts)['state'], 'passed')
        for name in self.artifacts:
            changed = copy.deepcopy(self.artifacts)
            changed[name]['sha256'] = 'f' * 64
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, 'candidate executable mismatch'):
                policy.verify_technical(self.candidate, self.path, self.archive, candidate_artifacts=changed)

    def test_preparation_binds_executables_to_the_first_verified_snapshot(self):
        import campaign as c
        import campaign_self_test as support

        parent = Path(self.temp.name)
        original_bind = c.bind_candidate_artifacts
        for mismatched_executable in (False, True):
            with self.subTest(mismatched_executable=mismatched_executable):
                input_directory = parent / f'swap-evidence-{mismatched_executable}'
                input_directory.mkdir()
                capsule = input_directory / 'capsule.json'
                archive = input_directory / self.archive.name
                shutil.copyfile(self.path, capsule)
                shutil.copyfile(self.archive, archive)
                shutil.copyfile(self.path.with_name('gate-result.json'), input_directory / 'gate-result.json')

                def bind_after_replacement(binary):
                    bindings = original_bind(binary)
                    shutil.copyfile(self.failed_path, capsule)
                    shutil.copyfile(self.failed_archive, archive)
                    if mismatched_executable:
                        bindings['volicord']['sha256'] = 'f' * 64
                    return bindings

                root = parent / f'swap-preparation-{mismatched_executable}'
                def prepare():
                    support.prepare(root, parent / f'swap-sources-{mismatched_executable}', self.binary,
                        capsule_path=capsule, archive_path=archive)

                with patch.object(c, 'ROOT', self.collector_repository), \
                     patch.object(harness, 'git_head', return_value=self.candidate), \
                     patch.object(c, 'bind_candidate_artifacts', side_effect=bind_after_replacement), \
                     patch.object(policy, 'read_technical', wraps=policy.read_technical) as verify:
                    if mismatched_executable:
                        with self.assertRaisesRegex(ValueError, 'candidate executable mismatch'):
                            prepare()
                        self.assertFalse((root / 'preparation.json').exists())
                    else:
                        prepare()
                        retained = c.read_json(root / 'preparation.json')['technical_gate']
                        self.assertEqual(retained['state'], 'passed')
                        self.assertEqual(retained['archive_sha256'], self.capsule['evidence_archive']['sha256'])
                    verify.assert_called_once_with(self.candidate, capsule, archive)

    def test_preparation_rejects_inapplicable_supplied_technical_evidence(self):
        import campaign as c
        import campaign_self_test as support
        tampered = self.path.parent / 'preparation-tampered.tar.gz'
        tampered.write_bytes(self.archive.read_bytes()[:100])
        incompatible = self.path.parent / 'preparation-incompatible.json'
        changed = copy.deepcopy(self.capsule)
        changed['dogfood_rehearsal']['contract'] = 'incompatible-producing-contract'
        incompatible.write_bytes(policy.operations.encoded(changed))
        cases = [('missing-pair', self.path, None, self.candidate),
            ('failed', self.failed_path, self.failed_archive, self.candidate),
            ('tampered', self.path, tampered, self.candidate),
            ('incompatible', incompatible, self.archive, self.candidate),
            ('wrong-candidate', self.path, self.archive, 'f' * 40)]
        counts = self.owners.counts.copy()
        with patch.object(c, 'install_candidate', side_effect=AssertionError('technical prerequisite rebuilt candidate')):
            for label, capsule, archive, candidate in cases:
                root = Path(self.temp.name) / f'prepare-{label}'
                with self.subTest(label=label), patch.object(harness, 'git_head', return_value=candidate):
                    with self.assertRaises((ValueError, OSError, EOFError)):
                        support.prepare(root, Path(self.temp.name) / f'sources-{label}', self.binary,
                            capsule_path=capsule, archive_path=archive)
                    self.assertFalse((root / 'preparation.json').exists())
        self.assertEqual(self.owners.counts, counts)

    def test_opt_in_records_selection_without_starting_observation(self):
        import campaign as c
        import campaign_self_test as support
        import resource_observer as observer
        root = Path(self.temp.name) / 'selected-not-started'
        with patch.object(observer, 'observe', side_effect=AssertionError('selection started observation')):
            support.prepare(root, Path(self.temp.name) / 'selected-sources', self.binary, observe_resources=True)
        preparation = c.read_json(root / 'preparation.json')
        self.assertEqual(preparation['resource_observation'], 'selected')
        self.assertEqual(preparation['technical_gate']['state'], 'not_provided')
        resource = preparation['naturalistic_memory_evidence']
        self.assertEqual(resource, observer.initial(preparation['candidate_artifacts']))
        self.assertEqual(resource['observer_lifecycle'], 'not_started')
        self.assertIsNone(resource['measurement']['peak_rss_bytes'])
        self.assertIn('explicitly selected', (root / 'operator/RUN-SHEET.md').read_text())

    def test_final_capsule_mutations_are_rejected(self):
        def publication(value):
            return value['candidate_continuity_checks'][-1]

        mutations = {
            'missing_publication': lambda v: v['candidate_continuity_checks'].pop(),
            'altered_prefix': lambda v: v['candidate_continuity_checks'][0].update(summary='changed'),
            'extra_publication': lambda v: v['candidate_continuity_checks'].append(copy.deepcopy(publication(v))),
            'wrong_boundary': lambda v: publication(v).update(boundary='other_publication'),
            'wrong_check': lambda v: publication(v).update(name='arbitrary_success'),
            'failed_publication': lambda v: publication(v).update(status='failed'),
            'blocked_publication': lambda v: publication(v).update(status='environment_blocked'),
            'wrong_expected_candidate': lambda v: publication(v)['details'].update(expected_candidate_head='f' * 40),
            'changed_head': lambda v: publication(v)['details'].update(observed_candidate_head='f' * 40),
            'head_changed_but_passed': lambda v: publication(v)['details'].update(head_unchanged=False),
            'dirty_count': lambda v: publication(v)['details'].update(dirty_entry_count=1),
            'dirty_entries': lambda v: publication(v)['details'].update(dirty_entries=['?? dirty.txt']),
            'numeric_boolean': lambda v: publication(v)['details'].update(head_unchanged=1),
            'boolean_count': lambda v: publication(v)['details'].update(dirty_entry_count=False),
            'extra_publication_detail': lambda v: publication(v)['details'].update(unexpected=True),
            'wrong_contract_kind': lambda v: v.update(kind='obsolete_gate_contract'),
            'old_v11_schema': lambda v: v['official_v11'].update(schema_version=1),
            'old_v11_workload': lambda v: v['official_v11'].update(
                workload_identity='historical-54-workload'),
            'missing_multi_work': lambda v: v['official_v11'].update(
                multi_work_continuity=None),
            'wrong_multi_work_scope': lambda v: v['official_v11'][
                'multi_work_continuity']['authority'].update(decision_work_id='wrong'),
            'wrong_target_counts': lambda v: v['official_v11'].update(
                required_by_target={'volicord': 18, 'small-python': 18, 'polyglot-medium': 18}),
            'missing_rehearsal': lambda v: v.pop('dogfood_rehearsal'),
            'unstarted_rehearsal': lambda v: v['dogfood_rehearsal'].update(status='not_run'),
            'rehearsal_execution': lambda v: v['dogfood_rehearsal'].update(execution=None),
            'rehearsal_inner': lambda v: v['dogfood_rehearsal']['result']['pipeline'].update(expected_inner_verdict='qualified'),
            'archive_hash': lambda v: v['evidence_archive'].update(sha256='f' * 64),
            'archive_size': lambda v: v['evidence_archive'].update(size_bytes=1),
            'archive_members': lambda v: v['evidence_archive'].update(member_count=1),
            'archive_candidate': lambda v: v['evidence_archive'].update(candidate_head='f' * 40),
            'archive_filename': lambda v: v['evidence_archive'].update(filename='other.tar.gz'),
            'archive_prerequisites': lambda v: v['evidence_archive'].update(prerequisites_passed=False),
            'archive_status': lambda v: v['evidence_archive'].update(status='pending'),
            'archive_verification': lambda v: v['evidence_archive'].update(verification_status='failed'),
            'final_artifact': lambda v: v.update(final_summary_sha256='f' * 64),
            'unrelated_field': lambda v: v['execution_environment']['platform'].update(release='changed'),
            'extra_field': lambda v: v.update(unexpected=True),
            'readiness_false': lambda v: v.update(phase_8_ready=False),
        }
        # Swap earlier entries only, leaving the required publication last.
        mutations['reordered_prefix'] = lambda v: v['candidate_continuity_checks'].__setitem__(
            slice(0, 2), list(reversed(v['candidate_continuity_checks'][:2])))
        for label, mutate in mutations.items():
            with self.subTest(label=label):
                changed = copy.deepcopy(self.capsule)
                mutate(changed)
                path = self.path.parent / 'mutated-capsule.json'
                path.write_bytes(policy.operations.encoded(changed))
                with self.assertRaises(ValueError):
                    policy.verify_technical(self.candidate, path, self.archive)
        with self.assertRaises(ValueError):
            policy.verify_technical('f' * 40, self.path, self.archive)
        tampered = self.archive.with_name('tampered.tar.gz')
        tampered.write_bytes(self.archive.read_bytes()[:100])
        with self.assertRaises((ValueError, OSError, EOFError)):
            policy.verify_technical(self.candidate, self.path, tampered)


class FileBoundaryTests(unittest.TestCase):
    def test_collector_proof_survives_copy_and_repairs_only_a_separate_package(self):
        import subprocess
        import campaign
        import result_lineage
        import review_operations as ops
        from review_operations_self_test import snapshot
        prefix = self.parent / self._testMethodName
        prefix.mkdir()
        candidate = campaign.load_evidence_set(self.root)['candidate_head']
        qroot = prefix / 'qualification'
        qualified = policy.qualify(self.root, self.evaluation, qroot, candidate=candidate, review_roots=[])
        published = result_lineage.publish(self.root, self.evaluation, [],
            qroot / 'qualification.json', output=prefix / 'published')
        copied = prefix / 'copied'
        shutil.copytree(published['lineage_root'], copied)
        with patch.object(subprocess, 'run', side_effect=AssertionError('copied verifier used Git')), \
             patch.object(subprocess, 'Popen', side_effect=AssertionError('copied verifier spawned a reader')), \
             patch.object(campaign, 'load_evidence_set', side_effect=AssertionError('original campaign read')):
            self.assertFalse(result_lineage.verify(copied)['external_staging_paths_used'])
        # Authored reproduction of the missing-artifact defect, with every outer
        # hash honestly resealed. A file hash alone must not waive the Git proof.
        index = json.loads((copied / 'index.json').read_bytes())
        proof_path = index.pop('collector_revision_proof')['path']
        (copied / proof_path).unlink()
        index['lineage_id'] = m.digest({k: v for k, v in index.items() if k != 'lineage_id'})
        (copied / 'index.json').chmod(0o600)
        (copied / 'index.json').write_bytes(ops.encoded(index))
        receipt = json.loads((copied / 'receipt.json').read_bytes())
        receipt.update(lineage_id=index['lineage_id'], index_sha256=ops.digest(ops.encoded(index)))
        receipt['artifacts'].pop(proof_path)
        (copied / 'receipt.json').chmod(0o600)
        (copied / 'receipt.json').write_bytes(ops.encoded(receipt))
        before = snapshot(copied)
        with self.assertRaisesRegex(ValueError, 'collector revision proof missing'):
            result_lineage.verify(copied)
        revised = prefix / 'revised'
        result_lineage.retain_collector_provenance(copied, revised)
        self.assertEqual(snapshot(copied), before)
        self.assertEqual((copied / 'qualification/qualification.json').read_bytes(),
                         (revised / 'qualification/qualification.json').read_bytes())
        with patch.object(subprocess, 'run', side_effect=AssertionError('revised copied verifier used Git')):
            self.assertEqual(result_lineage.verify(revised)['policy_verification'],
                'recorded_identity_not_current_equivalence')
        # Archival reading never supplies fresh current-policy authority.
        with patch.object(policy, 'identity', return_value={'revision': policy.REVISION, 'sha256': 'f' * 64}):
            with self.assertRaisesRegex(ValueError, 'policy/schema'):
                policy.validate_result(qualified)
            policy.validate_result(qualified, for_archive=True)
            result_lineage.verify(revised)

    def test_changed_projection_meaning_replays_from_unchanged_copied_raw_inputs(self):
        import answer_projection
        import campaign as c
        import campaign_self_test as support
        import result_lineage
        import review_operations as ops
        from review_operations_self_test import insufficient_draft, snapshot
        binary = Path(c.load_campaign(self.root)['candidate_binary'])
        with patch.object(harness, 'git_clean', return_value=True):
            root, raw, bundles = support.prepared_batch(self.parent, 'projection-policy-campaign', binary)
            # Authored alternate hash producer, not an old format/decoder or a
            # measured historical implementation. Actual raw returns stay exact.
            with patch.object(answer_projection, 'project', return_value={'authored_earlier_selection': True}):
                c.collect_batch(root, raw, exporter=support.batch_exporter(bundles),
                    documenter=support.documenter, snapshotter=support.snapshotter)
        original = snapshot(root)
        changed_producer = self.parent / 'later-projection-identity.py'
        changed_producer.write_text('# Authored different current projection identity\n')
        with patch.object(answer_projection, '__file__', str(changed_producer)):
            evaluated = c.evaluate_campaign(root, self.parent / 'projection-policy-evaluation')
            evaluation = Path(evaluated['evaluation'])
            target = self.parent / 'projection-policy-review'
            ops.prepare(root, target, reviewer_kind='agent', session_id='authored-policy-review',
                evaluation_path=evaluation, include_raw=True)
            preparation, _, _ = ops.load_package(target)
            c.write_json(target / 'draft.json', insufficient_draft(target))
            ops.record(target, target / 'draft.json')
            qualification = self.parent / 'projection-policy-qualification'
            policy.qualify(root, evaluation, qualification,
                candidate=c.load_campaign(root)['candidate_head'], review_roots=[target])
            published = result_lineage.publish(root, evaluation, [target],
                qualification / 'qualification.json', output=self.parent / 'projection-policy-lineage')
            copied = self.parent / 'projection-policy-independent-copy'
            shutil.copytree(published['lineage_root'], copied)
            with patch.object(c, 'load_evidence_set', side_effect=AssertionError('original campaign access')), \
                    patch.object(policy, 'qualify', side_effect=AssertionError('original qualification access')):
                self.assertFalse(result_lineage.verify(copied)['external_staging_paths_used'])
                inventory = copied / 'source/evidence-inventory.json'
                self.assertTrue(inventory.is_file())
                inventory.unlink()
                receipt = c.read_json(copied / 'receipt.json')
                del receipt['artifacts']['source/evidence-inventory.json']
                (copied / 'receipt.json').chmod(0o600)
                c.write_json(copied / 'receipt.json', receipt)
                with self.assertRaisesRegex(ValueError, 'copied source inventory'):
                    result_lineage.verify(copied)
        self.assertEqual(snapshot(root), original)

    def test_lineage_rechecks_source_inventory_before_publication(self):
        import campaign as c
        import result_lineage
        import review_operations as ops
        prefix = self.parent / self._testMethodName
        qualification = prefix / 'qualification'
        policy.qualify(self.root, self.evaluation, qualification,
            candidate=c.load_campaign(self.root)['candidate_head'], review_roots=[])
        inventory = self.root / 'evidence-inventory.json'
        original = inventory.read_bytes()
        original_mode = inventory.stat().st_mode & 0o777
        inventory.chmod(0o600)
        real_read = ops.bounded_read
        reads = 0
        def changed_at_final_read(path, *arguments, **options):
            nonlocal reads
            if path == inventory:
                reads += 1
                if reads == 2:
                    path.write_bytes(original + b'\n')
            return real_read(path, *arguments, **options)
        try:
            with patch.object(ops, 'bounded_read', side_effect=changed_at_final_read):
                with self.assertRaisesRegex(ValueError, 'result source changed'):
                    result_lineage.publish(self.root, self.evaluation, [],
                        qualification / 'qualification.json', output=prefix / 'lineage')
            self.assertFalse((prefix / 'lineage').exists())
        finally:
            inventory.write_bytes(original)
            inventory.chmod(original_mode)

    def test_authored_rehearsal_dimensions_record_qualify_and_replay_without_staging(self):
        import rehearsal
        import campaign
        import review_operations as ops
        import result_lineage
        from review_operations_self_test import snapshot
        original = snapshot(self.root)
        baseline = policy.qualify(self.root, self.evaluation, None,
            candidate=json.loads(self.evaluation.read_bytes())['candidate_head'], review_roots=[])
        # This shared negative campaign fixture has historical hard findings;
        # the coverage correction must neither clear nor replace those failures.
        self.assertTrue(baseline['machine_summary']['hard_findings'])
        for include_raw in (True, False):
            with self.subTest(include_raw=include_raw):
                prefix = self.parent / ('authored-observations-' + str(include_raw))
                target = prefix / 'review'
                ops.prepare(self.root, target, reviewer_kind='agent', session_id='authored-support-review',
                    evaluation_path=self.evaluation, include_raw=include_raw)
                path = rehearsal.author_review(target)
                prep, sha, _ = ops.load_package(target)
                draft = json.loads(path.read_bytes())
                a = next(a for a in draft['assessments'] if a['criterion_id'] == policy.COVERAGE_CRITERION)
                self.assertEqual([o['dimension'] for o in a['criterion_observations']],
                    prep['rubric']['criterion_observations']['interaction_coverage_adequacy'])
                observed = {o['dimension'] for o in a['criterion_observations'] if o['state'] == 'observed_support'}
                self.assertEqual(observed, {'planned_workload_intents', 'machine_diagnostic_facts'}
                    | ({'actual_projected_interactions'} if include_raw else set()))
                expected_surfaces = {'planned_workload_intents': {'task_selection'},
                    'machine_diagnostic_facts': {'interaction_diagnostics'},
                    'actual_projected_interactions': {'work_capture', 'resume_capture'}}
                used = set()
                for o in a['criterion_observations']:
                    self.assertTrue(o['reasoning'])
                    if o['state'] == 'unobserved':
                        self.assertEqual(o['evidence_indexes'], [])
                    else:
                        self.assertTrue(o['evidence_indexes'])
                        for n in o['evidence_indexes']:
                            ref = a['evidence'][n]
                            entry = prep['index']['evidence'][ref['evidence_id']]
                            self.assertIn(entry['surface'], expected_surfaces[o['dimension']])
                            self.assertIn(ref['locator'], entry['locators'])
                            self.assertEqual(ref['criterion_id'], policy.COVERAGE_CRITERION)
                            self.assertIn(ref['evidence_id'], a['inspected_evidence'])
                            used.add(n)
                self.assertEqual(used, set(range(len(a['evidence']))))
                if not include_raw:
                    diagnostics = next(e for e in prep['index']['evidence'].values()
                        if e['surface'] == 'interaction_diagnostics')
                    # Excluding review projections does not erase the separately
                    # observed machine facts or turn them into semantic review.
                    counts = json.loads((target / diagnostics['path']).read_bytes())['counts']
                    self.assertEqual(counts, json.loads(self.evaluation.read_bytes())['interaction_diagnostics']['counts'])
                self.assertEqual(a['assessment'], 'insufficient_evidence')
                self.assertIsNone(a['human_answer_trace'])
                self.assertTrue(all(other['assessment'] == 'not_reviewed'
                    for other in draft['assessments'] if other is not a))
                preflight = ops.validate(target, path)
                self.assertEqual(preflight['counts']['insufficient_evidence'], 1)
                self.assertIn(policy.COVERAGE_CRITERION,
                    preflight['completion_preflight']['targeted_escalations']['evidence_gap_criterion_ids'])
                ops.record(target, path)
                result = policy.qualify(self.root, self.evaluation, prefix / 'qualification',
                    candidate=prep['binding']['candidate_head'], review_roots=[target])
                self.assertIn(policy.COVERAGE_CRITERION, result['qualitative_review']['unresolved_criteria'])
                self.assertNotIn(policy.COVERAGE_CRITERION, result['qualitative_review']['human_escalations'])
                self.assertEqual(result['reader_acceptance']['state'], 'unresolved')
                self.assertEqual(result['technical_gate'], {'state': 'not_provided'})
                self.assertEqual(result['replacement_qualification'], baseline['replacement_qualification'])
                self.assertEqual(result['machine_summary']['hard_findings'], baseline['machine_summary']['hard_findings'])
                self.assertEqual(result['operator_approval'], {'state': 'not_provided'})
                self.assertFalse(result['replacement_pass_candidate'])
                self.assertFalse(result['phase_9_ready'])
                result_lineage.publish(self.root, self.evaluation, [target],
                    prefix / 'qualification/qualification.json', output=prefix / 'lineage')
                copied = prefix / 'copied'
                shutil.copytree(prefix / 'lineage', copied)
                # Both Campaign (including evaluation) and original publication roots
                # are physically absent under their bound names during copied replay.
                roots = [self.root, target, prefix / 'qualification', prefix / 'lineage']
                moved = []
                try:
                    for root in roots:
                        hidden = root.with_name(root.name + '-unavailable')
                        root.rename(hidden); moved.append((root, hidden))
                    verified = result_lineage.verify(copied)
                    self.assertEqual(verified['state'], 'verified')
                    self.assertFalse(verified['external_staging_paths_used'])
                    index = json.loads((copied / 'index.json').read_bytes())
                    recorded = json.loads((copied / index['qualitative_reviews'][0]['root'] / 'recorded/review.json').read_bytes())
                    self.assertEqual(next(o for o in recorded['assessments']
                        if o['criterion_id'] == policy.COVERAGE_CRITERION), a)
                    forged = json.loads((copied / 'qualification/qualification.json').read_bytes())
                    forged['qualitative_review']['unresolved_criteria'].remove(policy.COVERAGE_CRITERION)
                    forged['qualitative_review']['resolved_criteria'].append(policy.COVERAGE_CRITERION)
                    forged['qualitative_review']['resolved_criteria'].sort()
                    rehash_lineage_qualification(copied, forged)
                    with self.assertRaises(ValueError):
                        result_lineage.verify(copied)
                finally:
                    for root, hidden in reversed(moved):
                        hidden.rename(root)
                print(json.dumps({'authored_review': {'include_raw': include_raw,
                    'review_run_id': prep['reviewer']['run_id'], 'qualification_run_id': result['run_id'],
                    'copied_lineage_id': verified['lineage_id'], 'replacement_qualification': result['replacement_qualification']}}))
        self.assertEqual(snapshot(self.root), original)

    def test_authored_rehearsal_record_rejects_incomplete_or_forged_dimensions(self):
        import rehearsal
        import review_operations as ops
        target = self.parent / self._testMethodName
        ops.prepare(self.root, target, reviewer_kind='agent', session_id='authored-support-review',
            evaluation_path=self.evaluation, include_raw=True)
        path = rehearsal.author_review(target)
        original = json.loads(path.read_bytes())
        for mutation, message in (
            ('missing', 'semantic dimensions'), ('duplicated', 'dimension observation'),
            ('reordered', 'dimension observation'), ('wrong_scope', 'dimension observation'),
            ('wrong_criterion_reference', 'criterion-specific relevance'),
            ('invalid_index', 'indexes must resolve'), ('unobserved_reference', 'unobserved dimension'),
            ('observed_without_reference', 'observed dimension requires'),
            ('false_satisfaction', 'every required dimension'), ('fabricated_human', 'human answer trace')):
            value = copy.deepcopy(original)
            a = next(a for a in value['assessments'] if a['criterion_id'] == policy.COVERAGE_CRITERION)
            observations = a['criterion_observations']
            if mutation == 'missing': observations.pop()
            elif mutation == 'duplicated': observations[-1] = copy.deepcopy(observations[0])
            elif mutation == 'reordered': observations.reverse()
            elif mutation == 'wrong_scope': observations[0]['dimension'] = 'concrete_behavior'
            elif mutation == 'wrong_criterion_reference': a['evidence'][0]['criterion_id'] = 'journey-volicord/viewer_snapshot/code_behavior'
            elif mutation == 'invalid_index': observations[0]['evidence_indexes'] = [len(a['evidence'])]
            elif mutation == 'unobserved_reference': observations[-1]['evidence_indexes'] = [0]
            elif mutation == 'observed_without_reference': observations[0]['evidence_indexes'] = []
            elif mutation == 'fabricated_human': a['human_answer_trace'] = [{'prompt': 'Invented prompt', 'answer': 'Invented experience'}]
            else:
                a['assessment'] = 'satisfied'
                a['counterevidence']['state'] = 'none_found'
            path.write_bytes(ops.encoded(value))
            with self.subTest(mutation=mutation):
                for consumer in (ops.validate, ops.record):
                    with self.assertRaisesRegex(ValueError, message):
                        consumer(target, path)
                self.assertFalse((target / 'recorded').exists())
        path.write_bytes(ops.encoded(original))
        ops.record(target, path)

    def test_one_work_locale_partial_human_mapping_survives_copied_lineage(self):
        import campaign
        import human_review
        import review_operations as ops
        import result_lineage
        from viewer_observation_self_test import context_directory
        prefix = self.parent / self._testMethodName; prefix.mkdir()
        manifest = campaign.load_evidence_set(self.root)
        work = next(w['work_item_id'] for w in manifest['work_evidence'] if w['work_slot_id'] == 'journey-volicord-work-b')
        context = context_directory(prefix, 'work-b-ko', manifest, 'ko')
        path = context / 'display-context.json'; display = json.loads(path.read_bytes())
        display['context'].update(view={'view':'work','work':work}, selected_work=work)
        display['url'] = 'http://127.0.0.1:3219/?view=work&work=' + work + '&locale=ko&language=ko'
        path.write_bytes(ops.encoded(display))
        answer = '  문제 설명을 이해할 수 없습니다.\n동작 변경은 확인했습니다.\n현재 상태도 구분하기 어렵습니다.  '
        observed = prefix / 'observation'; prompts = []
        human_review.capture_viewer_observations(self.root, observed, context_paths=[context],
            locales=('ko',), block_ids=('work',), input_fn=iter([' 01 ',answer]).__next__, output_fn=prompts.append)
        self.assertEqual(len(prompts), 2)
        self.assertNotIn('keyboard', prompts[-1])
        value = json.loads((observed/'observations.json').read_bytes())
        self.assertEqual(value['scope']['selection'], {'en':[], 'ko':['work']})
        self.assertEqual(value['observations'][0]['response']['observation'], answer)
        self.assertEqual(json.loads((observed/'receipt.json').read_bytes())['answer_trace'][0]['turns'][0]['answer'], ' 01 ')
        with self.assertRaisesRegex(ValueError, 'captured English'):
            human_review.capture_viewer_observations(self.root, prefix/'bad-reference', context_paths=[context],
                locales=('ko',), block_ids=('work',), input_fn=iter(['1','SAME AS ENGLISH']).__next__, output_fn=lambda _:None)
        target = prefix / 'review'
        ops.prepare(self.root, target, reviewer_kind='human', human_observations=observed, evaluation_path=self.evaluation)
        prep, sha, _ = ops.load_package(target)
        specs = review.criterion_specs(prep['index'], prep['rubric'])
        identity = 'journey-volicord-live-ko'
        def mapping(name, state):
            n = next(i+1 for i,s in enumerate(specs) if s['group']=='live_viewer' and s['locale']=='ko' and s['name']==name)
            dims = dimensions(prep['rubric']['criterion_observations'].get(name, []), 'insufficient_evidence')
            return {'criterion_number':n, 'observation_evidence_id':identity, 'assessment':state,
                'reasoning':'Authored Korean experience explicitly reports only this bounded failure.',
                'uncertainty':'not_reported', 'criterion_observations':dims,
                'counterevidence':{'state':'not_reported','reasoning':'No counterevidence reported.','evidence':[]},
                'dimension_answer_quotes':{}}
        meaning = mapping('work_meaning_comprehension', 'insufficient_evidence')
        meaning['criterion_observations'][0].update(state='observed_failure', evidence_indexes=[0])
        meaning['dimension_answer_quotes']={'actual_problem':'문제 설명을 이해할 수 없습니다.'}
        file = prefix/'mapping.json';file.write_bytes(ops.encoded([meaning]))
        # Drift after semantic validation must not publish the stale mapping or overwrite progress.
        validate = review.validate_value
        for changed_path, expected in ((file, 'mapping changed'),
                (target/'draft.json', 'draft changed'), (target/'package.json', 'preparation changed')):
            original = changed_path.read_bytes()
            prior_draft = (target/'draft.json').read_bytes()
            def change_after_validation(*args):
                result = validate(*args)
                changed_path.chmod(0o600)
                changed_path.write_bytes(original + b' ')
                return result
            try:
                with patch.object(review, 'validate_value', side_effect=change_after_validation):
                    with self.assertRaisesRegex(ValueError, expected):
                        human_review.apply_observation_assessments(target,file)
                self.assertEqual((target/'draft.json').read_bytes(),
                    prior_draft + b' ' if changed_path.name == 'draft.json' else prior_draft)
                self.assertFalse((target/'recorded').exists())
            finally:
                changed_path.write_bytes(original)
        human_review.apply_observation_assessments(target,file)
        previous = json.loads((target/'draft.json').read_bytes())
        for mutate in (
            lambda a:a.update(dimension_answer_quotes={'actual_problem':'Invented human response.'}),
            lambda a:a.update(dimension_answer_quotes={}),
            lambda a:a.update(criterion_number=next(i+1 for i,s in enumerate(specs)
                if s['name']=='work_meaning_comprehension' and s['locale']=='en')),
        ):
            # Use a second unreviewed claim to prove rejection leaves prior progress intact.
            bad = mapping('work_state_and_next_action_comprehension','violated')
            bad['criterion_observations'][0].update(state='observed_failure',evidence_indexes=[0])
            bad['dimension_answer_quotes']={'completed_current_remaining_work':'현재 상태도 구분하기 어렵습니다.'}
            mutate(bad);file.write_bytes(ops.encoded([bad]))
            with self.assertRaises(ValueError): human_review.apply_observation_assessments(target,file)
            self.assertEqual(json.loads((target/'draft.json').read_bytes()), previous)
        state = mapping('work_state_and_next_action_comprehension','violated')
        state['criterion_observations'][0].update(state='observed_failure',evidence_indexes=[0])
        state['dimension_answer_quotes']={'completed_current_remaining_work':'현재 상태도 구분하기 어렵습니다.'}
        file.write_bytes(ops.encoded([state]));human_review.apply_observation_assessments(target,file)
        draft = json.loads((target/'draft.json').read_bytes())
        self.assertEqual(draft['assessments'][meaning['criterion_number']-1], previous['assessments'][meaning['criterion_number']-1])
        self.assertFalse((target/'recorded').exists())
        self.assertTrue(draft['assessments'][meaning['criterion_number']-1]['evidence'])
        ops.record(target,target/'draft.json')
        result = policy.qualify(self.root,self.evaluation,prefix/'qualification',candidate=manifest['candidate_head'],review_roots=[target])
        self.assertFalse(result['phase_9_ready'])
        self.assertIn(specs[meaning['criterion_number']-1]['criterion_id'],result['qualitative_review']['unresolved_criteria'])
        self.assertIn('journey-volicord/live_viewer/en/work_meaning_comprehension',result['qualitative_review']['not_observed_criteria'])
        published=result_lineage.publish(self.root,self.evaluation,[target],prefix/'qualification/qualification.json',output=prefix/'lineage')
        copied=prefix/'copied';shutil.copytree(published['lineage_root'],copied)
        with patch.object(campaign,'load_evidence_set',side_effect=AssertionError('original campaign read')):
            result_lineage.verify(copied)
        index=json.loads((copied/'index.json').read_bytes());copied_review=copied/index['qualitative_reviews'][0]['root']
        path=copied_review/'recorded/review.json';retained=json.loads(path.read_bytes())
        retained['assessments'][meaning['criterion_number']-1]['human_answer_trace'][-1]['answer']='Invented experience.'
        path.chmod(0o600);path.write_bytes(ops.encoded(retained))
        path=copied_review/'recorded/receipt.json';receipt=json.loads(path.read_bytes())
        receipt['review_sha256']=ops.digest(ops.encoded(retained));path.chmod(0o600);path.write_bytes(ops.encoded(receipt))
        path=copied/'receipt.json';receipt=json.loads(path.read_bytes())
        receipt['artifacts']={name:result_lineage._binding((copied/name).read_bytes()) for name in receipt['artifacts']}
        path.chmod(0o600);path.write_bytes(ops.encoded(receipt))
        with self.assertRaisesRegex(ValueError,'answer trace'): result_lineage.verify(copied)

    def test_qualification_and_lineage_reject_valid_but_changed_review_bytes(self):
        import review_operations as ops
        import result_lineage
        from review_operations_self_test import insufficient_draft
        target = self.parent / 'publication-drift-review'
        ops.prepare(self.root, target, reviewer_kind='agent', session_id='publication-drift-review',
            evaluation_path=self.evaluation)
        insufficient_draft(target); ops.record(target, target / 'draft.json')
        path = target / 'package.json'; original = path.read_bytes()
        def drift():
            path.chmod(0o600); path.write_bytes(original + b' ')
        combine = policy.combine
        def mutate_combine(*args, **kwargs):
            result = combine(*args, **kwargs); drift(); return result
        output = self.parent / 'drift-qualification'
        candidate = ops.load_package(target)[0]['binding']['candidate_head']
        with patch.object(policy, 'combine', side_effect=mutate_combine), self.assertRaisesRegex(ValueError, 'changed during qualification'):
            policy.qualify(self.root, self.evaluation, output, candidate=candidate, review_roots=[target])
        self.assertFalse(output.exists())
        path.write_bytes(original)
        policy.qualify(self.root, self.evaluation, output, candidate=candidate, review_roots=[target])
        bound = result_lineage._binding
        def mutate_binding(data):
            result = bound(data); drift(); return result
        destination = self.parent / 'drift-lineage'
        with patch.object(result_lineage, '_binding', side_effect=mutate_binding), self.assertRaisesRegex(ValueError, 'changed during lineage'):
            result_lineage.publish(self.root, self.evaluation, [target], output / 'qualification.json', output=destination)
        self.assertFalse(destination.exists())

    def test_partial_dimensions_reach_record_qualification_and_copied_lineage(self):
        import campaign
        import review_operations as ops
        import result_lineage
        from review_operations_self_test import snapshot
        original = snapshot(self.root)
        cid = 'journey-volicord/viewer_snapshot/code_behavior'
        for state in ('violated', 'insufficient_evidence', 'satisfied'):
            prefix = self.parent / ('partial-' + state); prefix.mkdir()
            target = prefix / 'review'
            ops.prepare(self.root, target, reviewer_kind='agent', session_id='partial-review-' + state,
                evaluation_path=self.evaluation)
            prep, sha, _ = ops.load_package(target)
            draft = review.template(prep, sha)
            a = next(a for a in draft['assessments'] if a['criterion_id'] == cid)
            readers = [(eid, e) for eid,e in prep['index']['evidence'].items()
                if e['surface'] == 'viewer_snapshot' and review.evidence_applies(e, 'journey-volicord')]
            # A concrete failure can be observed in one language. A positive
            # whole-reader claim needs every actually selected language.
            selected = readers if state == 'satisfied' else readers[:1]
            eid, entry = selected[0]
            inspected = [identity for identity, _ in selected]
            a.update(assessment=state, reasoning='Authored inspection of concrete behavior only.',
                uncertainty='Other dimensions remain unobserved in this authored partial control.',
                inspected_evidence=inspected, evidence=[{'evidence_id': identity, 'locator': {'kind': 'line', 'value': 1},
                    'criterion_id': cid, 'relevance': 'This selected-language retained Viewer body was inspected for the authored behavior.'}
                    for identity, _ in selected],
                counterevidence={'state': 'cited', 'reasoning': 'Contradictory details remain visible for review.',
                    'evidence': [{'evidence_id': eid, 'locator': {'kind': 'line', 'value': 1}, 'criterion_id': cid,
                        'relevance': 'Authored contrary detail in the same retained body.'}]},
                criterion_observations=dimensions(prep['rubric']['criterion_observations']['code_behavior'], state))
            if state != 'satisfied':
                for item in a['criterion_observations']:
                    item.update(state='unobserved', evidence_indexes=[])
                a['criterion_observations'][1].update(state='observed_failure', evidence_indexes=[0])
            draft['observation_scope']['inspected_evidence'] = inspected
            if state == 'satisfied':
                incomplete = copy.deepcopy(draft)
                partial = next(x for x in incomplete['assessments'] if x['criterion_id'] == cid)
                partial['inspected_evidence'] = [eid]
                partial['evidence'] = partial['evidence'][:1]
                incomplete['observation_scope']['inspected_evidence'] = [eid]
                with self.assertRaisesRegex(ValueError, 'every selected reading language'):
                    review.validate_value(prep, sha, incomplete)
            changed = copy.deepcopy(draft)
            next(a for a in changed['assessments'] if a['criterion_id'] == cid)['evidence'][0]['locator']['value'] = '/invalid'
            with self.assertRaisesRegex(ValueError, 'locator'):
                review.validate_value(prep, sha, changed)
            (target / 'draft.json').write_bytes(ops.encoded(draft))
            preflight = ops.validate(target, target / 'draft.json')
            self.assertEqual(preflight['counts'][state], 1)
            ops.record(target, target / 'draft.json')
            ops.package_review(target, prefix / 'review.tar.gz')
            result = policy.qualify(self.root, self.evaluation, prefix / 'qualification',
                candidate=prep['binding']['candidate_head'], review_roots=[target])
            key = {'violated': 'violated_criteria', 'insufficient_evidence': 'unresolved_criteria',
                'satisfied': 'resolved_criteria'}[state]
            self.assertIn(cid, result['qualitative_review'][key])
            self.assertNotEqual(result['replacement_qualification'], 'qualified')
            published = result_lineage.publish(self.root, self.evaluation, [target],
                prefix / 'qualification/qualification.json', output=prefix / 'lineage')
            copied = prefix / 'copied'; shutil.copytree(published['lineage_root'], copied)
            with patch.object(campaign, 'load_evidence_set', side_effect=AssertionError('original campaign read')):
                result_lineage.verify(copied)
            index = json.loads((copied / 'index.json').read_bytes())
            copied_review = copied / index['qualitative_reviews'][0]['root']
            retained = json.loads((copied_review / 'recorded/review.json').read_bytes())
            self.assertEqual(next(a for a in retained['assessments'] if a['criterion_id'] == cid), a)
            if state == 'violated':
                # Rehash outer publication and recorded review wrappers. Structural
                # semantics still reject a violation with no observed failure.
                finding = next(a for a in retained['assessments'] if a['criterion_id'] == cid)
                finding['criterion_observations'][1]['state'] = 'observed_support'
                path = copied_review / 'recorded/review.json'; path.chmod(0o600); path.write_bytes(ops.encoded(retained))
                path = copied_review / 'recorded/receipt.json'; receipt = json.loads(path.read_bytes())
                receipt['review_sha256'] = ops.digest(ops.encoded(retained))
                path.chmod(0o600); path.write_bytes(ops.encoded(receipt))
                path = copied / 'receipt.json'; receipt = json.loads(path.read_bytes())
                receipt['artifacts'] = {name: result_lineage._binding((copied / name).read_bytes()) for name in receipt['artifacts']}
                path.chmod(0o600); path.write_bytes(ops.encoded(receipt))
                with self.assertRaisesRegex(ValueError, 'observed failure'):
                    result_lineage.verify(copied)
        self.assertEqual(snapshot(self.root), original)

    def test_retained_retry_and_source_evidence_reach_independent_review_and_copied_qualification(self):
        import campaign
        import campaign_self_test as support
        import review_operations as ops
        import review_captures
        import result_lineage
        from review_operations_self_test import append_reviewable_execution, rollout_bytes, insufficient_draft, snapshot
        prefix = self.parent / self._testMethodName; prefix.mkdir()
        binary = prefix / 'bin/volicord'; support.write_fake_binary(binary)
        with patch.object(harness, 'git_clean', return_value=True):
            root, raw, bundles = support.prepared_batch(prefix, 'authored', binary)
            # These inputs are newly authored, before any collection/publication.
            events = [json.loads(line) for line in raw[0].read_text().splitlines()]
            raw[0].write_bytes(rollout_bytes(append_reviewable_execution(events)))
            campaign.collect_batch(root, raw, exporter=support.batch_exporter(bundles),
                documenter=support.documenter, snapshotter=support.snapshotter)
        original = snapshot(root)
        evaluation_result = campaign.evaluate_campaign(root)
        evaluation_path = root / evaluation_result['evaluation']
        target = prefix / 'review'
        ops.prepare(root, target, reviewer_kind='agent', session_id='independent-evidence-review',
            include_raw=True, evaluation_path=evaluation_path)
        prep, sha, _ = ops.load_package(target)
        specs = review.criterion_specs(prep['index'], prep['rubric'])
        cid = 'journey-volicord-work-a/interaction/source_grounding'
        number = next(i + 1 for i,s in enumerate(specs) if s['criterion_id'] == cid)
        brief = ops.inspect_agent_criterion(target, number)
        self.assertEqual(brief['review_authority'], 'independent_semantic_review')
        self.assertTrue(all(e['inspection_state'] == 'available_not_inspected' for e in brief['evidence']))
        identity = 'journey-volicord-work-a-start'
        entry = prep['index']['evidence'][identity]
        captured = review_captures.validate((target / entry['path']).read_bytes())
        facts = [r for r in captured['records'] if r['semantic_role'] == 'execution_fact'
            and (r['raw_call_id'] or '').startswith('review-control-')]
        self.assertEqual([r['exit_code'] for r in facts], [1, 0, 0])
        self.assertIn('invariant changed', facts[0]['output']['value'])
        self.assertIn('authored_fixture', facts[2]['output']['value'])
        source_entry = prep['index']['evidence']['journey-volicord-sources']
        sources = json.loads((target / source_entry['path']).read_bytes())
        self.assertTrue(sources['sources'])
        self.assertTrue(any(loc['value'].endswith('/detail/value/locator')
            for loc in source_entry['locators']))
        draft = insufficient_draft(target)
        judgment = next(a for a in draft['assessments'] if a['criterion_id'] == cid)
        evidence_ids = [identity, 'journey-volicord-sources']
        judgment.update(assessment='satisfied', inspected_evidence=evidence_ids,
            reasoning='Authored reviewer compared available Source rows with the actual retained inspection and retry.',
            uncertainty='Authored structural support only; no historical campaign or human experience is established.',
            criterion_observations=prep['rubric']['criterion_observations'].get('source_grounding', []),
            counterevidence={'state': 'none_found', 'reasoning': 'No contrary source grounding in this bounded authored control.', 'evidence': []},
            evidence=[{'evidence_id': eid, 'locator': next(loc for loc in prep['index']['evidence'][eid]['locators']
                if loc['value'].endswith('/output/value'))
                    if eid == identity else next(loc for loc in source_entry['locators'] if loc['value'].endswith('/detail/value/locator')),
                'criterion_id': cid, 'relevance': 'Actual retained inspection and Source detail support this exact criterion.'}
                for eid in evidence_ids])
        draft['observation_scope']['inspected_evidence'] = sorted({eid for a in draft['assessments'] for eid in a['inspected_evidence']})
        (target / 'draft.json').write_bytes(ops.encoded(draft))
        ops.record(target, target / 'draft.json')
        archive = prefix / 'review.tar.gz'; ops.package_review(target, archive)
        candidate = campaign.load_evidence_set(root)['candidate_head']
        result = policy.qualify(root, evaluation_path, prefix / 'qualification', candidate=candidate, review_roots=[target])
        self.assertIn(cid, result['qualitative_review']['resolved_criteria'])
        self.assertEqual(result['replacement_qualification'], 'blocked', result['machine_summary'])
        self.assertTrue(result['machine_summary']['hard_findings'])
        self.assertIn(policy.COVERAGE_CRITERION, result['qualitative_review']['unresolved_criteria'])
        self.assertNotIn(policy.COVERAGE_CRITERION, result['qualitative_review']['human_escalations'])
        published = result_lineage.publish(root, evaluation_path, [target], prefix / 'qualification/qualification.json', output=prefix / 'lineage')
        copied = prefix / 'copied'; shutil.copytree(published['lineage_root'], copied)
        self.assertTrue(all((root / name).read_bytes() == data for name,data in original.items()))
        # Remove all original staging roots, then replay from copied contents only.
        shutil.rmtree(root); shutil.rmtree(target); shutil.rmtree(prefix / 'lineage')
        shutil.rmtree(prefix / 'qualification')
        with patch.object(campaign, 'load_evidence_set', side_effect=AssertionError('original staging accessed')):
            verified = result_lineage.verify(copied)
        self.assertFalse(verified['external_staging_paths_used'])

    def test_work_scoped_historical_absence_resolves_only_proven_targets_in_copied_lineage(self):
        import campaign
        import review_operations as ops
        import result_lineage
        from review_operations_self_test import insufficient_draft
        prefix = self.parent / self._testMethodName; prefix.mkdir()
        target = prefix / "agent"
        ops.prepare(self.root, target, reviewer_kind="agent", session_id="historical-no-decision-review", include_raw=True)
        prep, sha, _ = ops.load_package(target)
        draft = insufficient_draft(target)
        resolved = []
        for work in ("a", "c"):
            cid = f"journey-volicord-work-{work}/interaction/decision_comprehension_when_applicable"
            resolved.append(cid)
            a = next(a for a in draft["assessments"] if a["criterion_id"] == cid)
            identities = [f"journey-volicord-work-{work}-start", "journey-volicord-bundle"]
            a.update(assessment="not_applicable", criterion_observations=[], inspected_evidence=identities,
                applicability_reason={"code": "no_user_decision_in_scope", "reasoning": "Canonical Decision belongs explicitly to Work B; actual target Work scope required none."},
                evidence=[{"evidence_id": identity, "locator": prep["index"]["evidence"][identity]["locators"][0],
                    "criterion_id": cid, "relevance": "Actual Work identity and canonical Decision scope were inspected."} for identity in identities])
        draft["observation_scope"]["inspected_evidence"] = sorted({e for a in draft["assessments"] for e in a["inspected_evidence"]})
        (target / "draft.json").write_bytes(ops.encoded(draft)); ops.record(target, target / "draft.json")
        candidate = campaign.load_evidence_set(self.root)["candidate_head"]
        qualified = prefix / "qualification"
        result = policy.qualify(self.root, self.evaluation, qualified, candidate=candidate, review_roots=[target])
        self.assertTrue(set(resolved) <= set(result["qualitative_review"]["resolved_criteria"]))
        self.assertIn("journey-volicord-work-b/interaction/decision_comprehension_when_applicable",
            result["qualitative_review"]["unresolved_criteria"])
        published = result_lineage.publish(self.root, self.evaluation, [target], qualified / "qualification.json", output=prefix / "lineage")
        copied = prefix / "copied"; shutil.copytree(published["lineage_root"], copied)
        with patch.object(campaign, "load_evidence_set", side_effect=AssertionError("original Campaign access")):
            verified = result_lineage.verify(copied)
        self.assertFalse(verified["external_staging_paths_used"])

    @classmethod
    def setUpClass(cls):
        from review_operations_self_test import WorkflowTests
        WorkflowTests.setUpClass.__func__(cls)

    @classmethod
    def tearDownClass(cls):
        cls.temp.cleanup()

    def test_scoped_reader_declaration_survives_recording_and_copied_qualification(self):
        import campaign
        import human_review
        import review_operations as ops
        import result_lineage

        prefix = self.parent / self._testMethodName
        prefix.mkdir()
        target = prefix / "review"
        prepared = ops.prepare(self.root, target, reviewer_kind="human", evaluation_path=self.evaluation)
        prep, sha, _ = ops.load_package(target)
        snapshots = {locale: target / entry["path"] for locale, entry in prepared["reader_deliveries"].items()}
        response = prefix / "reader.txt"
        response.write_text("한국어로 확인한 화면을 수락합니다.\n", encoding="utf-8")
        draft = target / "draft.json"
        original = draft.read_bytes()
        changed_snapshot = prefix / "different.html"
        changed_snapshot.write_bytes(snapshots["ko"].read_bytes() + b" ")
        for path in (snapshots["en"], changed_snapshot):
            with self.assertRaisesRegex(ValueError, "does not match the verified campaign delivery"):
                human_review.declare_reader_acceptance(target, "ko", path, "passed", response)
        read = ops.bounded_read
        response_reads = iter([response.read_bytes()])
        def remove_before_confirmation(path, *args):
            return next(response_reads, b"") if path == response else read(path, *args)
        with patch.object(ops, "bounded_read", side_effect=remove_before_confirmation):
            with self.assertRaisesRegex(ValueError, "inputs changed during declaration"):
                human_review.declare_reader_acceptance(target, "ko", snapshots["ko"], "passed", response)
        self.assertEqual(draft.read_bytes(), original)

        command = [sys.executable, "-B", str(Path(campaign.__file__)), "declare-reader-acceptance",
            "--review-root", str(target), "--locale", "ko", "--snapshot", str(snapshots["ko"]),
            "--result", "passed", "--response", str(response)]
        attempted = subprocess.run(command, check=True, capture_output=True, text=True)
        self.assertEqual(json.loads(attempted.stdout)["state"], "draft_updated")
        declared = json.loads(draft.read_bytes())
        self.assertEqual(declared["reader_acceptance"]["ko"]["statement"], response.read_text(encoding="utf-8"))
        with self.assertRaisesRegex(ValueError, "select an exact criterion"):
            human_review.converse_one(target, input_fn=lambda: self.fail("unexpected follow-up question"))
        forged = copy.deepcopy(declared)
        forged["reader_acceptance"]["ko"]["delivery_sha256"] = "f" * 64
        with self.assertRaisesRegex(ValueError, "lacks the verified delivery"):
            review.validate_value(prep, sha, forged)
        with self.assertRaisesRegex(ValueError, "already exists"):
            human_review.declare_reader_acceptance(target, "ko", snapshots["ko"], "failed", response)
        ops.record(target, draft)
        with self.assertRaisesRegex(ValueError, "unrecorded human preparation"):
            human_review.declare_reader_acceptance(target, "en", snapshots["en"], "passed", response)
        response.unlink()
        result = policy.qualify(self.root, self.evaluation, prefix / "qualification",
            candidate=prep["binding"]["candidate_head"], review_roots=[target])
        self.assertEqual(result["reader_acceptance"], policy.reader_acceptance_state(
            {"en": "not_observed", "ko": "not_observed"}, ["ko"]))
        self.assertIn(policy.MULTI_WORK_CRITERION, result["qualitative_review"]["not_observed_criteria"])
        self.assertEqual(result["naturalistic_evidence"]["multi_work_viewer_comprehension"]["state"], "unresolved")
        qualified = prefix / "qualification/qualification.json"
        lineage = prefix / "lineage"
        result_lineage.publish(self.root, self.evaluation, [target], qualified, output=lineage)
        target.rename(prefix / "detached-review")
        with patch.object(campaign, "load_evidence_set", side_effect=AssertionError("original Campaign access")):
            result_lineage.verify(lineage)
        changed = copy.deepcopy(result)
        changed["reader_acceptance"] = policy.reader_acceptance_state(
            {"en": "not_observed", "ko": "not_observed"}, [])
        rehash_lineage_qualification(lineage, changed)
        with self.assertRaisesRegex(ValueError, "contradicts evaluation and recorded reviews"):
            result_lineage.verify(lineage)

    def test_live_reader_declaration_rechecks_delivery_and_replays_without_server(self):
        from html import escape
        from urllib.parse import parse_qs, urlsplit
        import campaign
        import human_review
        import viewer_observation as live
        import review_operations as ops
        import result_lineage
        from viewer_observation_self_test import display_fixture

        manifest = campaign.load_evidence_set(self.root)
        project = manifest["journeys"]["journey-volicord"]["project_id"]
        final = next(row for row in manifest["journey_final_evidence"] if row["journey_id"] == "journey-volicord")
        bundle = harness.load_canonical_bundle(self.root / final["artifact_inventory"]["canonical_bundle"]["file"])
        revision = bundle.one("projects", id=project)["revision"]
        volicord_url = f"http://127.0.0.1:4321/?view=overview&project={project}&locale=ko&language=ko"
        view_context = display_fixture(manifest, "ko")["context"]

        def authored_render(url):
            query = parse_qs(urlsplit(url).query)
            view = {key: query[key][0] for key in ("view", "work") if key in query}
            if view == {"view": "work"}:
                view.update(page="0", q="", sort="recent")
            context = {**view_context, "view": view, "selected_work": view.get("work")}
            return (f'<html lang="ko"><meta name="volicord-observation" content="{escape(json.dumps(context), quote=True)}">'
                f'<body data-viewer-mode="live" data-project-id="{project}" data-requested-language="ko">'
                f'<span data-project-revision>{revision}</span></body></html>').encode()

        prefix = self.parent / self._testMethodName
        prefix.mkdir()
        target = prefix / "review"
        statement = prefix / "statement.txt"
        statement.write_text("한국어 라이브 Viewer 화면을 확인했고 문제는 없었습니다.", encoding="utf-8")
        with patch.object(live, "get_live_page", side_effect=authored_render), patch.object(live.resource_observer, "sample"):
            result = ops.prepare(self.root, target, reviewer_kind="human", evaluation_path=self.evaluation,
                live_reader_urls=[volicord_url])
            self.assertEqual(set(result["live_reader_deliveries"]), {"ko"})
            draft = target / "draft.json"
            before = draft.read_bytes()
            with self.assertRaisesRegex(ValueError, "URL differs"):
                human_review.declare_reader_acceptance(target, "ko", None, "passed", statement,
                    live_url=volicord_url.replace(":4321", ":4312"))
            with patch.dict(view_context, {"canonical_read_fingerprint": "e" * 64}):
                with self.assertRaisesRegex(ValueError, "changed since preparation"):
                    human_review.declare_reader_acceptance(target, "ko", None, "passed", statement,
                        live_url=volicord_url)
            with patch.object(live, "get_live_page", side_effect=TimeoutError("read interrupted")):
                with self.assertRaises(TimeoutError):
                    human_review.declare_reader_acceptance(target, "ko", None, "passed", statement,
                        live_url=volicord_url)
            self.assertEqual(draft.read_bytes(), before)
            human_review.declare_reader_acceptance(target, "ko", None, "passed", statement, live_url=volicord_url)
        ops.record(target, draft)
        qualification = prefix / "qualification"
        with patch.object(live, "get_live_page", side_effect=AssertionError("qualification accessed live Viewer")):
            result = policy.qualify(self.root, self.evaluation, qualification,
                candidate=manifest["candidate_head"], review_roots=[target])
            self.assertEqual(result["reader_acceptance"]["locales"], {"en": "not_observed", "ko": "passed"})
            self.assertIn(policy.MULTI_WORK_CRITERION, result["qualitative_review"]["not_observed_criteria"])
            copied = prefix / "lineage"
            result_lineage.publish(self.root, self.evaluation, [target],
                qualification / "qualification.json", output=copied)
            target.rename(prefix / "detached-review")
            self.assertFalse(result_lineage.verify(copied)["external_staging_paths_used"])

    def test_changed_surface_answers_survive_recorded_package_qualification_and_copied_lineage(self):
        import campaign
        import human_review
        import human_observation_plan as plan
        import review_operations as ops
        import result_lineage
        from viewer_observation_self_test import prepared_context_directories
        manifest = campaign.load_evidence_set(self.root)
        prefix = self.parent / self._testMethodName
        prefix.mkdir()
        contexts = prepared_context_directories(prefix, "context-", manifest, campaign_root=self.root)
        inventory = json.loads(plan.FIXTURE.read_bytes())
        changed = plan.git("diff", "--name-only", inventory["diagnostic_candidate"], manifest["candidate_head"]).splitlines()
        value = plan.plan(manifest["candidate_head"],
            {name: v["sha256"] for name,v in manifest["candidate_artifacts"].items()}, changed, inventory)
        value["inputs"] = {str(p.relative_to(plan.ROOT)): plan.digest(p)
            for p in (Path(plan.__file__), plan.FIXTURE, plan.ROOT / "rebuild/docs/design/qualitative-review.md")}
        plan_file = prefix / "plan.json"; plan_file.write_bytes(ops.encoded(value))
        observations = prefix / "observations"
        answer = ("Authored support fixture only: Work state/next action and problem/effect, Project purpose, "
            "multiple Works, code behavior, architecture flow, diagram usefulness/readability, evidence/Analysis "
            "and hierarchy are difficult to understand. The displayed Decision is unclear. Color, keyboard, "
            "focus, narrow/zoom and input/paint also cause difficulty. No historical fidelity experience.")
        human_review.capture_viewer_observations(self.root, observations, context_paths=contexts,
            observation_plan=plan_file, input_fn=iter(["1", answer, "1", "SAME AS ENGLISH"]).__next__,
            output_fn=lambda _: None)
        target = prefix / "review"
        ops.prepare(self.root, target, reviewer_kind="human", human_observations=observations,
            evaluation_path=self.evaluation)
        prep, sha, _ = ops.load_package(target)
        specs = review.criterion_specs(prep["index"], prep["rubric"])
        mappings = [{"criterion_number": i + 1, "observation_evidence_id": "journey-volicord-live-" + spec["locale"],
            "assessment": "violated", "reasoning": "The exact authored answer reports difficulty with this experience.",
            "uncertainty": "not_reported", "criterion_observations": dimensions(prep["rubric"]["criterion_observations"].get(spec["name"], [])),
            "counterevidence": {"state": "not_reported", "reasoning": "No counterevidence was reported.", "evidence": []}}
            for i,spec in enumerate(specs) if spec["group"] == "live_viewer"]
        mapping = prefix / "mapping.json"; mapping.write_bytes(ops.encoded(mapping_quotes(target, mappings)))
        human_review.apply_observation_assessments(target, mapping)
        original = json.loads((target / "draft.json").read_bytes())
        for mutate in (lambda v:v["assessments"][mappings[0]["criterion_number"]-1].update(human_answer_trace=[]),
                       lambda v:v["reviewer"].update(run_id="0"*32),
                       lambda v:v["binding"].update(candidate_head="0"*40)):
            changed = copy.deepcopy(original); mutate(changed)
            with self.assertRaises(ValueError): review.validate_value(prep, sha, changed)
        ops.record(target, target / "draft.json")
        ops.recorded_files(target, prep, sha)
        archive = prefix / "review.tar.gz"; ops.package_review(target, archive)
        qualified = prefix / "qualification"
        result = policy.qualify(self.root, self.evaluation, qualified,
            candidate=manifest["candidate_head"], review_roots=[target])
        for spec in specs:
            if spec["group"] == "live_viewer":
                self.assertIn(spec["criterion_id"], result["qualitative_review"]["violated_criteria"])
            if spec["group"] == "viewer_snapshot" or spec["name"] == "decision_comprehension_when_applicable":
                self.assertIn(spec["criterion_id"], result["qualitative_review"]["unresolved_criteria"])
        self.assertEqual(result["replacement_qualification"], "blocked")
        published = result_lineage.publish(self.root, self.evaluation, [target],
            qualified / "qualification.json", output=prefix / "lineage")
        copied = prefix / "copied"; shutil.copytree(published["lineage_root"], copied)
        with patch.object(campaign, "load_evidence_set", side_effect=AssertionError("original Campaign access")):
            verified = result_lineage.verify(copied)
        self.assertFalse(verified["external_staging_paths_used"])

        # Refresh every wrapper hash after replacing the declared inventory as well
        # as both locale displays. Retained canonical/Work facts must still reject it.
        for subject, inventory_key, foreign in (("work", "work_ids", "a" * 32),
                ("decision", "decision_ids", "d" * 32)):
            tampered = prefix / ("foreign-" + subject); shutil.copytree(copied, tampered)
            lineage_index = json.loads((tampered / "index.json").read_bytes())
            review_root = tampered / lineage_index["qualitative_reviews"][0]["root"]
            preparation = json.loads((review_root / "preparation.json").read_bytes())
            for entry in preparation["index"]["evidence"].values():
                if entry["surface"] != "live_viewer_observation": continue
                path = review_root / entry["path"]
                observed = json.loads(path.read_bytes())
                ids = observed["scope"]["subjects"][inventory_key]
                old = ids[0]; self.assertNotIn(foreign, ids)
                observed["scope"]["subjects"][inventory_key] = sorted([foreign, *ids[1:]])
                for capture in observed["contexts"]:
                    context = capture["context"]
                    if context["selected_" + subject] == old:
                        context["selected_" + subject] = foreign
                        context["view"][subject] = foreign
                        capture["url"] = capture["url"].replace(old, foreign)
                body = ops.encoded(observed); path.chmod(0o600); path.write_bytes(body)
                entry.update(bytes=len(body), sha256=ops.digest(body))
                entry["locators"], entry["line_count"] = ops.locators(body)
            preparation["package_id"] = m.digest({"binding": preparation["binding"],
                "index": preparation["index"], "unavailable_surfaces": preparation["unavailable_surfaces"]})
            body = ops.encoded(preparation)
            path = review_root / "preparation.json"; path.chmod(0o600); path.write_bytes(body)
            package = json.loads((review_root / "package.json").read_bytes())
            package.update(package_id=preparation["package_id"], preparation_sha256=ops.digest(body))
            package["artifacts"] = {name: result_lineage._binding((review_root / name).read_bytes()) for name in package["artifacts"]}
            path = review_root / "package.json"; path.chmod(0o600); path.write_bytes(ops.encoded(package))
            receipt = json.loads((tampered / "receipt.json").read_bytes())
            receipt["artifacts"] = {name: result_lineage._binding((tampered / name).read_bytes()) for name in receipt["artifacts"]}
            path = tampered / "receipt.json"; path.chmod(0o600); path.write_bytes(ops.encoded(receipt))
            with self.subTest(subject=subject), patch.object(campaign, "load_evidence_set",
                    side_effect=AssertionError("original Campaign access")), self.assertRaisesRegex(
                        ValueError, "campaign subject inventory differs from retained canonical/Work evidence"):
                result_lineage.verify(tampered)

    def test_project_without_decisions_records_unrelated_experience_and_evidence_backed_inapplicability(self):
        import campaign as c
        import campaign_self_test as support
        import review_operations as ops
        import human_review
        from review_operations_self_test import insufficient_draft
        from viewer_observation_self_test import prepared_context_directories
        prefix = self.parent / self._testMethodName; prefix.mkdir()
        cases = [(kind, label, ("research_or_no_question",) if (kind,label) == ("volicord","B") else values)
            for kind,label,values in support.FIXTURE_BEHAVIOR_CASES]
        binary = Path(c.load_campaign(self.root)["candidate_binary"])
        with patch.object(harness, "git_clean", return_value=True), patch.object(support, "FIXTURE_BEHAVIOR_CASES", cases):
            root, raw, bundles = support.prepared_batch(prefix, "no-decisions", binary)
            c.collect_batch(root, raw, exporter=support.batch_exporter(bundles),
                documenter=support.documenter, snapshotter=support.snapshotter)
            evaluated = c.evaluate_campaign(root)
        manifest = c.load_evidence_set(root)
        final = next(j for j in manifest["journey_final_evidence"] if j["journey_id"] == "journey-volicord")
        bundle = harness.load_canonical_bundle(root / final["artifact_inventory"]["canonical_bundle"]["file"])
        self.assertFalse(bundle.rows("decisions"))
        contexts = prepared_context_directories(prefix, "context-", manifest, campaign_root=root, decision=False)
        observations = prefix / "observations"
        human_review.capture_viewer_observations(root, observations, context_paths=contexts,
            input_fn=iter(["1", "Authored fixture: Work grouping is confusing. No Decision experience.",
                "1", "SAME AS ENGLISH"]).__next__, output_fn=lambda _: None)
        target = prefix / "human"
        ops.prepare(root, target, reviewer_kind="human", human_observations=observations)
        prep, sha, _ = ops.load_package(target)
        specs = review.criterion_specs(prep["index"], prep["rubric"])
        mappings = [{"criterion_number": i+1, "observation_evidence_id": "journey-volicord-live-"+spec["locale"],
            "assessment": "violated", "reasoning": "The authored answer reports confusing Work grouping.",
            "uncertainty": "not_reported", "criterion_observations": dimensions(prep["rubric"]["criterion_observations"][spec["name"]]),
            "counterevidence": {"state": "not_reported", "reasoning": "No counterevidence reported.", "evidence": []}}
            for i,spec in enumerate(specs) if spec["name"] == "multiple_work_comprehension"]
        mapping = prefix/"mapping.json"; mapping.write_bytes(ops.encoded(mapping_quotes(target, mappings)))
        human_review.apply_observation_assessments(target, mapping); ops.record(target, target/"draft.json")
        agent = prefix / "agent"
        ops.prepare(root, agent, reviewer_kind="agent", session_id="no-decision-scope-review", include_raw=True)
        draft = insufficient_draft(agent)
        aprep, asha, _ = ops.load_package(agent)
        for a in draft["assessments"]:
            if not a["criterion_id"].endswith("/displayed_decision_comprehension"): continue
            a.update(assessment="not_applicable", criterion_observations=[], reasoning="Authored delegated-work scope required no user Decision; canonical inventory has none.",
                applicability_reason={"code": "no_user_decision_in_scope", "reasoning": "No user-owned Decision was required by these authored Works."},
                evidence=[{"evidence_id": identity, "locator": entry["locators"][0],
                    "criterion_id": a["criterion_id"], "relevance": "Inspect actual Work scope and canonical absence."}
                    for identity,entry in aprep["index"]["evidence"].items()
                    if entry["surface"] in {"canonical_bundle", "work_capture"}
                    and review.evidence_applies(entry, "journey-volicord")])
            a["inspected_evidence"] = [e["evidence_id"] for e in a["evidence"]]
            draft["observation_scope"]["inspected_evidence"] = sorted(set(
                draft["observation_scope"]["inspected_evidence"] + a["inspected_evidence"]))
        (agent/"draft.json").write_bytes(ops.encoded(draft)); ops.record(agent, agent/"draft.json")
        result = policy.qualify(root, root/evaluated["evaluation"], prefix/"qualification",
            candidate=manifest["candidate_head"], review_roots=[target,agent])
        for locale in ("en","ko"):
            self.assertIn(f"journey-volicord/live_viewer/{locale}/multiple_work_comprehension",
                result["qualitative_review"]["violated_criteria"])
            self.assertIn(f"journey-volicord/live_viewer/{locale}/displayed_decision_comprehension",
                result["qualitative_review"]["resolved_criteria"])
        self.assertFalse(result["replacement_pass_candidate"])

    def test_host_metadata_user_prose_and_history_replay_from_copied_inputs(self):
        import campaign as c
        import campaign_self_test as support
        import result_lineage
        import review_operations as ops
        import review_captures
        from review_operations_self_test import ProjectionTests, rollout_bytes, insufficient_draft
        from review_meaning_self_test import rehash_package
        binary = Path(c.load_campaign(self.root)['candidate_binary'])
        with patch.object(harness, 'git_clean', return_value=True):
            root, raw, bundles = support.prepared_batch(self.parent, 'typed-host-lineage-campaign', binary)
            for path in raw:
                events = __import__('codex_events').capture_events(path.read_bytes())
                terminal = max(i for i, e in enumerate(events) if e['payload'].get('type') in {'task_complete', 'task_completed'})
                turn = events[terminal]['payload']['turn_id']
                page = ProjectionTests().page_event()
                page['payload']['internal_chat_message_metadata_passthrough']['turn_id'] = turn
                # No source session is reused or measured: these are authored support bytes.
                user_text = 'Explain this literal tag: ' + page['payload']['content'][0]['text']
                metadata = {'turn_id': turn}
                events[terminal:terminal] = [page, {'type': 'event_msg', 'payload': {'type': 'user_message',
                    'message': user_text, 'client_id': 'fixture-literal-user'}},
                    {'type': 'response_item', 'payload': {'type': 'custom_tool_call', 'name': 'exec',
                        'status': 'completed', 'call_id': 'unsupported-fixture-shell',
                        'input': 'text(await tools.exec_command({cmd:load("private-command")}));',
                        'internal_chat_message_metadata_passthrough': metadata}},
                    {'type': 'response_item', 'payload': {'type': 'custom_tool_call_output',
                        'call_id': 'unsupported-fixture-shell',
                        'output': [{'type': 'input_text', 'text': 'Script completed\nOutput:\n'},
                            {'type': 'input_text', 'text': '{"output":"bounded fixture","exit_code":0}'}],
                        'internal_chat_message_metadata_passthrough': metadata}}]
                path.write_bytes(rollout_bytes(events))
            c.collect_batch(root, raw, exporter=support.batch_exporter(bundles),
                documenter=support.documenter, snapshotter=support.snapshotter)
        old = c.evaluate_campaign(root, self.parent / 'typed-host-history')
        previous = Path(old['evaluation']); old_bytes = previous.read_bytes()
        new = c.evaluate_campaign(root, self.parent / 'typed-host-current', previous=previous)
        evaluation = Path(new['evaluation'])
        # Real execution coverage uses immutable Python tuples; publication stores
        # JSON arrays. Copied replay must compare the same serialized meaning.
        manifest = c.load_evidence_set(root)
        replayed = c.evaluate_works(root, manifest)
        published_works = json.loads(evaluation.read_bytes())['works']
        limits = replayed[0]['observation']['machine_facts']['required_validation_execution']['basis']['execution_coverage_limits']
        self.assertTrue(limits)
        self.assertIsInstance(limits[0]['reasons'], tuple)
        self.assertNotEqual(replayed, published_works)
        self.assertEqual(ops.encoded(replayed), ops.encoded(published_works))
        target = self.parent / 'typed-host-review'
        ops.prepare(root, target, reviewer_kind='agent', session_id='authored-separate-host-review',
            evaluation_path=evaluation, include_raw=True)
        prepared, _, _ = ops.load_package(target)
        entries = [(k, v) for k, v in prepared['index']['evidence'].items()
            if v['surface'] in review_captures.CAPTURE_SURFACES]
        self.assertEqual(len(entries), 8)
        for _, entry in entries:
            capture = review_captures.validate((target / entry['path']).read_bytes())
            self.assertEqual(len(capture['host_metadata']), 1)
            self.assertEqual(capture['execution_coverage']['unsupported_wrapper_count'], 1)
            self.assertIn(user_text, [r['body']['value'] for r in capture['records']
                if r['semantic_role'] == 'user_turn'])
        # Source-independent review package verifies while original paths are unavailable.
        copied_review = self.parent / 'typed-host-review-copy'; shutil.copytree(target, copied_review)
        hidden = root.with_name(root.name + '-unavailable'); root.rename(hidden)
        try:
            ops.load_package(copied_review)
        finally:
            hidden.rename(root)
        insufficient_draft(target); ops.record(target, target / 'draft.json')
        qualification = self.parent / 'typed-host-qualification'
        policy.qualify(root, evaluation, qualification, candidate=c.load_campaign(root)['candidate_head'],
            review_roots=[target])
        lineage = self.parent / 'typed-host-lineage'
        result_lineage.publish(root, evaluation, [target], qualification / 'qualification.json',
            output=lineage, previous_evaluation=previous)
        copied = self.parent / 'typed-host-lineage-copy'; shutil.copytree(lineage, copied)
        hidden_parent = self.parent.with_name(self.parent.name + '-unavailable')
        with tempfile.TemporaryDirectory() as detached_parent:
            detached = Path(detached_parent) / 'lineage'; shutil.copytree(copied, detached)
            self.parent.rename(hidden_parent)
            try:
                self.assertFalse(result_lineage.verify(detached)['external_staging_paths_used'])
                changed = copy.deepcopy(replayed)
                changed[0]['observation']['machine_facts']['required_validation_execution']['basis']['execution_coverage_limits'][0]['reasons'] += ('invented_coverage_reason',)
                with patch.object(c, 'evaluate_works', return_value=changed), self.assertRaisesRegex(
                        ValueError, 'recomputed immutable observations'):
                    result_lineage.verify(detached)
            finally:
                hidden_parent.rename(self.parent)
        self.assertEqual(previous.read_bytes(), old_bytes)
        with self.assertRaises(ValueError): c.evaluate_campaign(root, previous.parent)
        self.assertEqual(previous.read_bytes(), old_bytes)
        # Fully refresh all outer wrappers: immutable-source replay must still reject.
        for control in ('drop_host', 'user_as_host', 'false_answer_pass', 'evaluator', 'history', 'source'):
            tampered = self.parent / ('typed-host-tamper-' + control); shutil.copytree(copied, tampered)
            index = json.loads((tampered / 'index.json').read_bytes())
            if control in {'drop_host', 'user_as_host'}:
                reference = index['qualitative_reviews'][0]
                review_root = tampered / reference['root']
                prep = json.loads((review_root / 'preparation.json').read_bytes())
                eid = next(k for k, v in prep['index']['evidence'].items() if v['surface'] == 'work_capture')
                path = review_root / prep['index']['evidence'][eid]['path']; capture = json.loads(path.read_bytes())
                if control == 'drop_host':
                    sequence = capture['host_metadata'][0]['sequence']; capture['host_metadata'] = []
                    capture['excluded_records'] = [({'sequence': sequence, 'reason': 'non_semantic_by_design'}
                        if r['sequence'] == sequence else r) for r in capture['excluded_records']]
                else:
                    user = next(r for r in capture['records'] if r['semantic_role'] == 'user_turn'
                        and r['body']['value'].startswith('Explain this literal tag:'))
                    capture['records'].remove(user)
                    host = {**capture['host_metadata'][0], 'sequence': user['sequence'], 'message_id': 'false-host'}
                    capture['host_metadata'].append(host)
                    capture['host_metadata'].sort(key=lambda r: r['sequence'])
                    capture['excluded_records'].append({**host, 'reason': 'host_page_no_selection'})
                    capture['excluded_records'].sort(key=lambda r: r['sequence'])
                    capture.update(review_captures.counts(capture))
                rehash_package(review_root, eid, ops.encoded(capture))
                package = json.loads((review_root / 'package.json').read_bytes())
                prep = json.loads((review_root / 'preparation.json').read_bytes())
                value = json.loads((review_root / 'recorded/review.json').read_bytes())
                value['preparation_sha256'] = package['preparation_sha256']; data = ops.encoded(value)
                receipt = json.loads((review_root / 'recorded/receipt.json').read_bytes())
                receipt.update(preparation_sha256=package['preparation_sha256'], review_sha256=ops.digest(data),
                    result=review.validate_value(prep, package['preparation_sha256'], value))
                for name, body in (('recorded/review.json', data), ('recorded/receipt.json', ops.encoded(receipt))):
                    p = review_root / name; p.chmod(0o600); p.write_bytes(body)
                reference.update(preparation_sha256=package['preparation_sha256'],
                    review_sha256=ops.digest(data), package_id=package['package_id'])
                qpath = tampered / 'qualification/qualification.json'; qvalue = json.loads(qpath.read_bytes())
                qvalue['qualitative_review_runs'][0].update(preparation_sha256=package['preparation_sha256'],
                    review_sha256=ops.digest(data))
                qvalue['run_id'] = m.digest({k: v for k, v in qvalue.items() if k != 'run_id'})
                qpath.chmod(0o600); qpath.write_bytes(ops.encoded(qvalue))
                index['qualification'].update(run_id=qvalue['run_id'], sha256=ops.digest(qpath.read_bytes()))
                expected_error = 'conversation projection differs'
            else:
                path = tampered / 'evaluation/evaluation.json'
                value = json.loads(path.read_bytes())
                if control == 'false_answer_pass':
                    work = value['works'][0]
                    work['observation']['machine_facts']['shared_answer_integrity']['status'] = 'confirmed_pass'
                    expected_error = 'findings do not preserve'
                elif control == 'evaluator':
                    value['evaluator_revision'] = '0' * 40
                    expected_error = 'evaluation binding changed'
                elif control == 'history':
                    value['previous_evaluation']['sha256'] = '0' * 64
                    expected_error = 'historical evaluation reference changed'
                else:
                    origin = entries[0][1]['origin']['path']
                    path = tampered / 'source' / origin; path.chmod(0o600); path.write_bytes(path.read_bytes() + b'\n')
                    expected_error = 'source|raw|artifact|binding'
                if control != 'source':
                    value['run_id'] = m.digest({k: v for k, v in value.items() if k != 'run_id'})
                    path.chmod(0o600); path.write_bytes(ops.encoded(value))
                    receipt_path = path.with_name('receipt.json'); receipt_path.chmod(0o600)
                    receipt_path.write_bytes(ops.encoded({'kind': 'dogfood_evaluation_receipt',
                        'run_id': value['run_id'], 'evaluation_sha256': ops.digest(path.read_bytes())}))
            index['lineage_id'] = m.digest({k: v for k, v in index.items() if k != 'lineage_id'})
            path = tampered / 'index.json'; path.chmod(0o600); path.write_bytes(ops.encoded(index))
            receipt = json.loads((tampered / 'receipt.json').read_bytes())
            receipt.update(lineage_id=index['lineage_id'], index_sha256=ops.digest(path.read_bytes()))
            receipt['artifacts'] = {name: result_lineage._binding((tampered / name).read_bytes()) for name in receipt['artifacts']}
            path = tampered / 'receipt.json'; path.chmod(0o600); path.write_bytes(ops.encoded(receipt))
            with self.subTest(control=control), self.assertRaisesRegex(ValueError, expected_error):
                result_lineage.verify(tampered)

    def test_partial_resource_attachment_is_preserved_and_malformed_input_rejected(self):
        import campaign as c
        import campaign_self_test as support
        import resource_observer as observer
        import result_lineage
        from resource_coverage_self_test import observation, omit
        binary = Path(c.load_campaign(self.root)['candidate_binary'])
        with patch.object(harness, 'git_clean', return_value=True):
            root, raw, bundles = support.prepared_batch(self.parent, 'partial-resource-campaign', binary,
                observe_resources=True)
            campaign = c.load_campaign(root)
            resource = observation(2, candidate=campaign['candidate_artifacts']['volicord-mcp']['sha256'],
                purpose='naturalistic')
            journey = campaign['journeys']['journey-volicord']
            runtime = observer.path_binding(Path(journey['runtime_home']))
            resource['runtimes'][0]['runtime_binding'] = runtime
            for instance in resource['instances']:
                instance['identity'].update(runtime_binding=runtime,
                    cwd_binding=observer.path_binding(Path(journey['repository_path'])))
            for tick in resource['ticks']: tick['runtimes'][0]['runtime_binding'] = runtime
            invalid = omit(copy.deepcopy(resource))
            source = self.parent / 'invalid-resource.json'
            c.write_json(source, invalid)
            with self.assertRaisesRegex(ValueError, 'running instance lacks tick sample'):
                c.record_resources(root, source)
            self.assertFalse((root / 'resources/observation.json').exists())
            # A scoped failed tick preserves other genuine samples as partial.
            partial = omit(copy.deepcopy(resource))
            partial['ticks'][3]['runtimes'][0]['registered'][0]['state'] = 'inaccessible'
            partial['instances'][0]['errors'] = ['inaccessible']
            partial['measurement']['measurement_errors'] = ['inaccessible']
            partial['status'] = 'partial'
            for label, mutate in (
                ('candidate', lambda v: v.update(candidate_mcp_sha256='f' * 64)),
                ('privacy', lambda v: v['privacy'].update(credentials_retained=True)),
                ('binding', lambda v: v['instances'][0]['identity'].update(cwd_binding='f' * 64))):
                invalid = copy.deepcopy(partial); mutate(invalid); c.write_json(source, invalid)
                with self.subTest(label=label), self.assertRaises(ValueError): c.record_resources(root, source)
            c.write_json(source, partial)
            c.record_resources(root, source)
            self.assertEqual(c.load_campaign(root)['naturalistic_memory_evidence'], partial)
            c.write_json(source, observer.initial(campaign['candidate_artifacts']))
            with self.assertRaisesRegex(ValueError, 'immutable'): c.record_resources(root, source)
            c.collect_batch(root, raw, exporter=support.batch_exporter(bundles),
                documenter=support.documenter, snapshotter=support.snapshotter)
            evaluation = c.evaluate_campaign(root)
        output = self.parent / 'partial-resource-qualified'
        value = policy.qualify(root, root / evaluation['evaluation'], output, candidate=campaign['candidate_head'])
        self.assertEqual(value['naturalistic_evidence']['naturalistic_resource'], partial)
        published = result_lineage.publish(root, root / evaluation['evaluation'], [], output / 'qualification.json')
        copied = self.parent / 'partial-resource-lineage'
        shutil.copytree(published['lineage_root'], copied)
        result_lineage.verify(copied)
        retained = json.loads((copied / 'qualification/qualification.json').read_bytes())
        self.assertEqual(retained['naturalistic_evidence']['naturalistic_resource'], partial)

    def test_copied_lineage_rejects_rehashed_missing_process_sample(self):
        import campaign
        import result_lineage
        import review_operations as ops
        from resource_coverage_self_test import observation, omit
        output = self.parent / 'resource-qualification'
        value = policy.qualify(self.root, self.evaluation, output,
            candidate=campaign.load_campaign(self.root)['candidate_head'])
        copied = self.parent / 'resource-copied-lineage'
        result_lineage.publish(self.root, self.evaluation, [], output / 'qualification.json', copied)
        self.assertFalse(result_lineage.verify(copied)['external_staging_paths_used'])
        # Refresh all qualification/index/receipt hashes. The resource primitive
        # contradiction must fail before any later equality with campaign inputs.
        changed = copy.deepcopy(value)
        changed['naturalistic_evidence']['naturalistic_resource'] = omit(observation(2, purpose='naturalistic'))
        changed['run_id'] = m.digest({k: v for k, v in changed.items() if k != 'run_id'})
        path = copied / 'qualification/qualification.json'
        path.chmod(0o600); path.write_bytes(ops.encoded(changed))
        index = json.loads((copied / 'index.json').read_bytes())
        index['qualification'].update(run_id=changed['run_id'], sha256=ops.digest(path.read_bytes()))
        index['lineage_id'] = m.digest({k: v for k, v in index.items() if k != 'lineage_id'})
        data = ops.encoded(index)
        receipt = json.loads((copied / 'receipt.json').read_bytes())
        receipt.update(lineage_id=index['lineage_id'], index_sha256=ops.digest(data))
        receipt['artifacts'] = {name: result_lineage._binding((copied / name).read_bytes())
            for name in receipt['artifacts']}
        for name, body in (('index.json', data), ('receipt.json', ops.encoded(receipt))):
            path = copied / name; path.chmod(0o600); path.write_bytes(body)
        with patch.object(campaign, 'load_evidence_set', side_effect=AssertionError('original campaign access')):
            with self.assertRaisesRegex(ValueError, 'running instance lacks tick sample'):
                result_lineage.verify(copied)

    def test_copied_human_display_lineage_uses_only_packaged_candidate_context(self):
        import campaign
        import human_review
        import result_lineage
        import review_operations as ops
        import viewer_observation
        from review_operations_self_test import insufficient_draft
        from viewer_observation_self_test import context_directory
        manifest = campaign.load_evidence_set(self.root)
        prefix = self.parent / "human-display-lineage"
        prefix.mkdir()
        contexts = [context_directory(prefix, locale, manifest, locale) for locale in ("en", "ko")]
        observations = prefix / "observations"
        # Synthetic declarations are structural controls, never human evidence.
        human_review.capture_viewer_observations(self.root, observations, context_paths=contexts,
            input_fn=iter(["1", "OBSERVATION:\nSynthetic declaration fixture.\nLIMITS:\nNo real human verdict.",
                "1", "SAME AS ENGLISH"]).__next__, output_fn=lambda _: None)
        target = prefix / "review"
        ops.prepare(self.root, target, reviewer_kind="human", human_observations=observations,
            evaluation_path=self.evaluation)
        insufficient_draft(target)
        ops.record(target, target / "draft.json")
        qualified = prefix / "qualification"
        value = policy.qualify(self.root, self.evaluation, qualified,
            candidate=manifest["candidate_head"], review_roots=[target])
        self.assertNotEqual(value["replacement_qualification"], "qualified")
        published = result_lineage.publish(self.root, self.evaluation, [target],
            qualified / "qualification.json", output=prefix / "lineage")
        copied = prefix / "copied"
        shutil.copytree(published["lineage_root"], copied)
        with patch.object(campaign, "load_evidence_set", side_effect=AssertionError("original Runtime/campaign access")), \
             patch.object(viewer_observation, "for_manifest", wraps=viewer_observation.for_manifest) as validate:
            verified = result_lineage.verify(copied)
        self.assertFalse(verified["external_staging_paths_used"])
        self.assertEqual(validate.call_count, 2)
        for call in validate.call_args_list:
            self.assertEqual(call.args[0]["candidate_head"], manifest["candidate_head"])
            self.assertEqual(call.args[1]["context"]["runtime_binding"],
                json.loads((contexts[0] / "display-context.json").read_bytes())["context"]["runtime_binding"])

    def test_real_evidence_reviews_result_revalidation_and_mismatch(self):
        import campaign
        import review_operations as ops
        from review_operations_self_test import insufficient_draft, snapshot
        before = snapshot(self.root)
        target = self.parent / 'incomplete-review'
        with patch.object(campaign.harness, 'load_v11', side_effect=AssertionError('V11 rerun')), \
             patch.object(policy, 'verify_technical', side_effect=AssertionError('technical verification during review')):
            ops.prepare(self.root, target, reviewer_kind='agent', session_id='separate-review', evaluation_path=self.evaluation, include_raw=True)
            insufficient_draft(target)
            ops.record(target, target / 'draft.json')
        output = self.parent / 'qualification'
        with patch.object(campaign.harness, 'real_session_evidence', side_effect=AssertionError('naturalistic rerun')), \
             patch.object(campaign.harness, 'load_v11', side_effect=AssertionError('V11 rerun')), \
             patch.object(policy, 'verify_technical', wraps=policy.verify_technical) as technical_verifier:
            value = policy.qualify(self.root, self.evaluation, output,
                candidate=campaign.load_campaign(self.root)['candidate_head'], review_roots=[target])
            self.assertNotEqual(value['replacement_qualification'], 'qualified')
            self.assertEqual(value['technical_gate']['state'], 'not_provided')
            technical_verifier.assert_called_once_with(campaign.load_campaign(self.root)['candidate_head'], None, None,
                candidate_artifacts=campaign.load_campaign(self.root)['candidate_artifacts'])
            self.assertEqual(policy.verify_qualification(output / 'qualification.json'), value)
            with self.assertRaisesRegex(ValueError, 'cannot replace'):
                policy.approve(output / 'qualification.json', self.parent / 'approval', operator='operator', statement='approve-phase-9')
            with self.assertRaisesRegex(ValueError, 'candidate mismatch'):
                policy.qualify(self.root, self.evaluation, self.parent / 'wrong-candidate', candidate='0' * 40)
        import result_lineage
        published = result_lineage.publish(self.root, self.evaluation, [target],
            output / 'qualification.json')
        lineage_root = Path(published['lineage_root'])
        self.assertEqual(lineage_root, self.parent / 'results' / value['run_id'])
        copied = self.parent / 'copied-result-lineage'
        shutil.copytree(lineage_root, copied)
        self.assertNotIn(str(self.parent), (copied / 'index.json').read_text())
        with patch.object(campaign, 'load_evidence_set', side_effect=AssertionError('original campaign access')):
            verified = result_lineage.verify(copied)
        self.assertEqual(verified['qualification_run_id'], value['run_id'])
        self.assertFalse(verified['external_staging_paths_used'])
        # Physically hide the whole original campaign/staging tree, not just
        # its campaign API, while independently verifying a detached copy.
        with tempfile.TemporaryDirectory() as directory:
            detached = Path(directory) / 'lineage'
            shutil.copytree(lineage_root, detached)
            hidden = self.parent.with_name(self.parent.name + '-unavailable')
            self.parent.rename(hidden)
            try:
                self.assertEqual(result_lineage.verify(detached)['qualification_run_id'], value['run_id'])
            finally:
                hidden.rename(self.parent)
        lineage_qualification = json.loads(
            (copied / 'qualification/qualification.json').read_bytes())
        lineage_evidence = json.loads((copied / 'source/evidence-set.json').read_bytes())
        self.assertEqual(
            lineage_qualification['naturalistic_evidence']['naturalistic_resource'],
            lineage_evidence['naturalistic_memory_evidence'])
        # Refresh every copied wrapper, review receipt and qualification reference.
        # Rejection must come from inner returned-meaning/lifecycle consistency.
        from review_meaning_self_test import rehash_package
        import review_captures
        for control in ('resume_capture', 'execution_output', 'execution_invocation', 'source_details',
                'explanation_lifecycle', 'explanation_plan_content', 'explanation_locator'):
            surface = ('resume_capture' if control == 'resume_capture' else 'work_capture'
                if control.startswith('execution_') else 'source_details' if control == 'source_details'
                else 'explanation_lifecycle')
            tampered = self.parent / ('returned-meaning-tamper-' + control)
            shutil.copytree(lineage_root, tampered)
            index = json.loads((tampered / 'index.json').read_bytes())
            review_entry = index['qualitative_reviews'][0]
            review_root = tampered / review_entry['root']
            prepared = json.loads((review_root / 'preparation.json').read_bytes())
            eid = next(k for k, v in prepared['index']['evidence'].items() if v['surface'] == surface)
            entry = prepared['index']['evidence'][eid]
            content = json.loads((review_root / entry['path']).read_bytes())
            if surface == 'resume_capture':
                returned = next(v for v in content['records'] if v.get('operation') == 'recall')
                returned['body']['value']['returned_meaning']['value']['next_step'] = 'Corrupted captured action'
                returned['body'] = review_captures.body_projection(returned['body']['value'])
                expected_error = 'omissions/consistency changed'
            elif control.startswith('execution_'):
                fact = next(v for v in content['records'] if v['semantic_role'] == 'execution_fact'
                    and v['output_state'] == 'retained')
                if control == 'execution_output':
                    fact['output'] = review_captures.body_projection('Invented passing output')
                else:
                    fact['invocation'] = review_captures.body_projection({'cmd': 'invented successful command'})
                    fact['normalized_command_sha256'] = fact['invocation']['source_body_sha256']
                expected_error = 'copied conversation projection differs from immutable source'
            elif control == 'source_details':
                source = content['sources'][0]
                row = dict(source['detail']['value']); row['locator'] = 'Invented Source content'
                source['detail'] = review_captures.body_projection(row)
                expected_error = 'Source detail projection differs from retained canonical bundle'
            elif control == 'explanation_lifecycle':
                body = content['stages']['record']
                body['value']['value']['explanation']['realization']['paragraphs'][0]['text'] = 'Corrupted recorded claim'
                content['stages']['record'] = review_captures.body_projection(body['value'])
                expected_error = 'record receipt subject/revision/Source/provenance mismatch'
            elif control == 'explanation_plan_content':
                body = content['stages']['plan']
                body['value']['value']['plan']['evidence'][0]['content'] = 'Corrupted canonical evidence content'
                content['stages']['plan'] = review_captures.body_projection(body['value'])
                expected_error = 'copied lifecycle meaning/locators differ from source index'
            else:
                content['readback_subject_locators']['after'] = ['/work_history/999']
                expected_error = 'copied lifecycle meaning/locators differ from source index'
            rehash_package(review_root, eid, ops.encoded(content))
            package = json.loads((review_root / 'package.json').read_bytes())
            prepared = json.loads((review_root / 'preparation.json').read_bytes())
            review_value = json.loads((review_root / 'recorded/review.json').read_bytes())
            review_value['preparation_sha256'] = package['preparation_sha256']
            review_data = ops.encoded(review_value)
            receipt_value = json.loads((review_root / 'recorded/receipt.json').read_bytes())
            receipt_value.update(preparation_sha256=package['preparation_sha256'], review_sha256=ops.digest(review_data),
                result=review.validate_value(prepared, package['preparation_sha256'], review_value))
            for name, data in (('recorded/review.json', review_data), ('recorded/receipt.json', ops.encoded(receipt_value))):
                path = review_root / name; path.chmod(0o600); path.write_bytes(data)
            review_entry.update(preparation_sha256=package['preparation_sha256'],
                review_sha256=ops.digest(review_data), package_id=package['package_id'])
            qualification = json.loads((tampered / 'qualification/qualification.json').read_bytes())
            qualification['qualitative_review_runs'][0].update(preparation_sha256=package['preparation_sha256'],
                review_sha256=ops.digest(review_data))
            qualification['run_id'] = m.digest({k: v for k, v in qualification.items() if k != 'run_id'})
            qualification_data = ops.encoded(qualification)
            path = tampered / 'qualification/qualification.json'; path.chmod(0o600); path.write_bytes(qualification_data)
            index['qualification'].update(run_id=qualification['run_id'], sha256=ops.digest(qualification_data))
            index['lineage_id'] = m.digest({k: v for k, v in index.items() if k != 'lineage_id'})
            path = tampered / 'index.json'; path.chmod(0o600); path.write_bytes(ops.encoded(index))
            receipt = json.loads((tampered / 'receipt.json').read_bytes())
            receipt.update(lineage_id=index['lineage_id'], index_sha256=ops.digest(ops.encoded(index)))
            receipt['artifacts'] = {name: result_lineage._binding((tampered / name).read_bytes()) for name in receipt['artifacts']}
            path = tampered / 'receipt.json'; path.chmod(0o600); path.write_bytes(ops.encoded(receipt))
            with self.assertRaisesRegex(ValueError, expected_error):
                result_lineage.verify(tampered)
        # Change only a derived criterion, then also try a complete success claim.
        # Neither control changes the immutable recorded insufficient review.
        for promoted in (False, True):
            with self.subTest(promoted=promoted):
                tampered = self.parent / f'semantic-tamper-{promoted}'
                shutil.copytree(lineage_root, tampered)
                changed = copy.deepcopy(lineage_qualification)
                if promoted:
                    promote_lineage_qualification(changed, json.loads(self.evaluation.read_bytes()))
                else:
                    cid = policy.MULTI_WORK_CRITERION
                    changed['qualitative_review']['not_observed_criteria'].remove(cid)
                    changed['qualitative_review']['resolved_criteria'].append(cid)
                    changed['qualitative_review']['resolved_criteria'].sort()
                    changed['naturalistic_evidence']['multi_work_viewer_comprehension']['state'] = policy._criterion_state(changed, policy.multi_work_criteria())
                rehash_lineage_qualification(tampered, changed)
                with self.assertRaisesRegex(ValueError, 'contradicts evaluation and recorded reviews'):
                    result_lineage.verify(tampered)
        evaluation_copy = copied / 'evaluation/evaluation.json'
        evaluation_copy.chmod(0o600)
        evaluation_copy.write_bytes(evaluation_copy.read_bytes() + b' ')
        with self.assertRaisesRegex(ValueError, 'artifact changed'):
            result_lineage.verify(copied)
        self.assertEqual(snapshot(self.root), before)
        changed = copy.deepcopy(value)
        changed['qualitative_review']['unresolved_criteria'] = []
        changed['run_id'] = m.digest({k: v for k, v in changed.items() if k != 'run_id'})
        (output / 'qualification.json').chmod(0o600)
        (output / 'qualification.json').write_bytes(ops.encoded(changed))
        with self.assertRaises(ValueError):
            policy.verify_qualification(output / 'qualification.json')

    def test_no_review_lineage_replays_all_required_gaps_without_source_access(self):
        import campaign
        import result_lineage
        import review_operations as ops
        output = self.parent / 'no-review-qualification'
        value = policy.qualify(self.root, self.evaluation, output,
            candidate=campaign.load_campaign(self.root)['candidate_head'])
        self.assertEqual(value['qualitative_review_runs'], [])
        self.assertTrue(value['qualitative_review']['unresolved_criteria'])
        self.assertFalse(value['replacement_pass_candidate'])
        import resource_observer
        manifest = campaign.load_evidence_set(self.root)
        self.assertNotIn('resources/observation.json', manifest['artifacts'])
        initial = resource_observer.initial(manifest['candidate_artifacts'])
        self.assertEqual(manifest['naturalistic_memory_evidence'], initial)
        self.assertEqual(value['naturalistic_evidence']['naturalistic_resource'], initial)
        published = result_lineage.publish(self.root, self.evaluation, [], output / 'qualification.json')
        copied = self.parent / 'copied-no-review-lineage'
        shutil.copytree(published['lineage_root'], copied)
        with patch.object(campaign, 'load_evidence_set', side_effect=AssertionError('original campaign access')), \
                patch.object(policy, 'qualify', side_effect=AssertionError('original qualification input access')), \
                patch.object(ops, 'select_evidence', side_effect=AssertionError('campaign selection access')):
            verified = result_lineage.verify(copied)
            self.assertEqual(verified['review_run_ids'], [])
            self.assertFalse(verified['external_staging_paths_used'])
            copied_value = json.loads((copied / 'qualification/qualification.json').read_bytes())
            self.assertEqual(copied_value['naturalistic_evidence']['naturalistic_resource'], initial)
            changed = copy.deepcopy(value)
            promote_lineage_qualification(changed, json.loads(self.evaluation.read_bytes()))
            rehash_lineage_qualification(copied, changed)
            with self.assertRaisesRegex(ValueError, 'contradicts evaluation and recorded reviews'):
                result_lineage.verify(copied)

    def test_agent_cannot_supply_human_observation(self):
        import review_operations as ops
        with self.assertRaisesRegex(ValueError, 'agent preparation'):
            ops.prepare(self.root, self.parent / 'false-human', reviewer_kind='agent', session_id='review',
                human_observations=self.parent / 'missing.json')


def run_contract_tests():
    result = unittest.TextTestRunner().run(unittest.TestSuite(unittest.defaultTestLoader.loadTestsFromTestCase(cls) for cls in (LaunchReadinessTests, DefinitionDependencyTests, PolicyTests, GateTechnicalBoundaryTests, FileBoundaryTests)))
    if not result.wasSuccessful():
        raise AssertionError('qualification policy regressions failed')


if __name__ == '__main__':
    unittest.main()
