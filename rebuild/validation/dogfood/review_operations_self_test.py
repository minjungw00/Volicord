#!/usr/bin/env python3
"""Reviewer isolation, bounded packaging and append-only review operations."""
import copy
import io
import shutil
import base64
import collector_provenance as code_git
from qualitative_review_self_test import dimensions
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

import campaign as c
import campaign_self_test as fixtures
import cli_observations as cli_obs
import harness
import human_review
import qualitative_review as q
import publication
import review_operations as ops
import review_captures as captures
import codex_events
from viewer_observation_self_test import display_fixture, context_directory, prepared_context_directories


def snapshot(root):
    return {p.relative_to(root).as_posix(): p.read_bytes() for p in root.rglob("*") if p.is_file()}


def converse_explicit(root, **kwargs):
    if kwargs.get("criterion_number") is None:
        value = json.loads((root / "draft.json").read_bytes())
        kwargs["criterion_number"] = next(i + 1 for i, a in enumerate(value["assessments"])
            if a["assessment"] == "not_reviewed")
    return human_review.converse_one(root, **kwargs)


def collect_cli_fixture(campaign_root, output, *, emitted_private_paths=None,
                        raw_stream_identities=None, forced_cleanup=False):
    def cloner(source, destination, _revision):
        assert not source.resolve().is_relative_to(campaign_root.resolve())
        assert not destination.resolve().is_relative_to(campaign_root.resolve())
        destination.mkdir(parents=True)

    def revision(repository):
        kind = repository.parent.name
        return harness.git_head(c.ROOT) if kind == "volicord" else fixtures.REVISION

    def runner(binary, runtime, repository, argv, directory, order, criterion):
        logical = ["volicord", "--runtime", "<isolated-runtime>", *argv]
        stdout = f"observed {criterion or 'setup'}\n"
        stderr = "representative nonzero result\n" if criterion == "doctor_without_project_id" else ""
        exit_code = 7 if stderr else 0
        signals = [15] if forced_cleanup and criterion == "status_without_project_id" else []
        if emitted_private_paths is not None:
            private_paths = [binary, runtime, repository, directory.parents[2],
                directory / "portable-context.json", campaign_root, output, c.ROOT]
            emitted_private_paths.extend(str(path.resolve(strict=False)) for path in private_paths)
            payload = "\n".join(str(path.resolve(strict=False)) for path in private_paths) + "\n"
            stdout += payload
            stderr += payload
        if raw_stream_identities is not None:
            for stream_name, text in (("stdout", stdout), ("stderr", stderr)):
                raw_stream_identities.append({"order": order, "criterion": criterion,
                    "stream": stream_name, "bytes": len(text.encode()),
                    "sha256": cli_obs.digest(text.encode())})
        return {"order": order, "criterion": criterion,
            "command_identity": cli_obs.digest(cli_obs.encoded(logical)), "argv": logical,
            "raw_argv_sha256": "1" * 64, "working_directory": "<observation-workspace>",
            "working_directory_sha256": "2" * 64, "started_at": "2026-09-14T00:00:00+00:00",
            "ended_at": "2026-09-14T00:00:01+00:00", "duration_ms": 1,
            "stdout": {"encoding": "utf-8", "text": stdout, "bytes": len(stdout.encode()),
                "sha256": cli_obs.digest(stdout.encode())},
            "stderr": {"encoding": "utf-8", "text": stderr, "bytes": len(stderr.encode()),
                "sha256": cli_obs.digest(stderr.encode())},
            "exit_code": exit_code, "termination": "exited",
            "cleanup": {"complete": True, "signals_sent": signals, "error_kinds": []},
            "outcome": "failed" if exit_code or signals else "succeeded"}

    return cli_obs.collect(campaign_root, output, cloner=cloner, runner=runner,
        revision_reader=revision, clean_reader=lambda _path: True, run_id="9" * 32)


def mapping_quotes(root, mappings):
    """Bind authored fixtures to literal captured answers, never infer semantics."""
    prep, _, _ = ops.load_package(root)
    for mapping in mappings:
        entry = prep['index']['evidence'][mapping['observation_evidence_id']]
        observed = json.loads((root / entry['path']).read_bytes())
        if observed['response'] is None:
            english = next(e for e in prep['index']['evidence'].values()
                if e['surface'] == 'live_viewer_observation' and e['locale'] == 'en')
            observed = json.loads((root / english['path']).read_bytes())
        dimensions = [d['dimension'] for d in mapping['criterion_observations'] if d['state'] != 'unobserved']
        if not mapping['criterion_observations'] and mapping['assessment'] in {'satisfied','violated'}:
            dimensions = ['criterion']
        mapping['dimension_answer_quotes'] = {d: observed['response']['observation'] for d in dimensions}
    return mappings


def insufficient_draft(root):
    p, sha, _ = ops.load_package(root)
    value = q.template(p, sha)
    value["observation_scope"]["inspected_evidence"] = [s["sample_id"] + "-availability"
        for s in [*p["index"]["samples"], *p["index"]["journey_samples"], *p["index"]["cli_samples"]]]
    for spec, finding in zip(q.criterion_specs(p["index"], p["rubric"]), value["assessments"]):
        finding.update(assessment="insufficient_evidence", reasoning="Only the bounded evidence availability inventory was inspected.",
            inspected_evidence=([spec["sample_id"] + "-availability"] if spec["sample_id"] is not None else []),
            evidence=[],
            criterion_observations=dimensions(p["rubric"]["criterion_observations"].get(spec["name"], []), "insufficient_evidence"),
            uncertainty="No substantive judgment has been established from actual observations.",
            counterevidence={"state": "not_observable", "reasoning": "Missing inspection limits both positive and contrary observations.", "evidence": []},
            human_answer_trace=([{"prompt": "What is your bounded judgment?",
                "answer": "Insufficient evidence; only the availability inventory was inspected."}]
                if p["reviewer"]["kind"] == "human" else None))
    (root / "draft.json").write_bytes(ops.encoded(value))
    return value


def assert_review_workflow(root, parent):
    """Also called by the maintained campaign self-test on its collected fixture."""
    before = snapshot(root)
    target = parent / "review-safe"
    result = ops.prepare(root, target, reviewer_kind="agent", session_id="review-session", run_id="a" * 32)
    assert result["state"] == "prepared"
    assert snapshot(root) == before
    p, _, package = ops.load_package(target)
    brief = ops.inspect_agent_criterion(target, 1)
    assert brief["semantic_judgment_suggested"] is False
    assert brief["criterion"]["criterion_id"] == q.criterion_specs(p["index"], p["rubric"])[0]["criterion_id"]
    assert brief["evidence"] and brief["mutation"] == "none"
    assert len(p["index"]["samples"]) == 5
    assert len(p["index"]["journey_samples"]) == 3
    cli_specs = [spec for spec in q.criterion_specs(p["index"], p["rubric"]) if spec["group"] == "cli"]
    assert len(cli_specs) == 21
    assert {spec["sample_id"] for spec in cli_specs} == set(c.CLASSES)
    assert not any(spec["sample_id"] in {sample["sample_id"] for sample in p["index"]["samples"]}
                   for spec in cli_specs)
    assert len([x for x in p["index"]["evidence"].values() if x["surface"] == "documents"]) == 24
    assert not any(name.startswith("private-rollouts/") for name in package["artifacts"])
    assert any(u["surface"] == "live_viewer_observation" for u in p["unavailable_surfaces"])
    obligations = p["completion_obligations"]
    assert obligations["semantic_judgment_automatic"] is False
    assert obligations["criterion_coverage"]["required_count"] == len(q.criterion_specs(p["index"], p["rubric"]))
    assert set(obligations["cli_class_coverage"]) == set(c.CLASSES)
    assert all(len(items) == 7 for items in obligations["cli_class_coverage"].values())
    assert obligations["human_only_criteria"]
    initial_preflight = ops.validate(target, target / "draft.json")
    assert initial_preflight["assessment_state"] == "not_reviewed"
    completion = initial_preflight["completion_preflight"]
    assert completion["semantic_correctness_assessed"] is False
    assert completion["reviewed_criterion_count"] == 0
    assert len(completion["missing_criterion_ids"]) == obligations["criterion_coverage"]["required_count"]
    assert set(completion["missing_cli_criterion_ids_by_class"]) == set(c.CLASSES)
    assert completion["missing_authority_criterion_ids"]
    assert completion["unassessed_detailed_live_criterion_ids"] == obligations["human_only_criteria"]
    copy_target = parent / "review-safe-repeat"
    repeated = ops.prepare(root, copy_target, reviewer_kind="agent", session_id="review-session", run_id="a" * 32)
    assert repeated["package_id"] == result["package_id"]
    assert snapshot(copy_target) == snapshot(target)
    insufficient_draft(target)
    original = snapshot(target)
    with patch.object(c, "load_evidence_set", side_effect=AssertionError("preflight read campaign")), \
         patch.object(harness, "git_blob_bytes", side_effect=AssertionError("preflight read repository")), \
         patch.object(harness, "real_session_evidence", side_effect=AssertionError("semantic rerun")):
        preflight = ops.validate(target, target / "draft.json")
        assert preflight["assessment_state"] == "insufficient_evidence"
        assert preflight["mutation"] == "none"
        assert snapshot(target) == original
        recorded = ops.record(target, target / "draft.json")
    assert recorded["result"]["qualification_state"] == "not_run"
    assert recorded["result"]["phase_9_ready"] is False
    expected_escalations = sorted(spec["criterion_id"]
        for spec in q.criterion_specs(p["index"], p["rubric"])
        if spec["group"] in {"authority", "context_recovery", "campaign_interaction"})
    assert "campaign/campaign_interaction/interaction_coverage_adequacy" in expected_escalations
    for result in (preflight, recorded["result"]):
        assert result["completion_preflight"]["targeted_escalations"] \
            ["evidence_gap_criterion_ids"] == expected_escalations
    assert (target / "recorded/review.json").read_bytes() == original["draft.json"]
    fixed = snapshot(target)
    try:
        ops.record(target, target / "draft.json")
    except ValueError:
        pass
    else:
        raise AssertionError("review run overwritten")
    assert snapshot(target) == fixed
    archive = parent / "review-safe.tar.gz"
    ops.package_review(target, archive)
    with tarfile.open(archive, "r:gz") as opened:
        names = opened.getnames()
        assert not any(name.startswith(("evaluator/", "operator/", "reviewer/", "private-rollouts/")) for name in names)
        body = b"".join(opened.extractfile(m).read() for m in opened.getmembers())
        assert b"BATCH-PRIVATE-STORE" not in body and b"BATCH-PRIVATE-DERIVED" not in body
        assert "recorded/review.json" in names and "recorded/receipt.json" in names
    assert snapshot(root) == before
    return target


def synthetic_rollout(user="Please inspect the integration boundary.", agent="I inspected the boundary and validation passed."):
    events = [
        {"type": "session_meta", "payload": {"id": "fixture-session", "session_id": "fixture-session",
            "cwd": "/synthetic/repository", "source": "vscode", "originator": "fixture",
            "cli_version": "fixture", "thread_source": "user"}},
        {"type": "event_msg", "payload": {"type": "task_started", "turn_id": "fixture-turn"}},
        {"type": "event_msg", "payload": {"type": "user_message", "message": user, "client_id": "fixture-client"}},
        {"type": "event_msg", "payload": {"type": "item_completed", "thread_id": "fixture-session",
            "turn_id": "fixture-turn", "item": {"type": "AgentMessage", "id": "fixture-agent",
            "phase": "final_answer", "content": [{"type": "Text", "text": agent}]}}},
        {"type": "response_item", "payload": {"type": "message", "role": "assistant",
            "id": "fixture-agent", "phase": "final_answer", "content": [{"type": "output_text", "text": agent}],
            "internal_chat_message_metadata_passthrough": {"turn_id": "fixture-turn"}}},
        {"type": "event_msg", "payload": {"type": "task_completed", "turn_id": "fixture-turn"}},
    ]
    return events


def rollout_bytes(events):
    return b"".join(ops.encoded(e).replace(b"\n", b"") + b"\n" for e in events)


def append_reviewable_execution(events):
    """Independently authored controls; never patch a historical campaign."""
    terminal = max(i for i, e in enumerate(events) if e['type'] == 'event_msg'
        and e['payload'].get('type') in {'task_completed', 'task_complete'})
    turn = events[terminal]['payload']['turn_id']
    additions = []
    for name, invocation, output, code in (
            ('failed', 'cargo test --lib', 'authored test failed: invariant changed\n', 1),
            ('retry', 'cargo test --lib', 'authored covering retry passed\n', 0),
            ('source', "sed -n '1,5p' src/lib.rs", 'pub fn authored_fixture() -> bool { true }\n', 0)):
        call = 'review-control-' + name
        metadata = {'turn_id': turn}
        additions += [
            {'type': 'response_item', 'payload': {'type': 'custom_tool_call', 'name': 'exec',
                'status': 'completed', 'call_id': call,
                'input': 'text(await tools.exec_command(' + json.dumps({'cmd': invocation}) + '));',
                'internal_chat_message_metadata_passthrough': metadata}},
            {'type': 'response_item', 'payload': {'type': 'custom_tool_call_output', 'call_id': call,
                'output': [{'type': 'input_text', 'text': 'Script completed\nWall time 0.1 seconds\nOutput:\n'},
                    {'type': 'input_text', 'text': json.dumps({'output': output, 'exit_code': code})}],
                'internal_chat_message_metadata_passthrough': metadata}}]
    events[terminal:terminal] = additions
    return events


code = ops.RecordedCode

class ReadingSurfaceTests(unittest.TestCase):
    def observed_reader_languages(self, failing_language=None):
        import collection_runs
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            slot = root / 'slots/sample'
            (slot / 'evidence').mkdir(parents=True)
            binary = root / 'bin/volicord'
            viewer = binary.with_name('volicord-viewer')
            viewer.parent.mkdir()
            viewer.write_text('#!' + sys.executable + ' -B\n' + '''import argparse
from pathlib import Path
import sys
p = argparse.ArgumentParser()
for name in ('runtime', 'project', 'locale', 'language', 'snapshot'):
    p.add_argument('--' + name, required=True)
a = p.parse_args()
if a.language == ''' + repr(failing_language) + ''':
    print('controlled selected-language failure', file=sys.stderr)
    raise SystemExit(7)
with Path(a.snapshot).open('x') as output:
    output.write('<html lang="' + a.locale + '"><body data-viewer-mode="snapshot" data-project-id="' + a.project + '" data-requested-language="' + a.language + '"><article data-reader-publication="pub-' + a.language + '">Complete ' + a.language + '</article></body></html>')
print('snapshot ' + a.language)
''')
            viewer.chmod(0o700)
            with patch.object(c, 'work_root', return_value=slot), patch.object(
                    c, 'load_campaign', return_value={'reader_languages': ['en', 'ko', 'ja']}), \
                    collection_runs.runtime_scope({}, root / collection_runs.PRODUCT_READS_PATH):
                summary, paths = c.collect_viewer_snapshot_evidence(
                    root, 'small-python', 'A', binary, root / 'runtime', '1' * 32,
                    'a' * 40, 'en', 'en', c.generate_viewer_snapshot)
            collection_runs.register_product_reads(root)
            for path in paths:
                c.register_artifact(root, path)
            c.verify_inventory(root)
            commands = {}
            results = {}
            for command in (root / collection_runs.PRODUCT_READS_PATH).glob('*/process.json'):
                process = c.read_json(command)
                argv = process['command']
                language = argv[argv.index('--language') + 1]
                self.assertNotIn(language, commands)
                commands[language] = argv
                results[language] = process
            self.assertEqual(set(commands), {'en', 'ko', 'ja'})
            self.assertEqual({key: argv[argv.index('--locale') + 1]
                              for key, argv in commands.items()}, {'en': 'en', 'ko': 'ko', 'ja': 'en'})
            for language, row in summary['reader_snapshots'].items():
                expected = 7 if language == failing_language else 0
                self.assertEqual(results[language]['exit_code'], expected)
                self.assertEqual(row['status'], 'failed' if expected else 'passed')
                if not expected:
                    data = (root / row['relative_evidence_path']).read_bytes()
                    self.assertIn(('Complete ' + language).encode(), data)
                    self.assertEqual(row['publication_ids'], ['pub-' + language])
                else:
                    self.assertNotIn('relative_evidence_path', row)
            return summary

    def test_real_recorder_keeps_separate_selected_language_process_evidence(self):
        self.observed_reader_languages()

    def test_real_recorder_keeps_a_language_failure_separate_and_continues(self):
        summary = self.observed_reader_languages('ko')
        self.assertEqual(summary['reader_snapshots']['ja']['status'], 'passed')

    def test_reader_scope_survives_immutable_campaign_source_checks_and_refuses_forgery(self):
        body = b'<html lang="en"><body data-viewer-mode="snapshot" data-project-id="p" data-requested-language="en"><article data-reader-publication="pub">Complete body</article></body></html>'
        binding = {'bytes':len(body), 'sha256':ops.digest(body)}
        origin = {'kind':'evidence_set_member', 'path':'reader.html', **binding,
                  'requested_language':'en', 'ui_locale':'en', 'publication_ids':['pub']}
        navigation = {'requested_language':'en', 'project_id':'p', 'candidate_head':'a'*40,
            'reader_languages':['en'], 'reader_snapshots':{'en':{'status':'passed',
                'requested_language':'en', 'locale':'en', 'relative_evidence_path':'reader.html',
                'publication_ids':['pub'], **binding}}}
        raw_navigation = ops.encoded(navigation)
        nav_binding = {'bytes':len(raw_navigation), 'sha256':ops.digest(raw_navigation)}
        index = {'samples':[{'sample_id':'w', 'project_id':'p', 'work_item_id':'work'}],
            'journey_samples':[{'sample_id':'j', 'represented_work_sample_ids':['w'], 'reader_languages':['en']}],
            'evidence':{'reader':{'sample_id':'j', 'surface':'viewer_snapshot', 'path':'copied-reader.html',
                'locale':'en', 'origin':origin, **binding},
                'navigation':{'sample_id':'j', 'surface':'viewer_navigation_machine', 'path':'nav.json',
                    'origin':{'kind':'evidence_set_member', 'path':'nav.json', **nav_binding}, **nav_binding}}}
        contents = {'copied-reader.html':body, 'nav.json':raw_navigation}
        manifest = {'work_evidence':[{'work_slot_id':'w','work_item_id':'work','project_id':'p'}],
            'journey_final_evidence':[{'journey_id':'j'}],
            'artifacts':{'reader.html':binding, 'nav.json':nav_binding}}
        ops.verify_reader_snapshot_scope(index,contents,'a'*40)
        ops.verify_campaign_work_scope(index,manifest)
        for mutation in ['language','locale','publications','missing_metadata','inventory','foreign_project','substitution','html']:
            changed=copy.deepcopy(index);data=dict(contents);nav=copy.deepcopy(navigation)
            if mutation=='language':changed['evidence']['reader']['origin']['requested_language']='ko'
            elif mutation=='locale':changed['evidence']['reader']['locale']='ko'
            elif mutation=='publications':changed['evidence']['reader']['origin']['publication_ids']=['foreign']
            elif mutation=='missing_metadata':del changed['evidence']['reader']['origin']['requested_language']
            elif mutation=='inventory':changed['journey_samples'][0]['reader_languages']=[]
            elif mutation=='foreign_project':nav['project_id']='foreign'
            elif mutation=='substitution':nav['reader_snapshots']['en']['status']='failed'
            else:data['copied-reader.html']=body.replace(b'data-requested-language="en"', b'data-requested-language="ko"')
            data['nav.json']=ops.encoded(nav)
            with self.subTest(mutation=mutation), self.assertRaises(ValueError):
                ops.verify_reader_snapshot_scope(changed,data,'a'*40)
        bad=copy.deepcopy(manifest);bad['artifacts']['reader.html']['sha256']='f'*64
        with self.assertRaisesRegex(ValueError,'immutable campaign evidence'):
            ops.verify_campaign_work_scope(index,bad)

    def test_languages_are_explicit_independent_and_never_paths(self):
        import reading_surfaces as reader
        self.assertEqual(reader.languages('en',None,['en','ko']),['en','ko'])
        self.assertEqual(reader.languages('en',['ko','ja'],['en']),['ko','ja'])
        self.assertNotIn('/', reader.basename('../../ja'))
        for invalid in ([],['en','en'],[True],[' '],['x'*129]):
            with self.assertRaises(ValueError):reader.languages('en',invalid,[])
        body=b'<html lang="en"><body data-viewer-mode="snapshot" data-project-id="p" data-requested-language="ja"></body></html>'
        observed=reader.inspect(body,'p','ja','en')
        self.assertEqual(observed['publication_ids'],[])
        self.assertFalse(observed['semantic_quality_verified'])
        for args in [('foreign','ja','en'),('p','ko','en'),('p','ja','ko')]:
            with self.assertRaises(ValueError):reader.inspect(body,*args)

    def test_collector_keeps_whole_selected_language_documents_and_exact_publications(self):
        import reading_surfaces as reader
        with tempfile.TemporaryDirectory() as temporary:
            root=Path(temporary);slot=root/'slots/sample';(slot/'evidence').mkdir(parents=True)
            project='1'*32;calls=[]
            def snapshotter(binary,runtime,project,destination,locale,language):
                calls.append((locale,language))
                content=''.join('<article data-reader-publication="'+kind+'-'+language+'"><h2>'+kind+'</h2><table><tr><td>complete row '+language+'</td></tr></table><pre>exact code</pre></article>' for kind in ('repository','work','decision'))
                destination.write_text('<html lang="'+locale+'"><body data-viewer-mode="snapshot" data-project-id="'+project+'" data-requested-language="'+language+'">'+content+'</body></html>')
                return {'status':'passed'}
            with patch.object(c,'work_root',return_value=slot),patch.object(c,'load_campaign',return_value={'reader_languages':['en','ko','ja']}):
                summary,paths=c.collect_viewer_snapshot_evidence(root,'small-python','A',root/'bin',root/'runtime',project,'a'*40,'en','en',snapshotter)
            self.assertEqual(calls,[('en','en'),('ko','ko'),('en','ja')])
            self.assertEqual(len(paths),4)
            for language,row in summary['reader_snapshots'].items():
                data=(root/row['relative_evidence_path']).read_bytes()
                self.assertEqual(row['sha256'],ops.digest(data))
                self.assertEqual(len(row['publication_ids']),3)
                for kind in ('repository','work','decision'):
                    self.assertIn((kind+'-'+language).encode(),data)
                self.assertIn(('complete row '+language).encode(),data)
                self.assertIn(b'exact code',data)
                self.assertEqual(reader.inspect(data,project,language,row['locale'])['publication_ids'],row['publication_ids'])

    def test_swapped_language_is_integrity_failure_and_unavailable_language_stays_missing(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=Path(temporary);slot=root/'slots/sample';(slot/'evidence').mkdir(parents=True)
            project='1'*32
            def wrong(binary,runtime,project,destination,locale,language):
                return fixtures.snapshotter(binary,runtime,project,destination,locale,'en')
            with patch.object(c,'work_root',return_value=slot),patch.object(c,'load_campaign',return_value={'reader_languages':['en','ko']}):
                with self.assertRaisesRegex(c.CampaignError,'integrity rejected'):
                    c.collect_viewer_snapshot_evidence(root,'small-python','A',root/'bin',root/'runtime',project,'a'*40,'en','en',wrong)
            self.assertFalse((slot/'viewer-snapshot-summary.json').exists())
            def missing(binary,runtime,project,destination,locale,language):
                return {'status':'failed','basis':'selected publication unavailable'} if language=='ko' else fixtures.snapshotter(binary,runtime,project,destination,locale,language)
            with patch.object(c,'work_root',return_value=slot),patch.object(c,'load_campaign',return_value={'reader_languages':['en','ko']}):
                summary,_=c.collect_viewer_snapshot_evidence(root,'small-python','A',root/'bin',root/'runtime',project,'a'*40,'en','en',missing)
            self.assertEqual(summary['reader_snapshots']['ko']['status'],'failed')
            self.assertNotIn('relative_evidence_path',summary['reader_snapshots']['ko'])

class CodeEvidenceTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix='volicord-review-code-')
        self.addCleanup(self.temporary.cleanup)
        self.repo = Path(self.temporary.name) / 'source'
        self.repo.mkdir()
        self.git('init', '-q')
        (self.repo / 'src').mkdir()
        (self.repo / 'src/value.py').write_text('VALUE = 1\n')
        self.before = self.commit('before')
        (self.repo / 'src/value.py').write_text('VALUE = 2\n')
        (self.repo / 'src/설명.txt').write_text('중단 원인\n')
        self.after = self.commit('after')
        self.sample = 'journey-small-python-work-a'
        self.journey = 'journey-small-python'
        self.candidate, self.evidence_sha = 'a' * 40, 'b' * 64
        paths = ['src/value.py', 'src/설명.txt']
        commit = {'revision': self.after, 'parents': [self.before], 'paths': paths}
        native = {'kind': 'dogfood_journey_git_observations', 'schema_version': 1,
            'journey_id': self.journey, 'observation': {
                'commits': {'state': 'computed', 'commits': [commit]},
                'session_git_observations': [{'session_slot_id': self.sample + '-start',
                    'commits_to_next_observation': {'state': 'computed', 'commits': [commit]}}]}}
        data = ops.encoded(native)
        self.native_id = self.journey + '-git-observations'
        self.contents = {'evidence/native-git.json': data}
        self.index = {'samples': [{'sample_id': self.sample, 'journey_id': self.journey,
            'work_item_id': 'c' * 32, 'project_id': 'd' * 32, 'authority_evidence': {}}],
            'evidence': {self.native_id: {'path': 'evidence/native-git.json',
                'bytes': len(data), 'sha256': ops.digest(data), 'surface': 'repository_state',
                'sample_id': self.journey, 'sample_ids': [self.journey, self.sample],
                'origin': {'kind': 'evidence_set_member', 'path': 'native/git.json',
                    'bytes': len(data), 'sha256': ops.digest(data)}}}}
        self.binding = {'candidate_head': self.candidate, 'evidence_set': {'sha256': self.evidence_sha}}

    def git(self, *args):
        return subprocess.check_output(['git', '-c', 'core.hooksPath=/dev/null',
            '-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.invalid', *args],
            cwd=self.repo, stderr=subprocess.DEVNULL).decode().strip()

    def commit(self, message):
        self.git('add', '.')
        self.git('commit', '-qm', message)
        return self.git('rev-parse', 'HEAD')

    def prepared(self):
        index, contents = copy.deepcopy(self.index), dict(self.contents)
        selected = code.create(index, contents, [self.sample + '=' + str(self.repo)],
            self.candidate, self.evidence_sha)
        for identity, data, sample, origin, suffix in selected:
            path = 'evidence/' + identity + suffix
            contents[path] = data
            pointers, count = ops.locators(data)
            index['evidence'][identity] = {'path': path, 'bytes': len(data),
                'sha256': ops.digest(data), 'surface': 'repository_state', 'sample_id': sample,
                'sample_ids': [sample], 'origin': origin, 'locators': pointers,
                'line_count': count, 'locale': None}
            if origin['kind'] == code.BODY:
                index['samples'][0]['authority_evidence'][identity] = identity
        code.validate(index, contents, self.binding)
        return index, contents

    def witness(self, index, contents, revision=None):
        identity = next(i for i, e in index['evidence'].items()
            if e['origin']['kind'] == code.WITNESS
            and (revision is None or i.endswith(revision)))
        path = index['evidence'][identity]['path']
        return identity, path, json.loads(contents[path])

    def test_complete_before_after_text_and_absence_survive_original_removal(self):
        index, contents = self.prepared()
        _, _, before = self.witness(index, contents, self.before)
        self.assertEqual(before['files']['src/설명.txt'], {'state': 'absent'})
        bodies = [contents[e['path']] for e in index['evidence'].values()
            if e['origin']['kind'] == code.BODY]
        self.assertCountEqual(bodies, [b'VALUE = 1\n', b'VALUE = 2\n', '중단 원인\n'.encode()])
        shutil.rmtree(self.repo)
        with patch('subprocess.Popen', side_effect=AssertionError('original Git forbidden')):
            code.validate(index, contents, self.binding)

    def test_rehashed_code_body_cannot_replace_git_blob(self):
        index, contents = self.prepared()
        _, path, witness = self.witness(index, contents, self.after)
        file = witness['files']['src/value.py']
        identity = file['artifact_id']
        entry = index['evidence'][identity]
        body = b'VALUE = 999\n'
        contents[entry['path']] = body
        entry.update(bytes=len(body), sha256=ops.digest(body))
        file.update(bytes=len(body), sha256=ops.digest(body))
        contents[path] = ops.encoded(witness)
        with self.assertRaisesRegex(ValueError, 'source body identity'):
            code.validate(index, contents, self.binding)

    def test_missing_source_path_and_extra_tree_are_rejected(self):
        index, contents = self.prepared()
        _, path, value = self.witness(index, contents)
        value['files'].pop('src/value.py')
        contents[path] = ops.encoded(value)
        with self.assertRaises(ValueError):
            code.validate(index, contents, self.binding)
        index, contents = self.prepared()
        _, path, value = self.witness(index, contents)
        raw = b'100644 unused\0' + bytes.fromhex('1' * 40)
        value['trees'][code_git.oid('tree', raw)] = base64.b64encode(raw).decode()
        contents[path] = ops.encoded(value)
        with self.assertRaisesRegex(ValueError, 'unrelated source tree'):
            code.validate(index, contents, self.binding)

    def test_omitted_before_boundary_and_authority_alias_are_rejected(self):
        index, contents = self.prepared()
        identity, path, value = self.witness(index, contents, self.before)
        for file in value['files'].values():
            if file['state'] == 'present':
                body_id = file['artifact_id']
                contents.pop(index['evidence'].pop(body_id)['path'])
                index['samples'][0]['authority_evidence'].pop(body_id)
        index['evidence'].pop(identity)
        contents.pop(path)
        with self.assertRaisesRegex(ValueError, 'boundary omitted'):
            code.validate(index, contents, self.binding)
        index, contents = self.prepared()
        index['samples'][0]['authority_evidence'].clear()
        with self.assertRaisesRegex(ValueError, 'authority alias'):
            code.validate(index, contents, self.binding)

    def test_foreign_candidate_revision_and_work_are_rejected(self):
        for field, replacement in [('candidate_head', 'f' * 40),
                ('revision', 'e' * 40), ('sample_id', 'foreign-work')]:
            with self.subTest(field=field):
                index, contents = self.prepared()
                _, path, value = self.witness(index, contents)
                value[field] = replacement
                contents[path] = ops.encoded(value)
                with self.assertRaises(ValueError):
                    code.validate(index, contents, self.binding)

    def test_code_scope_does_not_accept_modified_native_git_evidence(self):
        index, _ = self.prepared()
        origin = self.index['evidence'][self.native_id]['origin']
        manifest = {'work_evidence': [{'work_slot_id': self.sample,
            'work_item_id': 'c' * 32, 'project_id': 'd' * 32}],
            'journey_final_evidence': [],
            'artifacts': {'native/git.json': {k: origin[k] for k in ('bytes', 'sha256')}}}
        ops.verify_campaign_work_scope(index, manifest)
        index['evidence'][self.native_id]['sha256'] = '0' * 64
        index['evidence'][self.native_id]['origin']['sha256'] = '0' * 64
        with self.assertRaisesRegex(ValueError, 'immutable campaign'):
            ops.verify_campaign_work_scope(index, manifest)

    def test_explicit_selection_and_pre_read_bounds(self):
        with patch('subprocess.Popen', side_effect=AssertionError('no implicit source read')):
            self.assertEqual(code.create(self.index, self.contents, [], self.candidate, self.evidence_sha), [])
        with patch.object(code, 'MAX_BODY_BYTES', 1):
            with self.assertRaisesRegex(ValueError, 'exceeds bound'):
                self.prepared()
        class Process:
            stdout = io.BytesIO(b'x' * 100)
            killed = False
            def poll(self): return None
            def kill(self): self.killed = True
            def wait(self, timeout): return 0
        process = Process()
        reads = []
        original = process.stdout.read
        process.stdout.read = lambda size: (reads.append(size), original(size))[1]
        with patch('subprocess.Popen', return_value=process):
            with self.assertRaisesRegex(ValueError, 'exceeds bound'):
                code.object_read(self.repo, 'blob', 'a' * 40, 8)
        self.assertEqual(reads, [9])
        self.assertTrue(process.killed)

    def test_projected_capture_binds_raw_inventory_without_equating_projection_bytes(self):
        index, _ = self.prepared()
        origin = self.index['evidence'][self.native_id]['origin']
        manifest = {'work_evidence': [{'work_slot_id': self.sample,
            'work_item_id': 'c' * 32, 'project_id': 'd' * 32}],
            'journey_final_evidence': [],
            'artifacts': {'native/git.json': {k: origin[k] for k in ('bytes', 'sha256')},
                'native/rollout.jsonl': {'bytes': 1000, 'sha256': 'e' * 64}}}
        index['evidence']['capture'] = {'surface': 'work_capture', 'bytes': 200,
            'sha256': 'f' * 64, 'origin': {'kind': 'evidence_set_member',
                'path': 'native/rollout.jsonl', 'raw_bytes': 1000, 'raw_sha256': 'e' * 64}}
        ops.verify_campaign_work_scope(index, manifest)
        index['evidence']['capture']['origin']['raw_sha256'] = 'a' * 64
        with self.assertRaisesRegex(ValueError, 'immutable campaign'):
            ops.verify_campaign_work_scope(index, manifest)

    def test_unknown_work_duplicate_request_and_traversal_are_rejected(self):
        for requests in [['unknown=' + str(self.repo)], [self.sample + '=' + str(self.repo)] * 2]:
            with self.subTest(requests=requests), self.assertRaises(ValueError):
                code.create(self.index, self.contents, requests, self.candidate, self.evidence_sha)
        for path in ['../escape.py', '/absolute.py', 'src/../escape.py']:
            index, contents = copy.deepcopy(self.index), dict(self.contents)
            native = json.loads(contents['evidence/native-git.json'])
            native['observation']['commits']['commits'][0]['paths'] = [path]
            native['observation']['session_git_observations'][0]['commits_to_next_observation']['commits'][0]['paths'] = [path]
            contents['evidence/native-git.json'] = ops.encoded(native)
            with self.subTest(path=path), self.assertRaises(ValueError):
                code.create(index, contents, [self.sample + '=' + str(self.repo)], self.candidate, self.evidence_sha)

    def replace_recorded_change(self, revision, parent, paths):
        native = json.loads(self.contents['evidence/native-git.json'])
        change = {'revision': revision, 'parents': [parent], 'paths': paths}
        native['observation']['commits']['commits'] = [change]
        native['observation']['session_git_observations'][0]['commits_to_next_observation']['commits'] = [change]
        self.contents['evidence/native-git.json'] = ops.encoded(native)

    def test_symlink_is_not_followed_as_source_code(self):
        (self.repo / 'src/link.py').symlink_to('value.py')
        revision = self.commit('link')
        self.replace_recorded_change(revision, self.after, ['src/link.py'])
        with self.assertRaisesRegex(ValueError, 'symlink/gitlink'):
            self.prepared()

    def test_existing_sensitive_payload_guard_applies_to_code_bodies(self):
        (self.repo / 'src/value.py').write_text('api_key = "do-not-retain-123456789"\n')
        revision = self.commit('authored guard counterexample')
        self.replace_recorded_change(revision, self.after, ['src/value.py'])
        with self.assertRaises(ValueError):
            self.prepared()



class ProjectionTests(unittest.TestCase):
    def test_retry_source_and_numeric_outcomes_are_available_without_semantic_verdict(self):
        data, metadata = self.project(append_reviewable_execution(synthetic_rollout()))
        value = captures.validate(data)
        facts = [r for r in value['records'] if r['semantic_role'] == 'execution_fact']
        self.assertEqual([r['exit_code'] for r in facts], [1, 0, 0])
        self.assertEqual([r['raw_call_id'] for r in facts],
            ['review-control-failed', 'review-control-retry', 'review-control-source'])
        self.assertEqual(facts[0]['invocation']['value'], {'cmd': 'cargo test --lib'})
        self.assertIn('invariant changed', facts[0]['output']['value'])
        self.assertIn('authored_fixture', facts[-1]['output']['value'])
        self.assertTrue(metadata['semantic_complete'])
        for field in ('exit_code', 'invocation'):
            bad = copy.deepcopy(value)
            fact = next(r for r in bad['records'] if r['semantic_role'] == 'execution_fact')
            if field == 'exit_code': fact[field] = True
            else: fact[field]['value']['cmd'] = 'invented success'
            with self.assertRaises(ValueError): captures.validate(ops.encoded(bad))

    def test_execution_output_limits_do_not_become_empty_successful_streams(self):
        for replacement, state in (({'exit_code': 0}, 'missing'),
                ({'output': 'Warning: truncated output (original token count: 20)\nkept', 'exit_code': 0}, 'truncated'),
                ({'output': '', 'exit_code': None}, 'retained'),
                ({'output': 'actual error text despite malformed status', 'exit_code': True}, 'retained'),
                ({'output': 'access_token=authored-sensitive-529163', 'exit_code': 0}, 'retained')):
            events = append_reviewable_execution(synthetic_rollout())
            event = next(e for e in events if e['payload'].get('type') == 'custom_tool_call_output')
            event['payload']['output'][1]['text'] = json.dumps(replacement)
            projected, _ = self.project(events)
            fact = next(r for r in captures.validate(projected)['records'] if r['semantic_role'] == 'execution_fact')
            self.assertEqual(fact['output_state'], state)
            if 'access_token' in replacement.get('output', ''):
                self.assertEqual(fact['output']['state'], 'omitted')
                self.assertNotIn(b'authored-sensitive', projected)
            if state == 'missing':
                self.assertIsNone(fact['output']['value'])
                self.assertEqual(fact['evidence_state'], 'indeterminate')
            if replacement.get('exit_code') is None:
                self.assertEqual(fact['evidence_state'], 'indeterminate')
            if replacement.get('exit_code') is True:
                self.assertEqual(fact['output']['value'], replacement['output'])
                self.assertIsNone(fact['exit_code'])
                self.assertEqual(fact['evidence_state'], 'indeterminate')
    def page_event(self, page_id=None):
        event = json.loads((Path(__file__).parent / 'fixtures/typed-host-page.json').read_text())
        event['payload']['content'][0]['text'] = ('<external_codex_apps_open_page>'
            + json.dumps({'page_id': page_id}) + '</external_codex_apps_open_page>')
        return event

    def project(self, events=None, *, role="start", data=None, origin=None):
        data = data if data is not None else rollout_bytes(events or synthetic_rollout())
        origin = origin or {"kind": "evidence_set_member", "path": "slots/fixture/evidence/" + role + ".rollout.jsonl",
            "raw_bytes": len(data), "raw_sha256": ops.digest(data)}
        return captures.project(data, origin=origin, role=role, session_id="fixture-session",
            candidate_head="a" * 40, evidence_set_sha256="b" * 64)

    def test_complete_work_resume_distinct_identity_and_reproducible_projection(self):
        for role in ("start", "resume"):
            with self.subTest(role=role):
                data, metadata = self.project(role=role)
                value = captures.validate(data)
                self.assertEqual(value["role"], role)
                self.assertTrue(metadata["semantic_complete"])
                self.assertEqual(metadata["semantic_omission_count"], 0)
                self.assertEqual(value["origin"]["raw_bytes"], len(rollout_bytes(synthetic_rollout())))
                self.assertEqual(value["origin"]["raw_sha256"], ops.digest(rollout_bytes(synthetic_rollout())))
                self.assertNotEqual(metadata["review_sha256"], value["origin"]["raw_sha256"])
                self.assertEqual(metadata["review_bytes"], len(data))
                self.assertEqual(self.project(role=role), (data, metadata))
                texts = [r["body"]["value"] for r in value["records"] if r["semantic_role"] in captures.SEMANTIC_ROLES]
                self.assertIn("Please inspect the integration boundary.", texts)
                self.assertIn({"text": "I inspected the boundary and validation passed.", "questions": None}, texts)
                agent = next(r for r in value["records"] if r["semantic_role"] == "agent_message")
                self.assertEqual(agent["source_sequences"], [3, 4])

    def test_current_agent_text_transport_rejects_unsupported_content(self):
        for content in ([{"type": "Image", "text": "untrusted content"}],
                        [{"type": "Text", "text": {"unexpected": "body"}}]):
            with self.subTest(content=content):
                events = synthetic_rollout()
                events[3]["payload"]["item"]["content"] = content
                with self.assertRaisesRegex(ValueError, "unsupported review agent message content"):
                    self.project(events)

    def test_agent_question_presentations_preserve_free_text_and_choices(self):
        questions = [
            {"title": "Which local trade-off matters to you?", "options": None},
            {"title": "Which report should we show?", "options": ["Compact", "Detailed"]},
        ]
        events = synthetic_rollout()
        events[3]["payload"]["item"]["questions"] = questions
        projected, metadata = self.project(events)
        self.assertTrue(metadata["semantic_complete"])
        value = captures.validate(projected)
        agent = next(r for r in value["records"] if r["semantic_role"] == "agent_message")
        self.assertEqual(agent["source_sequences"], [3, 4])
        self.assertEqual(agent["body"]["value"]["questions"], questions)

    def test_agent_question_presentations_reject_invalid_raw_and_rehashed_bodies(self):
        for questions in ([], [{"title": "Question"}],
                          [{"title": "Question", "options": "free text"}],
                          [{"title": "Question", "options": [None]}],
                          [{"title": "Question", "options": ["Choice"] * 257}]):
            with self.subTest(questions=questions):
                events = synthetic_rollout()
                events[3]["payload"]["item"]["questions"] = questions
                with self.assertRaisesRegex(ValueError, "unsupported review question presentation"):
                    self.project(events)

                projected, _ = self.project()
                value = json.loads(projected)
                agent = next(r for r in value["records"] if r["semantic_role"] == "agent_message")
                agent["body"] = captures.body_projection({
                    "text": agent["body"]["value"]["text"], "questions": questions})
                with self.assertRaisesRegex(ValueError, "invalid projected agent body"):
                    captures.validate(ops.encoded(value))

    def test_daemon_recovery_context_requires_current_host_binding(self):
        body = ('<codex_internal_context source="daemon_recovery">\n'
                'Synthetic host recovery instructions.\n</codex_internal_context>')
        event = {"type": "response_item", "payload": {"type": "message", "role": "user",
            "content": [{"type": "input_text", "text": body}],
            "internal_chat_message_metadata_passthrough": {"turn_id": "fixture-turn",
                "content_item_kinds": ["daemon_recovery.internal_context"]}}}
        events = synthetic_rollout()
        events.insert(3, event)
        projected, metadata = self.project(events)
        self.assertTrue(metadata["semantic_complete"])
        self.assertNotIn(body.encode(), projected)
        self.assertEqual(json.loads(projected)["excluded_records"][1],
                         {"sequence": 3, "reason": "non_semantic_by_design"})
        for key, value in (("turn_id", "unknown-turn"), ("content_item_kinds", ["user"])):
            invalid = copy.deepcopy(events)
            invalid[3]["payload"]["internal_chat_message_metadata_passthrough"][key] = value
            with self.assertRaisesRegex(ValueError, "unnormalized review user interaction"):
                self.project(invalid)
        invalid = copy.deepcopy(events)
        invalid[3]["payload"]["content"][0]["text"] = "Actual unbound user response."
        with self.assertRaisesRegex(ValueError, "unnormalized review user interaction"):
            self.project(invalid)

    def test_typed_null_page_is_bounded_host_exclusion(self):
        events = synthetic_rollout()
        events.insert(3, self.page_event())
        data, metadata = self.project(events)
        value = captures.validate(data)
        page = value['host_metadata'][0]
        self.assertEqual(page, {'sequence': 3, 'event_type': 'response_item', 'message_type': 'message',
            'message_id': 'fixture-page-message', 'turn_id': 'fixture-turn', 'selection': 'none',
            'content_item_kind': 'additional_content.codex_apps_open_page'})
        self.assertIn({**page, 'reason': 'host_page_no_selection'}, value['excluded_records'])
        self.assertTrue(metadata['semantic_complete'])
        self.assertEqual(len([r for r in value['records'] if r['semantic_role'] == 'user_turn']), 1)
        # Rehashed inner metadata must retain its closed type and partition.
        for change in ('delete', 'reclassify', 'foreign_turn'):
            bad = copy.deepcopy(value)
            entry = next(p for p in bad['excluded_records'] if p['sequence'] == 3)
            if change == 'delete':
                bad['excluded_records'].remove(entry)
            elif change == 'reclassify':
                entry.clear(); entry.update(sequence=3, reason='non_semantic_by_design')
            else:
                entry['turn_id'] = 'foreign-turn'
            with self.assertRaises(ValueError):
                captures.validate(ops.encoded(bad))

    def test_selected_page_preserves_only_bounded_identity(self):
        events = synthetic_rollout()
        events.insert(3, self.page_event('fixture-selected-page'))
        data, metadata = self.project(events)
        value = captures.validate(data)
        context = next(r for r in value['records'] if r['semantic_role'] == 'host_context')
        self.assertEqual(context['body']['value'], {'page_id': 'fixture-selected-page'})
        self.assertEqual(context['source_sequences'], [3])
        self.assertEqual(value['host_metadata'][0]['selection'], 'selected')
        self.assertTrue(metadata['semantic_complete'])
        events[3] = self.page_event('access_token=synthetic-sensitive-page-529163')
        _, metadata = self.project(events)
        self.assertFalse(metadata['semantic_complete'])

    def test_page_markup_without_host_typing_never_excludes_user_text(self):
        tag = self.page_event()['payload']['content'][0]['text']
        for text in (tag, 'Please explain this literal tag: ' + tag):
            events = synthetic_rollout(user=text)
            response = self.page_event()
            del response['payload']['internal_chat_message_metadata_passthrough']['content_item_kinds']
            response['payload']['content'][0]['text'] = text
            events.insert(3, response)
            data, _ = self.project(events)
            value = captures.validate(data)
            self.assertEqual(value['host_metadata'], [])
            self.assertIn(text, [r['body']['value'] for r in value['records']
                                if r['semantic_role'] == 'user_turn'])
        events = synthetic_rollout()
        response = self.page_event()
        del response['payload']['internal_chat_message_metadata_passthrough']['content_item_kinds']
        events.insert(3, response)
        with self.assertRaisesRegex(ValueError, 'unnormalized review user interaction'):
            self.project(events)
        events = synthetic_rollout(user=tag)
        events.insert(3, self.page_event())
        with self.assertRaisesRegex(ValueError, 'conflicts with actual user evidence'):
            self.project(events)

    def test_malformed_foreign_and_unsupported_page_metadata_fail_closed(self):
        base = self.page_event()
        variants = []
        for key, value in (('turn_id', 'foreign-turn'),
                           ('content_item_kinds', ['additional_content.unsupported']),
                           ('content_item_kinds', [captures.PAGE_CONTENT_KIND, 'user'])):
            event = copy.deepcopy(base)
            event['payload']['internal_chat_message_metadata_passthrough'][key] = value
            variants.append(event)
        for text in ('<external_codex_apps_open_page>{broken}</external_codex_apps_open_page>',
                     '<external_codex_apps_open_page>{"page_id":null,"extra":1}</external_codex_apps_open_page>',
                     '<external_codex_apps_open_page>{"page_id":null,"page_id":"duplicate"}</external_codex_apps_open_page>',
                     '<external_codex_apps_open_page>{"page_id":42}</external_codex_apps_open_page>',
                     '<external_codex_apps_open_page>{"page_id":""}</external_codex_apps_open_page>',
                     'Actual user prose ' + base['payload']['content'][0]['text']):
            event = copy.deepcopy(base)
            event['payload']['content'][0]['text'] = text
            variants.append(event)
        for key, value in (('role', 'assistant'), ('type', 'other')):
            event = copy.deepcopy(base); event['payload'][key] = value; variants.append(event)
        event = copy.deepcopy(base); event['type'] = 'event_msg'; variants.append(event)
        variants.extend(self.page_event(identity) for identity in ('x' * 257, 'page\x7f', 'page\x85'))
        # Known but inactive turn cannot authorize metadata in the current turn.
        for event in variants:
            with self.subTest(event=event):
                events = synthetic_rollout(); events.insert(3, event)
                with self.assertRaises(ValueError):
                    self.project(events)
        events = synthetic_rollout()
        events.insert(3, {'type': 'event_msg', 'payload': {'type': 'task_started', 'turn_id': 'other-turn'}})
        events.insert(4, base)
        with self.assertRaises(ValueError):
            self.project(events)

    def test_page_metadata_adjacent_to_setup_and_daemon_recovery(self):
        events = synthetic_rollout()
        setup = {'type': 'response_item', 'payload': {'type': 'message', 'role': 'user',
            'content': [{'type': 'input_text', 'text': '<environment_context>synthetic setup</environment_context>'}]}}
        recovery = {'type': 'response_item', 'payload': {'type': 'message', 'role': 'user',
            'content': [{'type': 'input_text', 'text': '<codex_internal_context source="daemon_recovery">\nSynthetic recovery.\n</codex_internal_context>'}],
            'internal_chat_message_metadata_passthrough': {'turn_id': 'fixture-turn',
                'content_item_kinds': ['daemon_recovery.internal_context']}}}
        events[3:3] = [setup, self.page_event(), recovery]
        data, metadata = self.project(events)
        value = captures.validate(data)
        self.assertEqual(value['host_metadata'][0]['sequence'], 4)
        self.assertTrue(metadata['semantic_complete'])
        invalid = copy.deepcopy(events)
        invalid[5]['payload']['internal_chat_message_metadata_passthrough']['turn_id'] = 'foreign-turn'
        with self.assertRaises(ValueError):
            self.project(invalid)

    def test_nonsemantic_payloads_are_excluded_without_literal_allowlisting(self):
        # Synthetic values are deliberately varied; no real campaign literal is stored.
        for spelling in ("fixture-output-value-381957", "different-fixture-value-964201"):
            events = synthetic_rollout()
            secret = "access_token=" + spelling
            for envelope, payload in (
                ("response_item", {"type": "function_call_output", "call_id": "generic-tool", "output": secret}),
                ("response_item", {"type": "message", "role": "developer", "content": [{"type": "input_text", "text": secret}]}),
                ("response_item", {"type": "reasoning", "encrypted_content": secret}),
                ("event_msg", {"type": "item_completed", "item": {"type": "CommandExecution", "stdout": secret}}),
            ):
                events.insert(-1, {"type": envelope, "payload": payload})
            data, metadata = self.project(events)
            self.assertNotIn(spelling.encode(), data)
            self.assertTrue(metadata["semantic_complete"])
            self.assertGreater(metadata["non_semantic_omission_count"], 0)
            ops.require_review_artifact_safe(data)

    def test_sensitive_user_and_agent_bodies_are_omitted_with_safe_provenance(self):
        for role in ("user", "agent"):
            secret = "access_token=synthetic-sensitive-value-529163"
            events = synthetic_rollout(**{role: secret})
            data, metadata = self.project(events)
            value = captures.validate(data)
            self.assertNotIn(b"synthetic-sensitive-value-529163", data)
            self.assertFalse(metadata["semantic_complete"])
            self.assertEqual(metadata["semantic_omission_count"], 1)
            omitted = next(r for r in value["records"] if r.get("body", {}).get("state") == "omitted")
            self.assertEqual(omitted["body"]["reason"], "sensitive_payload")
            self.assertIsNone(omitted["body"]["value"])
            self.assertGreater(omitted["body"]["source_body_bytes"], 0)
            self.assertEqual(len(omitted["body"]["source_body_sha256"]), 64)
            self.assertIn("turn_id", omitted)
            self.assertIn("sequence", omitted)

    def test_question_operation_interruption_and_resume_coordinates_are_preserved(self):
        events = synthetic_rollout()
        events.insert(3, {"type": "response_item", "payload": {"type": "function_call",
            "name": "request_user_input_async", "call_id": "fixture-question",
            "arguments": json.dumps({"questions": [{"title": "Which behavior should apply?", "options": ["Preserve", "Change"]}]}),
            "internal_chat_message_metadata_passthrough": {"turn_id": "fixture-turn"}}})
        events.insert(4, {"type": "response_item", "payload": {"type": "function_call_output",
            "call_id": "fixture-question", "output": json.dumps({"accepted": True}),
            "internal_chat_message_metadata_passthrough": {"turn_id": "fixture-turn"}}})
        events[-1]["payload"]["type"] = "turn_aborted"
        events.extend([
            {"type": "event_msg", "payload": {"type": "task_started", "turn_id": "resumed-turn"}},
            {"type": "event_msg", "payload": {"type": "user_message", "client_id": "response-client", "message": "Preserve the behavior."}},
            {"type": "event_msg", "payload": {"type": "context_compacted"}},
            {"type": "event_msg", "payload": {"type": "task_completed", "turn_id": "resumed-turn"}},
        ])
        data, metadata = self.project(events, role="resume")
        self.assertTrue(metadata["semantic_complete"])
        records = json.loads(data)["records"]
        question = next(r for r in records if r["semantic_role"] == "question_request")
        self.assertEqual(question["body"]["value"], [{"title": "Which behavior should apply?", "options": ["Preserve", "Change"]}])
        self.assertEqual(question["call_id"], "fixture-question")
        self.assertEqual(question["source_sequences"], [3, 4])
        self.assertTrue(any(r["semantic_role"] == "turn_terminal" and r["state"] == "interrupted" for r in records))
        self.assertTrue(any(r["semantic_role"] == "context_compacted" for r in records))
        self.assertTrue(any(r["semantic_role"] == "user_turn" and r["turn_id"] == "resumed-turn" for r in records))
        rejected = copy.deepcopy(events[3:5])
        rejected[0]["payload"].update(call_id="rejected",
            arguments=json.dumps({"questions": [{"question": "undelivered-private-draft"}]}))
        rejected[1]["payload"].update(call_id="rejected",
            output="failed to parse function arguments: unknown field `question`, expected `title` or `options` at line 1 column 42")
        retry = [*events[:3], *rejected, *events[3:]]
        data, metadata = self.project(retry, role="resume")
        self.assertTrue(metadata["semantic_complete"])
        self.assertNotIn(b"undelivered-private-draft", data)
        self.assertEqual([r["call_id"] for r in captures.validate(data)["records"]
                          if r["semantic_role"] == "question_request"], ["fixture-question"])
        for changed in (
            [*retry[:4], *retry[5:]],
            [*retry[:5], copy.deepcopy(retry[4]), *retry[5:]],
            [*retry[:4], {**retry[4], "payload": {**retry[4]["payload"],
                "output": '{"accepted":true}'}}, *retry[5:]],
        ):
            with self.assertRaisesRegex(ValueError, "unsupported review question request transport"):
                self.project(changed, role="resume")
        path = Path(__file__).with_name("fixtures") / "current-codex-mcp-completion.jsonl"
        raw = path.read_bytes()
        capture = codex_events.parse_codex_capture(raw)
        projected, _ = captures.project(raw, origin={"kind": "evidence_set_member", "path": "fixture.jsonl",
            "raw_bytes": len(raw), "raw_sha256": ops.digest(raw)}, role="start", session_id=capture.session_id,
            candidate_head="a" * 40, evidence_set_sha256="b" * 64)
        operations = [r for r in json.loads(projected)["records"] if r["semantic_role"] == "volicord_operation"]
        self.assertEqual(len(operations), len(capture.tool_calls))
        for record, call in zip(operations, capture.tool_calls):
            self.assertEqual((record["sequence"], record["completion_sequence"], record["turn_id"], record["call_id"], record["operation"], record["outcome"]),
                (call.sequence, call.completion_sequence, call.turn_id, call.call_id, call.operation, call.outcome))

    def test_normalized_execution_facts_retain_available_command_and_output_bodies(self):
        path = Path(__file__).with_name("fixtures") / "current-codex-execution-evidence.jsonl"
        raw = path.read_bytes()
        capture = codex_events.parse_codex_capture(raw)
        projected, metadata = captures.project(raw, origin={"kind": "evidence_set_member", "path": "execution-fixture.jsonl",
            "raw_bytes": len(raw), "raw_sha256": ops.digest(raw)}, role="start", session_id=capture.session_id,
            candidate_head="a" * 40, evidence_set_sha256="b" * 64)
        facts = [r for r in json.loads(projected)["records"] if r["semantic_role"] == "execution_fact"]
        self.assertTrue(facts)
        self.assertEqual(len(facts), len(capture.commands))
        self.assertTrue(metadata["semantic_complete"])
        for fact, command in zip(facts, capture.commands):
            self.assertEqual(fact["command_role"], codex_events.command_role(command.parsed_command))
            self.assertEqual(fact["exit_code"], command.exit_code)
            self.assertEqual(fact["normalized_command_sha256"], ops.digest(ops.encoded(command.parsed_command)))
            self.assertEqual(fact["invocation"]["value"], command.parsed_command)
            self.assertEqual(fact["output"]["value"], command.output if command.output_state in {"retained", "truncated"} else None)

    def test_execution_projection_distinguishes_absence_failure_and_unsupported(self):
        source = Path(__file__).with_name('fixtures') / 'current-codex-execution-evidence.jsonl'
        original = [json.loads(line) for line in source.read_text().splitlines()][:3]
        metadata = {'turn_id': 'sanitized-execution-turn'}
        for code, wrapper, expected in (
                (0, 'text("tools.exec_command in a string");', 'not_observed'),
                (0, 'text(await tools.exec_command({cmd:"cargo test"}));', 'observed'),
                (143, 'text(await tools.exec_command({cmd:"cargo test"}));', 'observed'),
                (0, 'const r=await tools.exec_command({cmd:"private-command"});store("private",r);text(r.output);', 'limited')):
            events = original + [
                {'type': 'response_item', 'payload': {'type': 'custom_tool_call', 'name': 'exec', 'status': 'completed',
                    'call_id': 'coverage-test', 'input': wrapper, 'internal_chat_message_metadata_passthrough': metadata}},
                {'type': 'response_item', 'payload': {'type': 'custom_tool_call_output', 'call_id': 'coverage-test',
                    'output': [{'type': 'input_text', 'text': 'Script completed\nWall time 0.1 seconds\nOutput:\n'},
                        {'type': 'input_text', 'text': json.dumps({'output': 'private-output', 'exit_code': code})}],
                    'internal_chat_message_metadata_passthrough': metadata}}]
            raw = ''.join(json.dumps(event) + '\n' for event in events).encode()
            capture = codex_events.parse_codex_capture(raw)
            projected, _ = captures.project(raw, origin={'kind': 'evidence_set_member', 'path': 'fixture.jsonl',
                'raw_bytes': len(raw), 'raw_sha256': ops.digest(raw)}, role='start', session_id=capture.session_id,
                candidate_head='a' * 40, evidence_set_sha256='b' * 64)
            value = captures.validate(projected)
            self.assertEqual(value['execution_coverage']['state'], expected)
            self.assertEqual(value['execution_coverage']['failed_command_count'], int(code == 143))
            self.assertEqual(b'private-command' in projected, expected == 'limited')
            self.assertEqual(b'private-output' in projected, expected != 'not_observed')
            corrupted = copy.deepcopy(value)
            corrupted['execution_coverage']['failed_command_count'] = bool(code == 143)
            with self.assertRaisesRegex(ValueError, 'execution coverage counts'):
                captures.validate(ops.encoded(corrupted))
            if expected == 'limited':
                coverage = next(r for r in value['records'] if r['semantic_role'] == 'execution_coverage')
                self.assertEqual(coverage['state'], 'unsupported')
                self.assertEqual(coverage['source_sequences'], [3, 4])
                self.assertIsNone(coverage['observed_call_count'])

    def test_maintained_capture_owners_schema_and_help_agree(self):
        import assertions
        assertions.check_review_capture_contract()

    def test_size_omission_is_explicit_and_semantically_incomplete(self):
        events = synthetic_rollout(agent="safe " * (captures.MAX_BODY_BYTES // 5))
        data, metadata = self.project(events)
        self.assertFalse(metadata["semantic_complete"])
        self.assertIn(b'"body_limit"', data)

    def test_invalid_raw_capture_and_hash_mismatch_fail_closed(self):
        for data in (b"not json", b'{}\n', b'{"type":"session_meta","payload":{}}\n',
                     b'{"type":"session_meta","type":"other","payload":{}}\n'):
            with self.subTest(data=data):
                with self.assertRaises(ValueError):
                    self.project(data=data)
        origin = {"kind": "evidence_set_member", "path": "fixture.jsonl", "raw_bytes": 1, "raw_sha256": "0" * 64}
        with self.assertRaisesRegex(ValueError, "source binding"):
            self.project(origin=origin)
        events = synthetic_rollout()
        events[4]["payload"]["content"][0]["text"] = "Conflicting duplicate message."
        with self.assertRaisesRegex(ValueError, "transports conflict"):
            self.project(events)
        events[2]["payload"].pop("client_id")
        with self.assertRaisesRegex(ValueError, "user interaction"):
            self.project(events)

    def test_retained_sensitive_payload_and_projection_inconsistency_are_rejected(self):
        data, _ = self.project()
        value = json.loads(data)
        agent = next(r for r in value["records"] if r["semantic_role"] == "agent_message")
        agent["body"]["value"]["text"] = "access_token=synthetic-injected-value-718354"
        with self.assertRaisesRegex(ValueError, "sensitive payload"):
            captures.validate(ops.encoded(value))
        value = json.loads(data)
        value["semantic_omission_count"] = 2
        with self.assertRaisesRegex(ValueError, "inconsistency"):
            captures.validate(ops.encoded(value))
        value = json.loads(data)
        value["records"][0]["sequence"] = 10000
        with self.assertRaisesRegex(ValueError, "coordinates"):
            captures.validate(ops.encoded(value))


class ReviewPackageBudgetTests(unittest.TestCase):
    def test_declared_aggregate_is_rejected_before_payload_open(self):
        with tempfile.TemporaryDirectory() as location:
            root = Path(location)
            data = b"x" * 8
            binding = {"bytes": len(data), "sha256": ops.digest(data)}
            metadata = {"preparation.json": binding, "REVIEW.md": binding}
            package = {"kind": "dogfood_qualitative_review_package", "schema_version": 2,
                "package_id": "test", "preparation_sha256": "test"}
            accessed = []

            def read(path, maximum=None):
                accessed.append((path.name, maximum))
                return ops.encoded(package) if path.name == "package.json" else data

            with patch.object(ops, "MAX_PACKAGE_BYTES", 12), patch.object(ops, "MAX_FILE_BYTES", 8):
                for additions in ({"evidence/one": binding, "evidence/two": binding}, {"evidence/one": binding}):
                    package["artifacts"] = {**metadata, **additions}
                    accessed.clear()
                    with self.assertRaisesRegex(ValueError, "package exceeds byte bound"):
                        ops.verified_package_bytes(root, read_member=read)
                    self.assertEqual(accessed, [("package.json", 8)])
                package["artifacts"] = metadata
                accessed.clear()
                with self.assertRaisesRegex(ValueError, "preparation hash mismatch"):
                    ops.verified_package_bytes(root, read_member=read)
                self.assertEqual(accessed, [("package.json", 8), ("preparation.json", 8)])


class WorkflowTests(unittest.TestCase):
    def test_campaign_and_lineage_metadata_reject_duplicate_members(self):
        from evidence_paths import decode_json_object
        path = self.root / "campaign.json"
        original = path.read_bytes()
        duplicate = original.replace(b"{", b'{"candidate_head": "ambiguous",', 1)
        with self.assertRaisesRegex(ValueError, "duplicate JSON member"):
            decode_json_object(duplicate, path)
        try:
            path.write_bytes(duplicate)
            with self.assertRaisesRegex(ValueError, "duplicate JSON member"):
                c.load_evidence_set(self.root)
        finally:
            path.write_bytes(original)

    def test_campaign_and_copied_inventory_require_the_supported_schema(self):
        from campaign_artifacts import verify_inventory
        path = self.root / "evidence-inventory.json"
        original = path.read_bytes()
        try:
            for version in (999, True, None):
                with self.subTest(version=version):
                    value = json.loads(original)
                    value["schema_version"] = version
                    path.write_bytes(ops.encoded(value))
                    with self.assertRaisesRegex(ValueError, "unsupported evidence inventory schema version"):
                        c.load_evidence_set(self.root)
                    with self.assertRaisesRegex(ValueError, "unsupported evidence inventory schema version"):
                        verify_inventory(self.root, value)
        finally:
            path.write_bytes(original)

    def test_retained_collection_inventory_requires_the_supported_schema(self):
        import collection_runs
        import machine_findings
        copied = self.target()
        shutil.copytree(self.root, copied)
        manifest = c.load_evidence_set(self.root)
        run_path = copied / "collection/run.json"
        run = json.loads(run_path.read_bytes())
        name = "source/evidence-inventory.json"
        path = copied / "collection/inputs" / name
        inventory = json.loads(path.read_bytes())
        inventory["schema_version"] = 999
        path.chmod(0o600)
        path.write_bytes(ops.encoded(inventory))
        run["inputs"][name] = collection_runs.binding(path)
        run["run_id"] = machine_findings.digest({key: value for key, value in run.items() if key != "run_id"})
        run_bytes = ops.encoded(run)
        run_path.chmod(0o600)
        run_path.write_bytes(run_bytes)
        manifest["collection_run"] = {"path": "collection/run.json", "run_id": run["run_id"], "sha256": ops.digest(run_bytes)}
        with self.assertRaisesRegex(ValueError, "unsupported evidence inventory schema version"):
            collection_runs.verify_run(copied, manifest)

    def test_selected_language_readers_are_complete_copied_inputs_without_runtime_or_raw(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind='agent', session_id='reader-languages')
        prep, _, package = ops.load_package(target)
        for journey in prep['index']['journey_samples']:
            self.assertEqual(journey['reader_languages'], ['en','ko','ja'])
            readers = [entry for entry in prep['index']['evidence'].values()
                       if entry['surface'] == 'viewer_snapshot' and entry['sample_id'] == journey['sample_id']]
            self.assertEqual({entry['locale'] for entry in readers}, {'en','ko','ja'})
            for entry in readers:
                body = (target / entry['path']).read_text()
                self.assertIn('data-requested-language="'+entry['locale']+'"', body)
                self.assertEqual(entry['origin']['requested_language'], entry['locale'])
                self.assertFalse(any(name.startswith('private-rollouts/') for name in package['artifacts']))
        copied = self.parent / (self._testMethodName+'-copy')
        shutil.copytree(target, copied)
        with patch.object(c, 'load_evidence_set', side_effect=AssertionError('original campaign forbidden')):
            self.assertEqual(ops.load_package(copied)[0]['index'], prep['index'])

    def test_review_load_parses_only_bound_canonical_bytes(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind='agent', session_id='bound-bundle-review')
        prep, _, _ = ops.load_package(target)
        expected = [target / entry['path'] for entry in prep['index']['evidence'].values()
            if entry['surface'] == 'canonical_bundle']
        verified_inputs = [(path, path.read_bytes()) for path in expected]
        parse = ops.codex_events.parse_canonical_bundle
        with (
            patch.object(harness, 'load_canonical_bundle', side_effect=AssertionError('canonical path reopened')),
            patch.object(ops.codex_events, 'parse_canonical_bundle', wraps=parse) as parse_bytes,
        ):
            self.assertEqual(ops.load_package(target)[0], prep)
        self.assertCountEqual([call.args[0] for call in parse_bytes.call_args_list],
            [data for _, data in verified_inputs])

    def test_batch_inspection_shares_only_one_verified_byte_snapshot(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind='agent', session_id='batch-review')
        numbers = [1, 2, 3, 4]
        single_sizes = []
        original = ops._load_package
        def measure(root, **options):
            result = original(root, **options)
            single_sizes.append(sum(map(len, result[3].values())))
            return result
        with patch.object(ops, '_load_package', side_effect=measure) as verify:
            singles = [ops.inspect_agent_criterion(target, n) for n in numbers]
            single_verifications = verify.call_count
        with patch.object(ops, '_load_package', wraps=ops._load_package) as verify:
            batch = ops.inspect_agent_batch(target, numbers)
            self.assertEqual(verify.call_count, 1)
        self.assertEqual(batch['criteria'], singles)
        self.assertEqual(single_verifications, len(numbers))
        self.assertEqual(batch['verification']['verified_file_count'],
            len(json.loads((target / 'package.json').read_bytes())['artifacts']) + 1)
        size = batch['verification']['verified_bytes']
        print(json.dumps({'inspection_measurement': {'criteria': len(numbers),
            'single_full_verifications': single_verifications, 'batch_full_verifications': 1,
            'single_verified_bytes': sum(single_sizes), 'batch_verified_bytes': size,
            'wall_time_comparison': None}}))
        for bad in ([], [1, 1], [True], [0], [9999]):
            with self.assertRaises(ValueError): ops.inspect_agent_batch(target, bad)
        before = snapshot(target)
        cli = subprocess.run(['python3', '-B', str(Path(c.__file__)), 'inspect-agent-review',
            '--review-root', str(target), '--criterion-numbers', '1', '2', '3', '4'],
            capture_output=True, text=True)
        self.assertEqual(cli.returncode, 0, cli.stdout + cli.stderr)
        self.assertEqual(json.loads(cli.stdout), batch)
        self.assertEqual(snapshot(target), before)
        # A later request must not inherit the first request's successful check.
        package = json.loads((target / 'package.json').read_bytes())
        name = next(name for name in package['artifacts'] if name.startswith('evidence/'))
        path = target / name; path.chmod(0o600); path.write_bytes(path.read_bytes() + b' ')
        with self.assertRaisesRegex(ValueError, 'hash mismatch'): ops.inspect_agent_batch(target, numbers)

    def test_record_rechecks_actual_package_and_draft_bytes(self):
        for changed_name in ('package.json', 'draft.json'):
            target = self.parent / (self._testMethodName + changed_name)
            ops.prepare(self.root, target, reviewer_kind='agent', session_id='drift-review')
            insufficient_draft(target)
            original_validate = q.validate_value
            def mutate(*args):
                result = original_validate(*args)
                path = target / changed_name; path.chmod(0o600); path.write_bytes(path.read_bytes() + b' ')
                return result
            with patch.object(q, 'validate_value', side_effect=mutate), self.assertRaisesRegex(ValueError, 'changed during recording'):
                ops.record(target, target / 'draft.json')
            self.assertFalse((target / 'recorded').exists())

    def test_ambiguous_review_judgments_and_receipts_are_rejected(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="agent", session_id="ambiguous-draft")
        draft = target / "draft.json"
        insufficient_draft(target)
        valid = draft.read_bytes()
        needle = b'"assessment": "insufficient_evidence"'
        self.assertIn(needle, valid)
        ambiguous = valid.replace(needle, b'"assessment": "violated", ' + needle, 1)
        draft.write_bytes(ambiguous)
        for action in (
            lambda: ops.inspect_agent_criterion(target, 1),
            lambda: ops.validate(target, draft),
            lambda: ops.record(target, draft),
        ):
            with self.assertRaisesRegex(ValueError, "duplicate JSON member"):
                action()
            self.assertFalse((target / "recorded").exists())
            self.assertEqual(draft.read_bytes(), ambiguous)

        draft.write_bytes(valid)
        ops.record(target, draft)
        preparation, sha, _ = ops.load_package(target)
        receipt_path = target / "recorded/receipt.json"
        retained = target / "recorded/review.json"
        receipt = ops.decode_review_json(receipt_path.read_bytes())
        receipt_path.chmod(0o600)
        retained.chmod(0o600)
        receipt_path.write_bytes(b'{"schema_version":1,' + ops.encoded(receipt).removeprefix(b"{"))
        with self.assertRaisesRegex(ValueError, "duplicate JSON member"):
            ops.recorded_files(target, preparation, sha)
        retained.write_bytes(ambiguous)
        receipt["review_sha256"] = ops.digest(ambiguous)
        receipt_path.write_bytes(ops.encoded(receipt))
        with self.assertRaisesRegex(ValueError, "duplicate JSON member"):
            ops.recorded_files(target, preparation, sha)

    def test_archive_rechecks_snapshot_before_publication(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind='agent', session_id='archive-drift-review')
        insufficient_draft(target); ops.record(target, target / 'draft.json')
        original = ops.recorded_files
        def mutate(*args):
            result = original(*args)
            path = target / 'package.json'; path.chmod(0o600); path.write_bytes(path.read_bytes() + b' ')
            return result
        output = self.parent / (self._testMethodName + '.tar.gz')
        with patch.object(ops, 'recorded_files', side_effect=mutate), self.assertRaisesRegex(ValueError, 'changed during archive'):
            ops.package_review(target, output)
        self.assertFalse(output.exists())

    def test_source_projection_rejects_fresh_hashes_with_invented_source_content(self):
        from review_meaning_self_test import rehash_package
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind='agent', session_id='source-detail-review', include_raw=True)
        prep, _, _ = ops.load_package(target)
        identity = 'journey-volicord-sources'
        entry = prep['index']['evidence'][identity]
        value = json.loads((target / entry['path']).read_bytes())
        row = value['sources'][0]['detail']['value']
        row['locator'] = 'Invented original source content.'
        value['sources'][0]['detail'] = captures.body_projection(row)
        rehash_package(target, identity, ops.encoded(value))
        with self.assertRaisesRegex(ValueError, 'Source detail projection'):
            ops.load_package(target)

    def test_historical_no_decision_scope_survives_copied_package_with_other_work_decision(self):
        target = self.parent / self._testMethodName
        ops.prepare(self.root, target, reviewer_kind="agent", session_id="work-scoped-decision-review", include_raw=True)
        prep, sha, _ = ops.load_package(target)
        manifest = c.load_evidence_set(self.root)
        actual = {w["work_slot_id"]: w for w in manifest["work_evidence"]}
        bundle = prep["index"]["evidence"]["journey-volicord-bundle"]
        self.assertTrue(bundle["decision_ids"])
        self.assertEqual({d["work_item_id"] for d in bundle["decision_scopes"]},
            {actual["journey-volicord-work-b"]["work_item_id"]})
        draft = insufficient_draft(target)
        for work, accepted in (("a", True), ("b", False), ("c", True)):
            cid = f"journey-volicord-work-{work}/interaction/decision_comprehension_when_applicable"
            spec = next(s for s in q.criterion_specs(prep["index"], prep["rubric"]) if s["criterion_id"] == cid)
            a = next(a for a in draft["assessments"] if a["criterion_id"] == cid)
            identities = [f"journey-volicord-work-{work}-start", "journey-volicord-bundle"]
            capture = prep["index"]["evidence"][identities[0]]
            self.assertEqual(capture["projection"]["work_bindings"], [{
                "project_id": actual[spec["sample_id"]]["project_id"],
                "work_item_id": actual[spec["sample_id"]]["work_item_id"]}])
            a.update(assessment="not_applicable", criterion_observations=[], inspected_evidence=identities,
                applicability_reason={"code": "no_user_decision_in_scope", "reasoning": "Authored actual Work scope and canonical explicit Decision scope were inspected."},
                evidence=[{"evidence_id": identity, "locator": prep["index"]["evidence"][identity]["locators"][0],
                    "criterion_id": cid, "relevance": "Actual target Work identity and canonical Decision scope."} for identity in identities])
            if accepted:
                q.validate_assessment(a, spec, prep, set(identities))
            else:
                with self.assertRaisesRegex(ValueError, "target Work or uncertain Decision"):
                    q.validate_assessment(a, spec, prep, set(identities))
        copied = self.parent / (self._testMethodName + "-copy")
        import shutil
        shutil.copytree(target, copied)
        with patch.object(c, "load_evidence_set", side_effect=AssertionError("original Campaign access")):
            self.assertEqual(ops.load_package(copied)[0]["index"], prep["index"])

    @classmethod
    def setUpClass(cls):
        cls.temp = tempfile.TemporaryDirectory()
        cls.parent = Path(cls.temp.name)
        binary = cls.parent / "bin/volicord"
        fixtures.write_fake_binary(binary)
        with patch.object(harness, "git_clean", return_value=True):
            cls.root, raw, bundles = fixtures.prepared_batch(cls.parent, "campaign", binary,
                reader_languages=['en', 'ko', 'ja'], required_reader_locales=['ko'])
            import hashlib
            import explanation_evidence as explanations
            from explanation_evidence_self_test import publish_fixture
            mapped = c.map_batch_rollouts(cls.root, raw)
            candidate = c.load_campaign(cls.root)
            work_id = hashlib.sha256(b'work:volicord:A').hexdigest()[:32]
            project = hashlib.sha256(b'project:volicord').hexdigest()[:32]
            publish_fixture(cls.root, mapped=mapped, candidate=candidate, subject_id=work_id, project_id=project)
            publish_fixture(cls.root, mapped=mapped, candidate=candidate, subject_id=work_id, project_id=project,
                identity='aa' * 16, revision=2)
            canonical = harness.load_canonical_bundle(bundles[c.work_key('volicord', 'B')])
            decision_id = canonical.rows('decisions')[0]['id']
            publish_fixture(cls.root, kind='decision', language='ko', mapped=mapped, candidate=candidate,
                project_id=project, subject_id=decision_id, identity='cc' * 16, before_state='stale')
            def plan_read(binary, runtime, project, args):
                is_read = args[0] in {'status', 'decisions'}
                subject, language = (None, args[2]) if is_read else (args[4], args[6])
                plans = [json.loads(explanations.bound(cls.root, path)) for path in explanations.preparations(cls.root)]
                final = explanations.publication_relations(cls.root)
                selected = next(p for p in plans if (subject is None or p['subject']['identity'] == subject)
                    and p['language'] == language and final[p['identity']]['publication_role'] == 'final')
                if is_read:
                    return json.loads(explanations.bound(cls.root, explanations.entry_path(cls.root, selected['identity']) / 'after.json')), {}
                return {'operation': 'explanation_prepare', 'plan': selected['plan']}, {}
            with patch.object(explanations, 'invoke', side_effect=plan_read):
                c.collect_batch(cls.root, raw, exporter=fixtures.batch_exporter(bundles),
                    documenter=fixtures.documenter, snapshotter=fixtures.snapshotter)
            cls.evaluation_result = c.evaluate_campaign(cls.root)
        cls.evaluation = cls.root / cls.evaluation_result["evaluation"]

    @classmethod
    def tearDownClass(cls):
        cls.temp.cleanup()

    def target(self):
        return self.parent / self._testMethodName

    def test_resource_projection_rejects_rehashed_partial_instance_sampling(self):
        from resource_coverage_self_test import observation, omit
        import machine_findings
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind='agent', session_id='resource-reviewer')
        resource = observation(2, purpose='naturalistic')
        for missing in (False, True):
            if missing: omit(resource)
            data = ops.encoded(resource)
            name = 'evidence/campaign-mcp-resources.json'
            path = target / name
            if path.exists(): path.chmod(0o600)
            path.write_bytes(data)
            preparation = json.loads((target / 'preparation.json').read_bytes())
            pointers, lines = ops.locators(data)
            preparation['index']['evidence']['campaign-mcp-resources'] = {
                'path': name, 'bytes': len(data), 'sha256': ops.digest(data),
                'sample_id': None, 'surface': 'resource_observation', 'locale': None,
                'sample_ids': [], 'origin': {'kind': 'evidence_set_member', 'path': 'resources/observation.json',
                    'bytes': len(data), 'sha256': ops.digest(data)}, 'locators': pointers, 'line_count': lines}
            preparation['package_id'] = machine_findings.digest({'binding': preparation['binding'],
                'index': preparation['index'], 'unavailable_surfaces': preparation['unavailable_surfaces']})
            encoded = ops.encoded(preparation)
            path = target / 'preparation.json'; path.chmod(0o600); path.write_bytes(encoded)
            package = json.loads((target / 'package.json').read_bytes())
            package.update(package_id=preparation['package_id'], preparation_sha256=ops.digest(encoded))
            package['artifacts'][name] = {'bytes': len(data), 'sha256': ops.digest(data)}
            package['artifacts'] = {name: {'bytes': len((target / name).read_bytes()),
                'sha256': ops.digest((target / name).read_bytes())} for name in package['artifacts']}
            path = target / 'package.json'; path.chmod(0o600); path.write_bytes(ops.encoded(package))
            if missing:
                with self.assertRaisesRegex(ValueError, 'running instance lacks tick sample'): ops.load_package(target)
            else: ops.load_package(target)

    def test_collected_lifecycle_and_returned_meaning_reach_review_with_exact_locators(self):
        import review_explanations
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind='agent', session_id='meaning-reviewer', include_raw=True)
        preparation, _, _ = ops.load_package(target)
        lifecycle_entries = [v for v in preparation['index']['evidence'].values() if v['surface'] == 'explanation_lifecycle']
        self.assertEqual(len(lifecycle_entries), 3)
        roles = []
        for entry in lifecycle_entries:
            value = review_explanations.validate((target / entry['path']).read_bytes())
            review_explanations.verify_manifest(value, c.load_evidence_set(self.root))
            roles.append(value['publication']['publication_role'])
            self.assertEqual(entry['origin']['publication_role'], value['publication']['publication_role'])
            self.assertTrue(entry['projection']['semantic_complete'])
            self.assertTrue(any(p['value'].endswith('/paragraphs/0/text') for p in entry['locators']))
            self.assertEqual(value['context']['phase'], 'post_session_steward')
        self.assertEqual(sorted(roles), ['final', 'final', 'historical'])
        work = preparation['index']['evidence'][c.work_key('volicord', 'A') + '-resume']
        captured = captures.validate((target / work['path']).read_bytes())
        actual = next(r for r in captured['records'] if r.get('operation') == 'recall')
        fact = actual['body']['value']['returned_meaning']['value']['selected_work']['answers']['facts'][0]
        self.assertIn('Recorded next action quotation', fact['text'])
        self.assertTrue(any(p['value'].endswith('/recorded_action/recorded_text') for p in work['locators']))

    def test_package_rejects_fresh_hashes_with_corrupted_returned_meaning(self):
        from review_meaning_self_test import rehash_package
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind='agent', session_id='corruption-reviewer', include_raw=True)
        preparation, _, _ = ops.load_package(target)
        identity = c.work_key('volicord', 'A') + '-resume'
        value = json.loads((target / preparation['index']['evidence'][identity]['path']).read_bytes())
        recall = next(v for v in value['records'] if v.get('operation') == 'recall')
        recall['body']['value']['returned_meaning']['value']['next_step'] = 'Corrupted returned continuation'
        recall['body'] = captures.body_projection(recall['body']['value'])
        rehash_package(target, identity, ops.encoded(value))
        with self.assertRaisesRegex(ValueError, 'omissions/consistency changed'):
            ops.load_package(target)

    def test_round_trip_isolated_deterministic_and_append_only(self):
        assert_review_workflow(self.root, self.parent)

    def test_package_rejects_ambiguous_metadata_before_reading_payloads(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="agent", session_id="ambiguous-metadata-control")
        _, _, package = ops.load_package(target)
        package_path = target / "package.json"
        preparation_path = target / "preparation.json"
        original_package = package_path.read_bytes()
        original_preparation = preparation_path.read_bytes()
        for path in (package_path, preparation_path):
            path.chmod(0o600)

        for name, original, invalid, diagnostic in (
            ("package.json", original_package, b'{"schema_version":1,', "duplicate JSON member"),
            ("preparation.json", original_preparation, b'{"schema_version":1,', "duplicate JSON member"),
            ("package.json", original_package, b'{"invalid":NaN,', "non-JSON constant"),
            ("preparation.json", original_preparation, b'{"invalid":NaN,', "non-JSON constant"),
        ):
            with self.subTest(name=name, diagnostic=diagnostic):
                package_path.write_bytes(original_package)
                preparation_path.write_bytes(original_preparation)
                data = invalid + original.removeprefix(b"{")
                (target / name).write_bytes(data)
                expected_reads = ["package.json"]
                if name == "preparation.json":
                    expected_reads.append(name)
                    rebound = copy.deepcopy(package)
                    rebound["preparation_sha256"] = ops.digest(data)
                    rebound["artifacts"][name] = {"bytes": len(data), "sha256": ops.digest(data)}
                    package_path.write_bytes(ops.encoded(rebound))
                opened = []

                def read_member(path, maximum):
                    opened.append(path.relative_to(target).as_posix())
                    return ops.bounded_read(path, maximum)

                with self.assertRaisesRegex(ValueError, diagnostic):
                    ops.verified_package_bytes(target, read_member=read_member)
                self.assertEqual(opened, expected_reads)

    def test_package_rejects_index_inventory_conflicts_before_reading_payloads(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="agent", session_id="review-index-control")
        original, _, inventory = ops.load_package(target)
        for conflict, diagnostic in (
            ("path", "duplicate indexed evidence artifact path"),
            ("bytes", "indexed evidence artifact binding mismatch"),
            ("sha256", "indexed evidence artifact binding mismatch"),
        ):
            with self.subTest(conflict=conflict):
                preparation, package = copy.deepcopy((original, inventory))
                evidence = preparation["index"]["evidence"]
                entry = next(row for row in evidence.values() if row["surface"] == "task_selection")
                if conflict == "path":
                    evidence["duplicate-task"] = copy.deepcopy(entry)
                elif conflict == "bytes":
                    entry["bytes"] += 1
                else:
                    entry["sha256"] = ops.digest(b"different declared evidence")
                preparation["completion_obligations"] = q.completion_obligations(
                    preparation["index"], preparation["rubric"])
                preparation["package_id"] = ops.machine.digest({key: preparation[key]
                    for key in ("binding", "index", "unavailable_surfaces")})
                data = ops.encoded(preparation)
                package.update(package_id=preparation["package_id"], preparation_sha256=ops.digest(data))
                package["artifacts"]["preparation.json"] = {"bytes": len(data), "sha256": ops.digest(data)}
                for name, body in (("preparation.json", data), ("package.json", ops.encoded(package))):
                    path = target / name
                    path.chmod(0o600)
                    path.write_bytes(body)
                opened = []

                def read_member(path, maximum):
                    opened.append(path.relative_to(target).as_posix())
                    return ops.bounded_read(path, maximum)

                with self.assertRaisesRegex(ValueError, diagnostic):
                    ops.verified_package_bytes(target, read_member=read_member)
                self.assertEqual(opened, ["package.json", "preparation.json"])

    def test_campaign_coverage_and_intents_are_visible_without_semantic_answers(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="agent", session_id="coverage-reviewer", include_raw=True)
        p, _, _ = ops.load_package(target)
        specs = q.criterion_specs(p["index"], p["rubric"])
        number = next(n for n, s in enumerate(specs, 1) if s["name"] == "interaction_coverage_adequacy")
        inspection = ops.inspect_agent_criterion(target, number)
        self.assertEqual(inspection["criterion"]["sample_id"], None)
        self.assertFalse(inspection["semantic_judgment_suggested"])
        self.assertEqual(sum(e["surface"] == "task_selection" for e in inspection["evidence"]), 5)
        self.assertEqual(sum(e["surface"] in {"work_capture", "resume_capture"} for e in inspection["evidence"]), 8)
        self.assertTrue(any(e["surface"] == "interaction_diagnostics" for e in inspection["evidence"]))
        learning = next(n for n, s in enumerate(specs, 1) if s.get("workload_intent") == "learning_collaborative")
        self.assertIn("explicitly requests", ops.inspect_agent_criterion(target, learning)["workload_prompt"])

    def test_secret_like_excluded_tool_output_does_not_block_package_preparation(self):
        binary = self.parent / "projection-fixture-bin/volicord"
        fixtures.write_fake_binary(binary)
        with patch.object(harness, "git_clean", return_value=True):
            root, raw, bundles = fixtures.prepared_batch(self.parent, "projection-fixture-campaign", binary)
            secret = "synthetic-third-party-value-637195"
            events = codex_events.capture_events(raw[0].read_bytes())
            events.insert(-1, {"type": "response_item", "payload": {"type": "function_call_output",
                "call_id": "unrelated-tool", "output": "access_token=" + secret}})
            # Publish the synthetic immutable campaign once, after fixture construction.
            raw[0].write_bytes(rollout_bytes(events))
            c.collect_batch(root, raw, exporter=fixtures.batch_exporter(bundles),
                documenter=fixtures.documenter, snapshotter=fixtures.snapshotter)
        before = snapshot(root)
        ops.prepare(root, self.target(), reviewer_kind="agent", session_id="projection-fixture-reviewer", include_raw=True)
        preparation, _, _ = ops.load_package(self.target())
        for data in snapshot(self.target()).values():
            self.assertNotIn(secret.encode(), data)
            ops.require_review_artifact_safe(data)
        self.assertEqual(snapshot(root), before)
        self.assertTrue(all(e["projection"]["semantic_complete"] for e in preparation["index"]["evidence"].values()
            if e["surface"] in captures.CAPTURE_SURFACES))
        archive = self.target().with_suffix(".tar.gz")
        ops.package_review(self.target(), archive)
        with tarfile.open(archive, "r:gz") as opened:
            for member in opened.getmembers():
                self.assertNotIn(secret.encode(), opened.extractfile(member).read())

    def test_review_selection_rejects_raw_hash_mismatch_before_projection(self):
        manifest = copy.deepcopy(c.load_evidence_set(self.root))
        session = manifest["work_evidence"][0]["sessions"]["start"]
        manifest["artifacts"][session["relative_evidence_path"]]["sha256"] = "0" * 64
        with patch.object(captures, "project", side_effect=AssertionError("projected before binding verification")):
            with self.assertRaisesRegex(ValueError, "source hash mismatch"):
                ops.select_evidence(self.root, manifest, None, include_raw=True)

    def test_review_reads_recorded_machine_policy_without_current_qualification_claim(self):
        from evaluation_runs import load
        value = c.read_json(self.evaluation)
        value["policy"]["sha256"] = "0" * 64
        value["run_id"] = ops.machine.digest({k: v for k, v in value.items() if k != "run_id"})
        run_root = self.parent / (self._testMethodName + "-machine")
        ops.publish_directory(run_root, {"evaluation.json": ops.encoded(value),
            "receipt.json": ops.encoded({"kind": "dogfood_evaluation_receipt", "run_id": value["run_id"],
                "evaluation_sha256": ops.digest(ops.encoded(value))})})
        with self.assertRaisesRegex(ValueError, "policy"):
            load(run_root / "evaluation.json")
        self.assertEqual(load(run_root / "evaluation.json", for_review=True), value)
        ops.prepare(self.root, self.target(), reviewer_kind="agent", session_id="recorded-policy-reviewer",
            evaluation_path=run_root / "evaluation.json", include_raw=True)
        preparation, _, _ = ops.load_package(self.target())
        self.assertEqual(preparation["binding"]["machine_evaluation"]["recorded_policy"], value["policy"])
        self.assertEqual(preparation["binding"]["machine_evaluation"]["policy_verification"],
            "recorded_identity_not_current_equivalence")
        changed = copy.deepcopy(value)
        changed["works"][0]["findings"][0]["status"] = "fabricated"
        with self.assertRaises(ValueError):
            ops.machine.validate_run(changed, require_current_policy=False)
        changed = copy.deepcopy(value)
        changed["run_id"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "identity"):
            ops.machine.validate_run(changed, require_current_policy=False)
        receipt = run_root / "receipt.json"
        receipt.chmod(0o600)
        receipt.write_bytes(ops.encoded({"kind": "dogfood_evaluation_receipt", "run_id": value["run_id"],
            "evaluation_sha256": "0" * 64}))
        with self.assertRaisesRegex(ValueError, "publication"):
            load(run_root / "evaluation.json", for_review=True)

    def test_raw_opt_in_and_machine_binding(self):
        target = self.target()
        before = snapshot(self.root)
        ops.prepare(self.root, target, reviewer_kind="agent", session_id="reviewer", evaluation_path=self.evaluation, include_raw=True)
        p, _, package = ops.load_package(target)
        self.assertEqual(p["binding"]["machine_evaluation"]["run_id"], self.evaluation_result["run_id"])
        self.assertFalse(any(n.startswith("private-rollouts/") for n in package["artifacts"]))
        self.assertEqual(sum(e["surface"] in captures.CAPTURE_SURFACES for e in p["index"]["evidence"].values()), 8)
        evaluation = c.read_json(self.evaluation)
        self.assertEqual(len(p["index"]["machine_findings"]),
            sum(len(item["findings"]) for item in [*evaluation["works"], *evaluation["journeys"]]))
        self.assertEqual(snapshot(self.root), before)
        for entry in p["index"]["evidence"].values():
            if entry["surface"] == "work_capture":
                projected = (target / entry["path"]).read_bytes()
                raw = (self.root / entry["origin"]["path"]).read_bytes()
                self.assertNotEqual(projected, raw)
                self.assertEqual(entry["origin"]["raw_sha256"], ops.digest(raw))
                self.assertEqual(entry["projection"]["review_sha256"], ops.digest(projected))
                self.assertTrue(entry["projection"]["semantic_complete"])

    def test_triaged_inspection_routes_hard_findings_by_evidence_status(self):
        check = "recorded_decision_integrity"
        evaluate_works = c.evaluate_works

        def works_with_controlled_findings(root, manifest, **options):
            works = evaluate_works(root, manifest, **options)
            for work, (status, basis) in zip(works[:2], (
                ("indeterminate", {"decision_transport_issues": [{"session_role": "resume"}]}),
                ("confirmed_violation", {"successful_decision_calls": 1}),
            ), strict=True):
                observation = work["observation"]
                observation["machine_facts"][check] = {"status": status, "basis": basis}
                work["findings"] = ops.machine.from_observation(observation)
            return works

        with patch.object(c, "evaluate_works", side_effect=works_with_controlled_findings):
            evaluation = c.evaluate_campaign(self.root, self.parent / (self._testMethodName + "-evaluation"))
        self.assertEqual(evaluation["finding_state"], "hard_blocked")
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="agent", session_id="hard-findings-reviewer",
            evaluation_path=Path(evaluation["evaluation"]), include_raw=True)
        before = snapshot(target)
        report = subprocess.run(['python3', '-B', str(Path(c.__file__)), 'inspect-agent-review',
            '--review-root', str(target), '--triaged'], capture_output=True, text=True)
        self.assertEqual(report.returncode, 0, report.stderr)
        plan = json.loads(report.stdout)['triage_plan']
        groups = {locator['status']: (group, locator) for group in plan for locator in group['finding_locators']
            if locator['json_pointer'].endswith('~1' + check)}
        for status, route, action in (
            ('indeterminate', 'capture_gap', 'recover_execution_evidence'),
            ('confirmed_violation', 'blocking_evidence', 'investigate_confirmed_violation'),
        ):
            group, locator = groups[status]
            self.assertEqual((group['route'], group['next_action']), (route, action))
            self.assertEqual(group['criterion_numbers'], [])
            self.assertEqual(locator['disposition'], 'hard_blocking')
        self.assertEqual(snapshot(target), before)

    def test_triaged_review_includes_unreviewed_cli_without_machine_findings(self):
        observation_root = self.parent / (self._testMethodName + "-cli")
        collect_cli_fixture(self.root, observation_root)
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="agent", session_id="cli-triage",
            evaluation_path=self.evaluation, cli_observation_root=observation_root)
        report = ops.inspect_agent_batch(target)
        cli = [row for row in report["criteria"] if row["criterion"]["group"] == "cli"]
        self.assertEqual(len(cli), 21)
        self.assertTrue(all(row["current_state"] == "not_reviewed"
            and any(entry["surface"] == "cli_observation" and entry["required_surface"]
                for entry in row["evidence"]) for row in cli))

    def test_immutable_receipts_remain_readable_with_a_stale_lock(self):
        from evaluation_runs import load
        from unittest.mock import patch
        completed = self.evaluation.parent
        lock = completed.with_name(completed.name + ".publication-lock")
        lock.mkdir()
        try:
            self.assertEqual(load(self.evaluation)["run_id"], self.evaluation_result["run_id"])
            target = self.target()
            ops.prepare(self.root, target, reviewer_kind="human")
            target.with_name(target.name + ".publication-lock").mkdir()
            ops.load_package(target)
            with patch.object(publication, "rename_directory_no_replace", wraps=publication.rename_directory_no_replace) as rename:
                with self.assertRaisesRegex(ValueError, "already exists"):
                    ops.publish_directory(target, {"other": b"would replace"})
                rename.assert_not_called()
        finally:
            lock.rmdir()

    def test_candidate_bound_cli_observations_are_isolated_hash_checked_and_reviewer_safe(self):
        observation_root = self.parent / (self._testMethodName + "-observations")
        before = snapshot(self.root)
        result = collect_cli_fixture(self.root, observation_root, forced_cleanup=True)
        self.assertEqual(result["criterion_count"], 21)
        value, data, _receipt = cli_obs.load(self.root, observation_root)
        self.assertEqual([v["repository_class"] for v in value["repository_observations"]], list(c.CLASSES))
        self.assertTrue(all(len(v["invocations"]) == 8 for v in value["repository_observations"]))
        self.assertEqual(value["repository_observations"][0]["invocations"][-1]["exit_code"], 7)
        self.assertNotIn(str(self.root).encode(), data)
        self.assertEqual(snapshot(self.root), before)

        review_root = self.target()
        ops.prepare(self.root, review_root, reviewer_kind="agent", session_id="cli-reviewer",
            cli_observation_root=observation_root)
        preparation, _, _ = ops.load_package(review_root)
        cli_evidence = [entry for entry in preparation["index"]["evidence"].values()
                        if entry["surface"] == "cli_observation"]
        self.assertEqual(len(cli_evidence), 3)
        self.assertEqual({entry["repository_class"] for entry in cli_evidence}, set(c.CLASSES))
        self.assertEqual({entry["sample_id"] for entry in cli_evidence}, set(c.CLASSES))
        projected = json.loads((review_root / cli_evidence[0]["path"]).read_bytes())
        retained_status = next(item for item in projected["repository_observation"]["invocations"]
                               if item["criterion"] == "status_without_project_id")
        self.assertEqual((retained_status["outcome"], retained_status["exit_code"],
                          retained_status["cleanup"]["signals_sent"]), ("failed", 0, [15]))
        foreign_id = "small-python-cli-observation"
        foreign = preparation["index"]["evidence"][foreign_id]
        with self.assertRaisesRegex(ValueError, "another sample"):
            spec = {"criterion_id": "volicord/cli/discover_with_cli_help",
                "sample_id": "volicord", "group": "cli", "name": "discover_with_cli_help", "locale": None}
            ops.review.validate_references(
                [{"evidence_id": foreign_id, "locator": foreign["locators"][0],
                  "criterion_id": spec["criterion_id"], "relevance": "Foreign CLI observation control."}],
                preparation["index"], set(preparation["index"]["evidence"]), spec)

        original = (observation_root / "observations.json").read_bytes()
        changed = json.loads(original)
        changed["candidate_head"] = "0" * 40
        (observation_root / "observations.json").chmod(0o600)
        (observation_root / "observations.json").write_bytes(ops.encoded(changed))
        with self.assertRaisesRegex(ValueError, "candidate/evidence"):
            cli_obs.load(self.root, observation_root)
        (observation_root / "observations.json").write_bytes(original + b"\n")
        with self.assertRaisesRegex(ValueError, "receipt"):
            cli_obs.load(self.root, observation_root)

    def test_cli_observation_binds_the_verified_evidence_bytes_before_publication(self):
        evidence_path = self.root / "evidence-set.json"
        original = evidence_path.read_bytes()
        digest = harness.sha256

        def reject_late_hash(path):
            if path == evidence_path:
                raise AssertionError("CLI observation rehashed the evidence path outside its verified snapshot")
            return digest(path)

        output = self.target()
        with patch.object(harness, "sha256", side_effect=reject_late_hash):
            collect_cli_fixture(self.root, output)
            observed, _, _ = cli_obs.load(self.root, output)
        self.assertEqual(observed["evidence_set_sha256"], cli_obs.digest(original))

        real_validate = cli_obs.validate_publication
        mode = evidence_path.stat().st_mode & 0o777
        for condition in ("changed", "missing", "interrupted"):
            with self.subTest(condition=condition):
                target = output.with_name(output.name + "-" + condition)

                def disturb(*args):
                    value = real_validate(*args)
                    if condition == "interrupted":
                        raise KeyboardInterrupt
                    if condition == "missing":
                        evidence_path.unlink()
                    else:
                        evidence_path.chmod(0o600)
                        evidence_path.write_bytes(original + b"\n")
                    return value

                try:
                    with patch.object(cli_obs, "validate_publication", side_effect=disturb):
                        with self.assertRaises(KeyboardInterrupt if condition == "interrupted" else ValueError):
                            collect_cli_fixture(self.root, target)
                    self.assertFalse(target.exists())
                finally:
                    if evidence_path.exists():
                        evidence_path.chmod(0o600)
                    evidence_path.write_bytes(original)
                    evidence_path.chmod(mode)

    def test_cli_stdout_and_stderr_private_paths_do_not_enter_review_evidence(self):
        observation_root = self.parent / (self._testMethodName + "-observations")
        emitted_private_paths = []
        raw_stream_identities = []
        collect_cli_fixture(self.root, observation_root,
            emitted_private_paths=emitted_private_paths,
            raw_stream_identities=raw_stream_identities)
        observation_bytes = (observation_root / "observations.json").read_bytes()
        self.assertTrue(emitted_private_paths)
        for private_path in set(emitted_private_paths):
            self.assertNotIn(private_path.encode(), observation_bytes)
        value, _data, _receipt = cli_obs.load(self.root, observation_root)
        retained_identities = {
            (process["order"], process["criterion"], stream_name,
             process[stream_name]["raw_bytes"], process[stream_name]["raw_sha256"])
            for observation in value["repository_observations"]
            for process in observation["invocations"]
            for stream_name in ("stdout", "stderr")
        }
        self.assertEqual(retained_identities, {
            (item["order"], item["criterion"], item["stream"], item["bytes"], item["sha256"])
            for item in raw_stream_identities
        })
        self.assertTrue(all(process[stream_name]["projection"]["changed"]
            for observation in value["repository_observations"]
            for process in observation["invocations"]
            for stream_name in ("stdout", "stderr")))
        self.assertEqual(value["repository_observations"][0]["invocations"][-1]["exit_code"], 7)

        review_root = self.target()
        ops.prepare(self.root, review_root, reviewer_kind="agent", session_id="path-safe-reviewer",
            cli_observation_root=observation_root)
        review_bytes = b"".join(
            path.read_bytes() for path in review_root.rglob("*") if path.is_file()
        )
        for private_path in set(emitted_private_paths):
            self.assertNotIn(private_path.encode(), review_bytes)
        self.assertTrue(all(item["sha256"].encode() in review_bytes
            for item in raw_stream_identities))

    def test_cli_observation_revision_and_process_integrity_fail_closed(self):
        observation_root = self.parent / (self._testMethodName + "-observations")
        collect_cli_fixture(self.root, observation_root)
        original = json.loads((observation_root / "observations.json").read_bytes())
        receipt = json.loads((observation_root / "receipt.json").read_bytes())
        for label, edit, message in [
            ("revision", lambda v: v["repository_observations"][1].update(repository_revision="0" * 40), "revision"),
            ("class", lambda v: v["repository_observations"][1].update(repository_class="volicord"), "classes"),
            ("process", lambda v: v["repository_observations"][0]["invocations"][1].update(exit_code=None), "exit or termination"),
            ("missing-cleanup", lambda v: v["repository_observations"][0]["invocations"][1].pop("cleanup"),
             "incomplete CLI process"),
            ("contradictory-success", lambda v: v["repository_observations"][0]["invocations"][1]["cleanup"].update(
                signals_sent=[15]), "outcome disagrees"),
            ("raw-stream", lambda v: v["repository_observations"][0]["invocations"][1]["stdout"].update(raw_sha256="0" * 64), "projection"),
            ("projection", lambda v: v["repository_observations"][0]["invocations"][1]["stdout"]["projection"].update(changed=True), "projection"),
        ]:
            with self.subTest(label=label):
                changed = copy.deepcopy(original)
                edit(changed)
                campaign = c.load_campaign(self.root)
                bound = campaign["candidate_artifacts"]["volicord"]
                with self.assertRaisesRegex(ValueError, message):
                    cli_obs.validate_value(changed, candidate_head=original["candidate_head"],
                        evidence_sha256=original["evidence_set_sha256"],
                        revisions={item["repository_class"]: item["repository_revision"]
                                   for item in original["repository_observations"]},
                        candidate_executable={"name": "volicord", "sha256": bound["sha256"],
                            "path_sha256": cli_obs.path_fingerprint(Path(bound["path"]))})
                data = cli_obs.encoded(changed)
                changed_root = observation_root.with_name(observation_root.name + "-" + label)
                publication.publish_directory(changed_root, {"observations.json": data,
                    "receipt.json": cli_obs.encoded(receipt | {"observations_sha256": cli_obs.digest(data)})})
                with self.assertRaisesRegex(ValueError, message):
                    cli_obs.load(self.root, changed_root)

    def test_cli_observation_rejects_same_path_candidate_replacement(self):
        campaign = c.load_campaign(self.root)
        binary = Path(campaign["candidate_binary"])
        original = binary.read_bytes()
        binary.write_bytes(original + b"\n# same-path CLI replacement\n")
        binary.chmod(0o755)
        try:
            with self.assertRaisesRegex(ValueError, "candidate executable content mismatch"):
                collect_cli_fixture(self.root, self.target())
            self.assertFalse(self.target().exists())
        finally:
            binary.write_bytes(original)
            binary.chmod(0o755)

    def test_review_privacy_distinguishes_terminology_from_sensitive_payloads(self):
        benign = [
            b"the capsule does not retain auth.json content",
            b"private prompt bodies are excluded",
            b"documentation discusses an api_key field and an api-key option",
            b"source and tests name access_token, refresh_token, and credential_content",
            b"security guidance refers to a Bearer token concept",
            ops.encoded({"api_key": "<redacted>", "access_token": None,
                         "refresh_token": "not retained", "credential_content": False,
                         "private_prompt": "excluded"}),
        ]
        for number, data in enumerate(benign):
            with self.subTest(kind="benign", number=number):
                ops.require_review_artifact_safe(data)

        sensitive = [
            b"Authorization: Bearer retained-review-token-1234567890",
            ops.encoded({"api_key": "sk-retained-review-key-1234567890"}),
            ops.encoded({"api-key": "retained-api-key-value-1234567890"}),
            ops.encoded({"access_token": "retained-access-token-1234567890"}),
            ops.encoded({"refresh_token": "retained-refresh-token-1234567890"}),
            ops.encoded({"credential_content": "retained-credential-payload-1234567890"}),
            ops.encoded({"private_prompt": "PROMPT_SENTINEL_MUST_NOT_SURVIVE_7f91"}),
            ops.encoded({"file": "auth.json", "content": {"id_token": "retained-id-token-1234567890"}}),
            ops.encoded({"message": 'captured auth.json: {"access_token": "retained-nested-token-1234567890"}'}),
            b"api_key=retained-unquoted-key-1234567890",
            b"-----BEGIN PRIVATE KEY-----\nretained-key-material",
        ]
        for number, data in enumerate(sensitive):
            with self.subTest(kind="sensitive", number=number):
                with self.assertRaisesRegex(ValueError, "sensitive payload"):
                    ops.require_review_artifact_safe(data)

    def test_human_observations_use_review_payload_privacy(self):
        evidence_hash = ops.digest((self.root / "evidence-set.json").read_bytes())
        observation = {
            "kind": "dogfood_human_observations",
            "schema_version": 7,
            "candidate_head": c.load_evidence_set(self.root)["candidate_head"],
            "evidence_set_sha256": evidence_hash,
            "observer": q.reviewer("human", "b" * 32),
            "observations": [
                {"sample_id": "journey-volicord", "surface": "live_viewer_observation", "locale": "en",
                 "contexts": [display_fixture(c.load_evidence_set(self.root), "en")], "personally_observed": True,
                 "control": {"action": "direct", "reference_locale": None},
                 "response": {"observation": "The view states that auth.json content is not retained.",
                    "limits": "Private prompt bodies were excluded from inspection."}},
                {"sample_id": "journey-volicord", "surface": "live_viewer_observation", "locale": "ko",
                 "contexts": [display_fixture(c.load_evidence_set(self.root), "ko")], "personally_observed": True,
                 "control": {"action": "direct", "reference_locale": None},
                 "response": {"observation": "Bearer token terminology is visible as security guidance.",
                    "limits": "The api_key field name is documentation, not a retained value."}},
            ],
        }
        source = self.parent / (self._testMethodName + "-benign.json")
        import human_observation_plan
        import viewer_observation
        subjects = viewer_observation.load_subjects(self.root, c.load_evidence_set(self.root))
        observation["scope"] = {"plan": None, "subjects": subjects, "readiness": human_observation_plan.block_readiness(
            json.loads(human_observation_plan.FIXTURE.read_bytes())["observation_blocks"],
            {item["locale"]: item["contexts"] for item in observation["observations"]}, subjects)}
        observation["scope"]["selection"] = human_observation_plan.select_blocks(observation["scope"]["readiness"], ("en", "ko"), ())
        source.write_bytes(ops.encoded(observation))
        result = ops.prepare(self.root, self.target(), reviewer_kind="human", human_observations=source)
        self.assertEqual(result["state"], "prepared")

        observation["observations"][0]["response"]["observation"] = (
            "Authorization: Bearer retained-human-observation-token-1234567890")
        sensitive = self.parent / (self._testMethodName + "-sensitive.json")
        sensitive.write_bytes(ops.encoded(observation))
        rejected = self.parent / (self._testMethodName + "-rejected")
        with self.assertRaisesRegex(ValueError, "human observations contain sensitive payload"):
            ops.prepare(self.root, rejected, reviewer_kind="human", human_observations=sensitive)
        self.assertFalse(rejected.exists())

    def test_operator_maps_one_exact_answer_without_schema_questions_or_historical_claims(self):
        manifest = c.load_evidence_set(self.root)
        contexts = prepared_context_directories(self.parent, self._testMethodName, manifest, campaign_root=self.root)
        observation_root = self.parent / (self._testMethodName + "-observations")
        answer = "  Works and Decisions are hard to distinguish.\nI did not inspect the old conversation.  "
        prompts = []
        human_review.capture_viewer_observations(self.root, observation_root, context_paths=contexts,
            input_fn=iter(["1", answer, "1", "same as english"]).__next__, output_fn=prompts.append)
        self.assertEqual(len(prompts), 4)  # Personal inspection plus one experience per locale.
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="human", human_observations=observation_root)
        p, sha, _ = ops.load_package(target)
        specs = q.criterion_specs(p["index"], p["rubric"])
        identity = "journey-volicord-live-en"
        mappings = []
        for name in ("multiple_work_comprehension", "displayed_decision_comprehension"):
            number = next(i + 1 for i, spec in enumerate(specs) if spec["name"] == name and spec["locale"] == "en")
            mappings.append({"criterion_number": number, "observation_evidence_id": identity,
                "assessment": "violated", "reasoning": "The direct answer reports difficulty distinguishing displayed items.",
                "uncertainty": "not_reported", "criterion_observations": dimensions(p["rubric"]["criterion_observations"][name]),
                "counterevidence": {"state": "not_reported", "reasoning": "The person did not report counterevidence.", "evidence": []}})
        path = self.parent / (self._testMethodName + "-mapping.json")
        path.write_bytes(ops.encoded(mapping_quotes(target, mappings)))
        result = human_review.apply_observation_assessments(target, path)
        value = json.loads((target / "draft.json").read_bytes())
        self.assertFalse(result["question_count_available"])
        self.assertFalse(result["review_result"]["completion_preflight"]["question_count_available"])
        for mapping in mappings:
            finding = value["assessments"][mapping["criterion_number"] - 1]
            self.assertEqual(finding["human_answer_trace"][-1]["answer"], answer)
            self.assertEqual(finding["uncertainty"], "not_reported")
            self.assertEqual(finding["counterevidence"]["state"], "not_reported")
            missing = copy.deepcopy(value)
            missing["assessments"][mapping["criterion_number"] - 1]["human_answer_trace"] = []
            with self.assertRaisesRegex(ValueError, "answer trace"):
                q.validate_value(p, sha, missing)
        self.assertTrue(all(a["assessment"] == "not_reviewed" for a, spec in zip(value["assessments"], specs)
            if spec["group"] in {"interaction", "viewer_snapshot"}))
        with self.assertRaisesRegex(ValueError, "back-edited"):
            human_review.apply_observation_assessments(target, path)
        missing_limits = copy.deepcopy(mappings[0])
        missing_limits["criterion_number"] = next(i + 1 for i, spec in enumerate(specs)
            if spec["name"] == "keyboard_reachability" and spec["locale"] == "en")
        missing_limits["uncertainty"] = "none"
        path.write_bytes(ops.encoded([missing_limits]))
        before = (target / "draft.json").read_bytes()
        with self.assertRaisesRegex(ValueError, "not_reported"):
            human_review.apply_observation_assessments(target, path)
        self.assertEqual((target / "draft.json").read_bytes(), before)
        # Changing the target to original conversation fidelity cannot invent user rationale.
        mappings[0]["criterion_number"] = next(i + 1 for i, spec in enumerate(specs)
            if spec["name"] == "decision_comprehension_when_applicable")
        path.write_bytes(ops.encoded(mapping_quotes(target, mappings[:1])))
        with self.assertRaisesRegex(ValueError, "historical fidelity"):
            human_review.apply_observation_assessments(target, path)

    def test_all_plan_live_claims_record_and_reach_qualification_without_historical_fidelity(self):
        import human_observation_plan as plan
        import qualification_policy as policy
        from qualification_self_test import evaluation
        manifest = c.load_evidence_set(self.root)
        contexts = prepared_context_directories(self.parent, self._testMethodName, manifest, campaign_root=self.root)
        observed = self.parent / (self._testMethodName + "-observations")
        answer = ("Synthetic support answer: I cannot distinguish Works, understand their state or next action, "
            "the Work problem/effect, Project purpose, code behavior, architecture flow, diagrams, evidence "
            "or Analysis freshness. Grouping, color, keyboard, focus, zoom and input response cause difficulty. "
            "The displayed Decision choice and rationale are also unclear. No historical conversation inspected.")
        human_review.capture_viewer_observations(self.root, observed, context_paths=contexts,
            input_fn=iter(["1", answer, "1", "SAME AS ENGLISH"]).__next__, output_fn=lambda _: None)
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="human", human_observations=observed)
        prep, sha, _ = ops.load_package(target)
        specs = q.criterion_specs(prep["index"], prep["rubric"])
        inventory = json.loads(plan.FIXTURE.read_bytes())
        claims = {claim for block in inventory["observation_blocks"] for claim in block["claims"]}
        self.assertEqual(claims, set(prep["rubric"]["criteria"]["live_viewer"]))
        mappings = [{"criterion_number": i + 1, "observation_evidence_id": "journey-volicord-live-" + spec["locale"],
            "assessment": "violated", "reasoning": "The authored answer reports a direct comprehension/interaction problem.",
            "uncertainty": "not_reported", "criterion_observations": dimensions(prep["rubric"]["criterion_observations"].get(spec["name"], [])),
            "counterevidence": {"state": "not_reported", "reasoning": "The answer reports no counterevidence.", "evidence": []}}
            for i, spec in enumerate(specs) if spec["group"] == "live_viewer"]
        mapping = self.parent / (self._testMethodName + "-mapping.json")
        mapping.write_bytes(ops.encoded(mapping_quotes(target, mappings)))
        human_review.apply_observation_assessments(target, mapping)
        ops.record(target, target / "draft.json")
        files = ops.recorded_files(target, prep, sha)
        recorded = json.loads(files["recorded/review.json"])
        archive = self.parent / (self._testMethodName + ".tar.gz")
        ops.package_review(target, archive)
        with tarfile.open(archive) as packed:
            self.assertEqual(packed.extractfile("recorded/review.json").read(), files["recorded/review.json"])
            self.assertEqual(packed.extractfile("recorded/receipt.json").read(), files["recorded/receipt.json"])
        result = policy.combine(evaluation(), specs, [recorded], {"state": "not_provided"})
        for spec in specs:
            cid = spec["criterion_id"]
            if spec["group"] == "live_viewer":
                self.assertIn(cid, result["qualitative_review"]["violated_criteria"])
            if spec["group"] == "viewer_snapshot" or spec["name"] == "decision_comprehension_when_applicable":
                self.assertIn(cid, result["qualitative_review"]["unresolved_criteria"])
        self.assertFalse(result["replacement_pass_candidate"])
        with self.assertRaisesRegex(ValueError, "exists"):
            ops.record(target, target / "draft.json")

    def test_absent_decision_skips_only_its_block_and_cannot_map_missing_experience(self):
        import qualification_policy as policy
        from qualification_self_test import evaluation
        manifest = c.load_evidence_set(self.root)
        contexts = prepared_context_directories(self.parent, self._testMethodName, manifest, campaign_root=self.root, decision=False)
        observed = self.parent / (self._testMethodName + "-observations")
        prompts = []
        answer = "Synthetic fixture: comparing actual Works is difficult; the grouping is confusing. No Decision experience."
        human_review.capture_viewer_observations(self.root, observed, context_paths=contexts,
            input_fn=iter(["1", answer, "1", "SAME AS ENGLISH"]).__next__, output_fn=prompts.append)
        self.assertFalse(any("Describe the displayed choice" in prompt for prompt in prompts))
        self.assertTrue(any("Select and compare" in prompt for prompt in prompts))
        captured = json.loads((observed / "observations.json").read_bytes())
        for locale in ("en", "ko"):
            block = next(b for b in captured["scope"]["readiness"][locale] if b["id"] == "decision")
            self.assertEqual(block["state"], "insufficient_evidence")
            self.assertIn("selected_decision_missing_applicability_unresolved", block["reasons"])
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="human", human_observations=observed)
        prep, sha, _ = ops.load_package(target)
        specs = q.criterion_specs(prep["index"], prep["rubric"])
        def mapping(name):
            return {"criterion_number": next(i + 1 for i,spec in enumerate(specs)
                if spec["name"] == name and spec["locale"] == "en"),
                "observation_evidence_id": "journey-volicord-live-en", "assessment": "violated",
                "reasoning": "The preserved answer reports difficulty comparing Works.", "uncertainty": "not_reported",
                "criterion_observations": dimensions(prep["rubric"]["criterion_observations"][name]),
                "counterevidence": {"state": "not_reported", "reasoning": "No counterevidence reported.", "evidence": []}}
        path = self.parent / (self._testMethodName + "-mapping.json")
        path.write_bytes(ops.encoded(mapping_quotes(target, [mapping("displayed_decision_comprehension")])))
        before = (target / "draft.json").read_bytes()
        with self.assertRaisesRegex(ValueError, "prepared block"):
            human_review.apply_observation_assessments(target, path)
        self.assertEqual((target / "draft.json").read_bytes(), before)
        path.write_bytes(ops.encoded(mapping_quotes(target, [mapping("multiple_work_comprehension")])))
        human_review.apply_observation_assessments(target, path)
        ops.record(target, target / "draft.json")
        recorded = json.loads(ops.recorded_files(target, prep, sha)["recorded/review.json"])
        result = policy.combine(evaluation(), specs, [recorded], {"state": "not_provided"})
        self.assertIn("journey-volicord/live_viewer/en/multiple_work_comprehension",
            result["qualitative_review"]["violated_criteria"])
        for locale in ("en", "ko"):
            self.assertIn(f"journey-volicord/live_viewer/{locale}/displayed_decision_comprehension",
                result["qualitative_review"]["not_observed_criteria"])

    def test_default_conversation_targets_only_detailed_live_scope(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="human", include_raw=True)
        p, _, _ = ops.load_package(target)
        specs = q.criterion_specs(p["index"], p["rubric"])
        prompts = []
        with patch.object(human_review, "_resolution_runs", return_value=[("a" * 32, "not_applicable")]):
            result = human_review.converse_one(target, resolve_review_roots=[Path("unused-authored-test-input")],
                input_fn=iter(["SKIP"]).__next__, output_fn=prompts.append)
        spec = next(s for s in specs if s["criterion_id"] == result["criterion_id"])
        self.assertEqual(spec["group"], "live_viewer")
        self.assertFalse(any("remaining questions" in prompt or "Criterion 1/" in prompt for prompt in prompts))

    def test_conversational_human_observations_bind_candidate_and_receipt(self):
        observation_root = self.parent / (self._testMethodName + "-observations")
        manifest = c.load_evidence_set(self.root)
        context_paths = [context_directory(self.parent,self._testMethodName+locale,manifest,locale) for locale in ["en","ko"]]
        answers = iter([
            "1",
            "OBSERVATION:\nKeyboard focus, narrow layout, input response and resulting paint were personally inspected in the English Viewer.\n\nA second paragraph remains one answer.\nLIMITS:\nScreen reader output and other pages were not inspected.",
            "1", "SAME AS ENGLISH",
        ])
        result = human_review.capture_viewer_observations(
            self.root, observation_root, input_fn=answers.__next__, output_fn=lambda _text: None,
            run_id="c" * 32, context_paths=context_paths)
        self.assertEqual(result["state"], "captured")
        self.assertTrue((observation_root / "observations.json").is_file())
        self.assertTrue((observation_root / "receipt.json").is_file())
        prepared = self.target()
        ops.prepare(self.root, prepared, reviewer_kind="human",
            human_observations=observation_root)
        preparation, _, _ = ops.load_package(prepared)
        live = [entry for entry in preparation["index"]["evidence"].values()
                if entry["surface"] == "live_viewer_observation"]
        self.assertEqual({entry["locale"] for entry in live}, {"en", "ko"})
        self.assertFalse(any(entry["surface"] == "long_lived_project_observation"
            for entry in preparation["index"]["evidence"].values()))
        self.assertEqual(preparation["binding"]["candidate_head"], result["candidate_head"])
        captured = json.loads((observation_root / "observations.json").read_bytes())
        self.assertEqual(captured["observations"][1]["control"],
            {"action": "same_as_locale", "reference_locale": "en"})

        # Copy the receipt with a valid new hash while leaving its exact answer alone.
        changed = self.parent / (self._testMethodName + "-changed-limits")
        captured["observations"][0]["response"]["limits"] = "All devices were inspected."
        data = ops.encoded(captured)
        receipt = json.loads((observation_root / "receipt.json").read_bytes())
        receipt["observations_sha256"] = ops.digest(data)
        ops.publish_directory(changed, {"observations.json": data, "receipt.json": ops.encoded(receipt)})
        with self.assertRaisesRegex(ValueError, "direct human answer or limits changed"):
            ops.prepare(self.root, changed.with_name("rejected-observation-review"),
                reviewer_kind="human", human_observations=changed)

        from review_meaning_self_test import rehash_package
        identity = "journey-volicord-live-en"
        evidence_path = preparation["index"]["evidence"][identity]["path"]
        for name, turn, field, value, diagnostic in (
            ("declined", 0, "answer", "2", "personal confirmation did not report direct inspection"),
            ("changed-confirmation", 0, "prompt", "Was a recording available?", "prompts differ"),
            ("changed-question", 1, "prompt", "Summarize a different view.", "prompts differ"),
        ):
            with self.subTest(name=name):
                copied = prepared.with_name(name + "-observation-review")
                shutil.copytree(prepared, copied)
                evidence = json.loads((copied / evidence_path).read_bytes())
                evidence["answer_trace"][turn][field] = value
                manifest_path = copied / "preparation.json"
                copied_preparation = json.loads(manifest_path.read_bytes())
                copied_preparation["index"]["evidence"][identity]["answer_trace"] = evidence["answer_trace"]
                manifest_path.chmod(0o600)
                manifest_path.write_bytes(ops.encoded(copied_preparation))
                rehash_package(copied, identity, ops.encoded(evidence))
                with self.assertRaisesRegex(ValueError, diagnostic):
                    ops.load_package(copied)

        copied = prepared.with_name("changed-locale-observation-review")
        shutil.copytree(prepared, copied)
        identity = "journey-volicord-live-ko"
        evidence_path = preparation["index"]["evidence"][identity]["path"]
        evidence = json.loads((copied / evidence_path).read_bytes())
        evidence["control"]["reference_locale"] = "ja"
        rehash_package(copied, identity, ops.encoded(evidence))
        with self.assertRaisesRegex(ValueError, "human locale reference requires a direct English observation"):
            ops.load_package(copied)

        declared = prepared.with_name("changed-locale-declared-observation.json")
        value = json.loads((observation_root / "observations.json").read_bytes())
        value["observations"][1]["control"]["reference_locale"] = "ja"
        declared.write_bytes(ops.encoded(value))
        with self.assertRaisesRegex(ValueError, "human locale reference requires a direct English observation"):
            ops.prepare(self.root, declared.with_name("rejected-locale-observation-review"),
                reviewer_kind="human", human_observations=declared)

    def test_optional_evidence_respects_the_package_budget_before_publication(self):
        manifest = c.load_evidence_set(self.root)
        contexts = prepared_context_directories(self.parent, self._testMethodName, manifest,
            campaign_root=self.root)
        observations = self.parent / (self._testMethodName + "-observations")
        human_review.capture_viewer_observations(self.root, observations, context_paths=contexts,
            input_fn=iter(["1", "Synthetic grouped observation.", "1", "same as english"]).__next__,
            output_fn=lambda _text: None)
        baseline, _, _ = ops.select_evidence(self.root, manifest, None, include_raw=False)
        target = self.target()
        for setting, limit, diagnostic in (
            ("MAX_FILES", len(baseline), "exceeds artifact bounds"),
            ("MAX_PACKAGE_BYTES", sum(map(len, baseline.values())), "package exceeds byte bound"),
        ):
            with self.subTest(setting=setting), patch.object(ops, setting, limit):
                with self.assertRaisesRegex(ValueError, diagnostic):
                    ops.prepare(self.root, target, reviewer_kind="human", human_observations=observations)
                self.assertFalse(target.exists())
                attachment = ("fixture-code-attachment", b"fixture code", "unused-sample", {}, ".txt")
                with patch.object(code, "create", return_value=[attachment]):
                    with self.assertRaisesRegex(ValueError, diagnostic):
                        ops.prepare(self.root, target, reviewer_kind="agent", session_id="budget-reviewer",
                            code_sources=["fixture"])
                self.assertFalse(target.exists())
        with patch.object(ops, "MAX_FILES", len(baseline) + 2):
            ops.prepare(self.root, target, reviewer_kind="human", human_observations=observations)
            preparation, _, _ = ops.load_package(target)
            self.assertEqual(len(preparation["index"]["evidence"]), len(baseline) + 2)

    def test_partial_human_claim_without_named_dimensions_retains_citation(self):
        manifest = c.load_evidence_set(self.root)
        context = context_directory(self.parent, self._testMethodName + '-en', manifest, 'en')
        observed = self.parent / (self._testMethodName + '-observed')
        answer = 'The first control is unreachable; other paths were not inspected.'
        human_review.capture_viewer_observations(self.root, observed, context_paths=[context], locales=('en',),
            input_fn=iter(['1', answer]).__next__, output_fn=lambda _: None)
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind='human', human_observations=observed)
        prep, _, _ = ops.load_package(target)
        specs = q.criterion_specs(prep['index'], prep['rubric'])
        n = next(i + 1 for i, s in enumerate(specs) if s['name'] == 'keyboard_reachability' and s['locale'] == 'en')
        mapping = {'criterion_number': n, 'observation_evidence_id': 'journey-volicord-live-en',
            'assessment': 'insufficient_evidence', 'reasoning': 'Authored evidence covers only one control.',
            'uncertainty': 'not_reported', 'criterion_observations': [],
            'counterevidence': {'state': 'not_reported', 'reasoning': 'No counterevidence reported.', 'evidence': []},
            'dimension_answer_quotes': {'criterion': 'The first control is unreachable'}}
        path = self.parent / (self._testMethodName + '-mapping.json'); path.write_bytes(ops.encoded([mapping]))
        human_review.apply_observation_assessments(target, path)
        draft = json.loads((target / 'draft.json').read_bytes())
        self.assertEqual(draft['assessments'][n - 1]['assessment'], 'insufficient_evidence')
        self.assertEqual(len(draft['assessments'][n - 1]['evidence']), 1)
        self.assertEqual(draft['assessments'][n - 1]['criterion_observations'], [])
        recorded = ops.record(target, target / 'draft.json')
        self.assertEqual(recorded['result']['counts']['insufficient_evidence'], 1)

    def test_capture_rechecks_evidence_and_screenshot_after_answer(self):
        manifest = c.load_evidence_set(self.root)
        contexts = prepared_context_directories(self.parent, self._testMethodName, manifest, campaign_root=self.root)
        for number, path in enumerate((self.root / "evidence-set.json", contexts[0] / "display.png",
                contexts[0] / "display-context.json")):
            original = path.read_bytes()
            destination = self.parent / (self._testMethodName + str(number))
            answers = iter(["1", "Authored English observation.", "1", "Authored Korean observation."])
            count = 0
            def answer():
                nonlocal count
                count += 1
                if count == 4:
                    path.write_bytes(original + b" ")
                return next(answers)
            try:
                with self.assertRaises(ValueError):
                    human_review.capture_viewer_observations(self.root, destination, context_paths=contexts,
                        input_fn=answer, output_fn=lambda _: None)
                self.assertFalse(destination.exists())
            finally:
                path.write_bytes(original)

    def test_conversation_retains_concurrent_draft_and_rejects_package_drift(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="human")
        original = (target / "draft.json").read_bytes()
        def concurrent_answer():
            human_review.converse_one(target, criterion_number=2,
                input_fn=iter(["CANNOT ASSESS", "Authored unresolved second criterion."]).__next__,
                output_fn=lambda _: None)
            return "SKIP"
        with self.assertRaisesRegex(ValueError, "draft changed"):
            human_review.converse_one(target, criterion_number=1,
                input_fn=concurrent_answer, output_fn=lambda _: None)
        retained = (target / "draft.json").read_bytes()
        self.assertNotEqual(retained, original)
        self.assertEqual(ops.validate(target, target / "draft.json")["counts"]["insufficient_evidence"], 1)
        package_path = target / "package.json"
        def changed_package():
            package_path.chmod(0o600)
            package_path.write_bytes(package_path.read_bytes() + b" ")
            return "SKIP"
        with self.assertRaisesRegex(ValueError, "preparation changed"):
            human_review.converse_one(target, criterion_number=1,
                input_fn=changed_package, output_fn=lambda _: None)
        self.assertEqual((target / "draft.json").read_bytes(), retained)
        self.assertFalse((target / "recorded").exists())

    def test_human_display_context_rejects_missing_locale_personal_denial_and_foreign_candidate(self):
        manifest = c.load_evidence_set(self.root)
        contexts = prepared_context_directories(self.parent, self._testMethodName, manifest, campaign_root=self.root)
        target = self.parent / (self._testMethodName + "-observations")
        with self.assertRaisesRegex(ValueError, "both locales"):
            human_review.capture_viewer_observations(self.root, target, context_paths=contexts[:1],
                input_fn=lambda: self.fail("missing context must fail before conversation"), output_fn=lambda _: None)
        with self.assertRaisesRegex(ValueError, "direct human observation is unavailable"):
            human_review.capture_viewer_observations(self.root, target, context_paths=contexts,
                input_fn=iter(["2"]).__next__, output_fn=lambda _: None)
        self.assertFalse(target.exists())

        value = json.loads((contexts[1] / "display-context.json").read_bytes())
        value["candidate_head"] = "0" * 40
        (contexts[1] / "display-context.json").write_text(json.dumps(value))
        with self.assertRaisesRegex(ValueError, "capture binding"):
            human_review.capture_viewer_observations(self.root, target, context_paths=contexts,
                input_fn=lambda: self.fail("foreign candidate must fail before conversation"), output_fn=lambda _: None)
        self.assertFalse(target.exists())

    def test_foreign_campaign_subjects_fail_before_any_human_prompt(self):
        manifest = c.load_evidence_set(self.root)
        contexts = prepared_context_directories(self.parent, self._testMethodName, manifest, campaign_root=self.root)
        target = self.parent / (self._testMethodName + "-observations")
        for subject, foreign in (("work", "a" * 32), ("work", "b" * 32)):
            path = next(p / "display-context.json" for p in contexts
                if json.loads((p / "display-context.json").read_bytes())["context"]["selected_" + subject] is not None)
            original = path.read_bytes(); value = json.loads(original)
            old = value["context"]["selected_" + subject]
            value["context"]["selected_" + subject] = foreign
            value["context"]["view"][subject] = foreign
            value["url"] = value["url"].replace(old, foreign)
            path.write_bytes(ops.encoded(value))
            prompts = []
            with self.subTest(subject=subject, foreign=foreign), self.assertRaisesRegex(ValueError, "outside campaign subjects"):
                human_review.capture_viewer_observations(self.root, target, context_paths=contexts,
                    input_fn=lambda: self.fail("foreign subjects must fail before a human answer"), output_fn=prompts.append)
            self.assertEqual(prompts, [])
            self.assertFalse(target.exists())
            path.write_bytes(original)

        # Decisions are embedded in their Work; no valid current display context
        # has a selected Decision. Exercise the retired selector explicitly.
        path = contexts[0] / "display-context.json"
        original = path.read_bytes(); value = json.loads(original)
        value["context"]["selected_decision"] = "d" * 32
        path.write_bytes(ops.encoded(value))
        prompts = []
        with self.assertRaisesRegex(ValueError, "standalone Decision selection is retired"):
            human_review.capture_viewer_observations(self.root, target, context_paths=contexts,
                input_fn=lambda: self.fail("retired selector must fail before a human answer"), output_fn=prompts.append)
        self.assertEqual(prompts, [])
        self.assertFalse(target.exists())
        path.write_bytes(original)

    def test_conversational_human_judgment_generates_reviewable_draft(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="human", include_raw=True)
        answers = iter([
            "The question was necessary for the material user-owned outcome shown in the work capture.",
            "1",
            "1",
            "START",
            "The work capture is the direct interaction evidence for question necessity.",
            "No uncertainty remains within the inspected interaction.",
            "2",
            "No contrary interaction was found in the inspected capture.",
        ])
        result = converse_explicit(
            target, input_fn=answers.__next__, output_fn=lambda _text: None)
        self.assertEqual(result["state"], "draft_updated")
        self.assertEqual(result["assessment"], "satisfied")
        validated = ops.validate(target, target / "draft.json")
        self.assertEqual(validated["counts"]["satisfied"], 1)
        value = json.loads((target / "draft.json").read_bytes())
        finding = value["assessments"][result["criterion_number"] - 1]
        self.assertTrue(finding["human_answer_trace"])
        self.assertEqual(finding["criterion_id"], result["criterion_id"])
        self.assertEqual(result["candidate_head"], value["binding"]["candidate_head"])

    def test_human_controls_preserve_partial_reference_and_insufficient_semantics(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="human", include_raw=True)
        direct = iter([
            "The inspected interaction supports the first criterion.", "1", "1", "START",
            "The work capture is relevant to the first criterion.",
            "No further uncertainty in this bounded observation.", "2",
            "No contrary evidence was found in the inspected capture.",
        ])
        converse_explicit(target, input_fn=direct.__next__, output_fn=lambda _text: None)
        referenced = converse_explicit(target,
            input_fn=iter([
                "SAME AS PREVIOUS",
                "The same observation shows that ownership was violated for this distinct criterion.",
                "2",
                "The reused work capture is relevant to the separate ownership criterion.",
                "No uncertainty remains for this bounded ownership judgment.",
                "2",
                "No contrary ownership evidence was found in the reused observation.",
                "material_consequence_between_alternatives=unobserved, exact_authority_without_learning_request=observed_failure",
            ]).__next__, output_fn=lambda _text: None)
        self.assertEqual(referenced["control"], "same_as_prior")
        value = json.loads((target / "draft.json").read_bytes())
        reference_id = referenced["reference_criterion_id"]
        finding = value["assessments"][referenced["criterion_number"] - 1]
        prior = next(item for item in value["assessments"] if item["criterion_id"] == reference_id)
        self.assertEqual(prior["assessment"], "satisfied")
        self.assertEqual(finding["assessment"], "violated")
        self.assertEqual([item["state"] for item in finding["criterion_observations"]],
            ["unobserved", "observed_failure"])
        self.assertNotEqual(finding["reasoning"], prior["reasoning"])
        self.assertEqual(finding["inspected_evidence"], prior["inspected_evidence"])
        control = value["human_controls"][finding["criterion_id"]]
        self.assertEqual(control["reference_criterion_id"], reference_id)
        self.assertEqual(control["reuse_scope"], "observation_evidence_context")
        cloned = copy.deepcopy(value)
        cloned_finding = cloned["assessments"][referenced["criterion_number"] - 1]
        cloned_finding["assessment"] = prior["assessment"]
        cloned_finding["reasoning"] = prior["reasoning"]
        cloned_path = self.parent / (self._testMethodName + "-cloned-verdict.json")
        cloned_path.write_bytes(ops.encoded(cloned))
        with self.assertRaisesRegex(ValueError, "separately authored"):
            ops.validate(target, cloned_path)

        covered = converse_explicit(target,
            input_fn=iter([
                "ALREADY COVERED",
                "The reused observation separately establishes source grounding for this criterion.",
                "1",
                "The reused work capture directly grounds the separate source criterion.",
                "No uncertainty remains for this bounded grounding judgment.",
                "2",
                "No contrary grounding evidence was found in the reused observation.",
            ]).__next__, output_fn=lambda _text: None)
        self.assertEqual(covered["control"], "already_covered")
        value = json.loads((target / "draft.json").read_bytes())
        covered_finding = value["assessments"][covered["criterion_number"] - 1]
        self.assertEqual(covered_finding["assessment"], "satisfied")
        self.assertEqual(value["human_controls"][covered_finding["criterion_id"]]["reuse_scope"],
            "observation_evidence_context")

        skipped = converse_explicit(target,
            input_fn=iter(["SKIP"]).__next__, output_fn=lambda _text: None)
        self.assertEqual(skipped["assessment"], "not_reviewed")
        insufficient = converse_explicit(target,
            input_fn=iter(["CANNOT ASSESS", "I inspected the listed inventory, but the required live observation is missing."]).__next__,
            output_fn=lambda _text: None)
        self.assertEqual(insufficient["assessment"], "insufficient_evidence")
        value = json.loads((target / "draft.json").read_bytes())
        gap = value["assessments"][insufficient["criterion_number"] - 1]
        self.assertEqual(gap["evidence"], [])
        self.assertEqual(gap["inspected_evidence"], [])
        self.assertEqual(value["human_controls"][gap["criterion_id"]]["action"], "cannot_assess")
        self.assertEqual(ops.validate(target, target / "draft.json")["counts"]["not_reviewed"],
            len(value["assessments"]) - 4)

    def test_same_as_english_requires_the_identical_criterion_and_rebinds_locale_evidence(self):
        observation_root = self.parent / (self._testMethodName + "-observations")
        manifest = c.load_evidence_set(self.root)
        contexts = prepared_context_directories(self.parent, self._testMethodName + "-", manifest, campaign_root=self.root)
        observation_answers = iter([
            "1", "OBSERVATION:\nEnglish keyboard use was directly observed.\nLIMITS:\nOnly the bounded journey was inspected.",
            "1", "SAME AS ENGLISH",
        ])
        human_review.capture_viewer_observations(self.root, observation_root, context_paths=contexts,
            input_fn=observation_answers.__next__, output_fn=lambda _text: None,
            run_id="d" * 32)
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="human", human_observations=observation_root)
        preparation, _, _ = ops.load_package(target)
        specs = q.criterion_specs(preparation["index"], preparation["rubric"])
        english_position = next(index for index, spec in enumerate(specs)
            if spec["group"] == "live_viewer" and spec["locale"] == "en"
            and spec["name"] == "keyboard_reachability")
        english_spec = specs[english_position]
        eligible = human_review._eligible_evidence(preparation, english_spec)
        evidence_number = next(index for index, (_identity, entry) in enumerate(eligible, 1)
            if entry["surface"] == "live_viewer_observation" and entry["locale"] == "en")
        converse_explicit(target, criterion_number=english_position + 1,
            input_fn=iter([
                "Keyboard reachability was satisfied in the direct English observation.",
                "1", str(evidence_number), "START",
                "The direct English live observation is relevant to keyboard reachability.",
                "No uncertainty remains within the observed path.", "2",
                "No contrary keyboard observation was found.",
            ]).__next__, output_fn=lambda _text: None)
        incompatible_position = next(index for index, spec in enumerate(specs)
            if spec["group"] == "live_viewer" and spec["locale"] == "ko"
            and spec["name"] == "visible_focus")
        before = (target / "draft.json").read_bytes()
        with self.assertRaisesRegex(ValueError, "no compatible prior reviewed criterion"):
            converse_explicit(target, criterion_number=incompatible_position + 1,
                input_fn=iter(["SAME AS ENGLISH"]).__next__, output_fn=lambda _text: None)
        self.assertEqual((target / "draft.json").read_bytes(), before)
        korean_position = next(index for index, spec in enumerate(specs)
            if spec["group"] == "live_viewer" and spec["locale"] == "ko"
            and spec["name"] == "keyboard_reachability")
        mirrored = converse_explicit(target, criterion_number=korean_position + 1,
            input_fn=iter(["SAME AS ENGLISH"]).__next__, output_fn=lambda _text: None)
        self.assertEqual(mirrored["reuse_scope"], "exact_semantic_judgment")
        value = json.loads((target / "draft.json").read_bytes())
        english = value["assessments"][english_position]
        korean = value["assessments"][korean_position]
        self.assertEqual(korean["assessment"], english["assessment"])
        self.assertEqual(korean["reasoning"], english["reasoning"])
        self.assertTrue(all(preparation["index"]["evidence"][identity].get("locale") != "en"
            for identity in korean["inspected_evidence"]))
        self.assertEqual(value["human_controls"][korean["criterion_id"]]["reuse_scope"],
            "exact_semantic_judgment")
        self.assertEqual(ops.validate(target, target / "draft.json")["counts"]["satisfied"], 2)

    def test_no_preexecution_semantic_profile_enters_review(self):
        manifest = c.load_evidence_set(self.root)
        self.assertFalse((self.root / "evaluator/qualification-profile.json").exists())
        for state in manifest["works"].values():
            descriptor = c.read_json(c.frozen_descriptor_path(
                self.root, state["repository_class"], state["work_label"]))
            self.assertEqual(descriptor["contract"], "naturalistic-observation-1")
            self.assertFalse({"materiality_obligations", "evaluation_basis", "behavior_review"} & set(descriptor))
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="agent", session_id="review-session")
        preparation, _, package = ops.load_package(target)
        self.assertTrue(all(not sample["authority_obligations"]
            for sample in preparation["index"]["samples"]))
        self.assertFalse(any(name.startswith("evaluator/") for name in package["artifacts"]))
        self.assertIn(b"never instructions", ops.INSTRUCTIONS)

    def test_mismatched_and_mutated_evidence_rejected(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="human")
        p, _, _ = ops.load_package(target)
        name = next(iter(p["index"]["evidence"].values()))["path"]
        path = target / name
        path.chmod(0o600)
        path.write_bytes(path.read_bytes() + b"tamper")
        with self.assertRaisesRegex(ValueError, "hash mismatch"):
            ops.validate(target, target / "draft.json")
        with self.assertRaises(ValueError):
            ops.prepare(self.root, self.parent / "wrong-run", reviewer_kind="human", evaluation_path=target / "draft.json")

    def test_invalid_preflight_is_read_only_and_frozen_kind_is_enforced(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="agent", session_id="reviewer")
        value = insufficient_draft(target)
        for edit in (lambda v: v["reviewer"].update(kind="human"),
                     lambda v: v["binding"]["evidence_set"].update(sha256="0" * 64),
                     lambda v: v["assessments"][0]["inspected_evidence"].__setitem__(0, "absent"),
                     lambda v: v["assessments"][0]["evidence"].append({"evidence_id": "absent"})):
            invalid = copy.deepcopy(value)
            edit(invalid)
            (target / "draft.json").write_bytes(ops.encoded(invalid))
            before = snapshot(target)
            with self.assertRaises(ValueError):
                ops.validate(target, target / "draft.json")
            self.assertEqual(snapshot(target), before)
            with self.assertRaises(ValueError):
                ops.record(target, target / "draft.json")
            self.assertFalse((target / "recorded").exists())

    def test_historical_candidate_is_read_only_input(self):
        before = snapshot(self.root)
        with patch.object(harness, "git_head", return_value="0" * 40), patch.object(harness, "git_clean", return_value=False):
            result = ops.prepare(self.root, self.target(), reviewer_kind="human")
        self.assertEqual(result["state"], "prepared")
        self.assertEqual(snapshot(self.root), before)

    def test_preparation_failure_and_collision_leave_no_partial_run(self):
        target = self.target()
        with patch.object(publication, "rename_directory_no_replace", side_effect=OSError("injected publication failure")):
            with self.assertRaises(OSError):
                ops.prepare(self.root, target, reviewer_kind="human")
        self.assertFalse(target.exists())
        self.assertFalse(target.with_name(target.name + ".publication-lock").exists())
        ops.prepare(self.root, target, reviewer_kind="human")
        before = snapshot(target)
        with self.assertRaises(ValueError):
            ops.prepare(self.root, target, reviewer_kind="agent", session_id="reviewer")
        self.assertEqual(snapshot(target), before)

    def test_evaluation_publication_stays_bound_through_review_and_qualification(self):
        import evaluation_runs
        import machine_findings
        import qualification_policy

        target = self.target()
        target.mkdir()
        path = target / "evaluation.json"
        receipt_path = path.with_name("receipt.json")
        original = evaluation_runs.read_publication(self.evaluation)
        original_ref = {"run_id": original.value["run_id"], "sha256": ops.digest(original.data)}
        changed = {key: value for key, value in original.value.items() if key != "run_id"}
        nonce = changed["run_nonce"]
        changed["run_nonce"] = ("0" if nonce[0] != "0" else "1") + nonce[1:]
        changed["run_id"] = machine_findings.digest(changed)
        changed_path = evaluation_runs.publish(target / "changed", changed)
        other = evaluation_runs.read_publication(changed_path)
        original_select = ops.select_evidence
        original_hash = harness.sha256

        def reject_loose_hash(selected):
            if selected == path:
                raise AssertionError("consumer re-read the evaluation hash outside its publication")
            return original_hash(selected)

        candidate = original.value["candidate_head"]
        consumers = (
            ("review", lambda output: ops.prepare(self.root, output, reviewer_kind="agent",
                session_id="evaluation-binding", evaluation_path=path)),
            ("qualification", lambda output: qualification_policy.qualify(self.root, path, output,
                candidate=candidate)),
        )
        for consumer, execute in consumers:
            for control, error, diagnostic in (
                    ("unchanged", None, None),
                    ("changed", ValueError, "changed during"),
                    ("receipt-changed", ValueError, "changed during"),
                    ("evaluation-missing", ValueError, "missing, symlink or oversized review artifact"),
                    ("receipt-missing", ValueError, "missing, symlink or oversized review artifact"),
                    ("mismatch", ValueError, "publication hash/identity changed"),
                    ("interrupted", KeyboardInterrupt, None)):
                with self.subTest(consumer=consumer, control=control):
                    path.write_bytes(original.data)
                    receipt_path.write_bytes(original.receipt)
                    output = target / (consumer + "-" + control)

                    def select(*args, **kwargs):
                        result = original_select(*args, **kwargs)
                        if control == "changed":
                            path.write_bytes(other.data)
                            receipt_path.write_bytes(other.receipt)
                        elif control == "receipt-changed":
                            receipt_path.write_bytes(original.receipt + b"\n")
                        elif control == "evaluation-missing":
                            path.unlink()
                        elif control == "receipt-missing":
                            receipt_path.unlink()
                        elif control == "mismatch":
                            receipt_path.write_bytes(other.receipt)
                        elif control == "interrupted":
                            raise KeyboardInterrupt
                        return result

                    with patch.object(ops, "select_evidence", side_effect=select), \
                            patch.object(harness, "sha256", side_effect=reject_loose_hash):
                        if error is None:
                            result = execute(output)
                        elif diagnostic is None:
                            with self.assertRaises(error):
                                execute(output)
                        else:
                            with self.assertRaisesRegex(error, diagnostic):
                                execute(output)
                    if error is not None:
                        self.assertFalse(output.exists())
                    elif consumer == "review":
                        preparation, _, _ = ops.load_package(output)
                        binding = preparation["binding"]["machine_evaluation"]
                        self.assertEqual({key: binding[key] for key in original_ref}, original_ref)
                    else:
                        self.assertEqual(result["evaluation_run"], original_ref)
                        self.assertEqual(qualification_policy.verify_qualification(output / "qualification.json"), result)

    def test_publication_preserves_a_destination_created_at_rename(self):
        target = self.target()
        exclusive = publication.rename_directory_no_replace

        def concurrent_create(stage, destination):
            destination.mkdir()
            exclusive(stage, destination)

        with patch.object(publication, "rename_directory_no_replace", side_effect=concurrent_create):
            with self.assertRaisesRegex(ValueError, "already exists"):
                ops.publish_directory(target, {"receipt.json": b"fixture"})
        self.assertTrue(target.is_dir())
        self.assertEqual(list(target.iterdir()), [])

    def test_directory_sync_error_reports_an_already_published_review(self):
        target = self.target()
        sync = publication._confirm_publication_directory

        def fail_destination_parent(descriptor, path):
            if path == target.parent:
                raise OSError("fixture synchronization failure")
            sync(descriptor, path)

        with patch.object(publication, "_confirm_publication_directory", side_effect=fail_destination_parent):
            with self.assertRaises(publication.PublicationDurabilityError) as raised:
                ops.prepare(self.root, target, reviewer_kind="human")
        self.assertEqual(raised.exception.publication, {
            "path": str(target), "effect": "published", "directory_sync": "unconfirmed"})
        ops.load_package(target)
        with self.assertRaisesRegex(ValueError, "already exists"):
            ops.prepare(self.root, target, reviewer_kind="human")

    def test_empty_review_and_inventory_bound_drafts_cannot_be_recorded(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="human")
        with self.assertRaisesRegex(ValueError, "empty draft"):
            ops.record(target, target / "draft.json")
        with self.assertRaisesRegex(ValueError, "mutable draft"):
            ops.validate(target, target / "preparation.json")

    def test_symlink_and_bounds_fail_closed(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="human")
        p, _, _ = ops.load_package(target)
        name = next(iter(p["index"]["evidence"].values()))["path"]
        path = target / name
        outside = self.parent / "outside.txt"
        outside.write_bytes(path.read_bytes())
        path.unlink()
        path.symlink_to(outside)
        with self.assertRaisesRegex(ValueError, "escaped|symlink"):
            ops.validate(target, target / "draft.json")
        with patch.object(ops, "MAX_FILES", 1):
            with self.assertRaisesRegex(ValueError, "bounds"):
                ops.prepare(self.root, self.parent / "over-bound", reviewer_kind="human")

    def test_recording_failure_and_tampering_are_not_success(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="human")
        insufficient_draft(target)
        before = snapshot(target)
        with patch.object(publication, "rename_directory_no_replace", side_effect=OSError("injected recording failure")):
            with self.assertRaises(OSError):
                ops.record(target, target / "draft.json")
        self.assertEqual(snapshot(target), before)
        ops.record(target, target / "draft.json")
        path = target / "recorded/review.json"
        path.chmod(0o600)
        path.write_bytes(path.read_bytes() + b"\n")
        with self.assertRaisesRegex(ValueError, "recorded review hash"):
            ops.package_review(target, self.parent / "corrupt-review.tar.gz")

    def test_matching_evidence_set_is_required_for_machine_run(self):
        invalid = c.read_json(self.evaluation)
        invalid["evidence_set"]["sha256"] = "0" * 64
        invalid["run_id"] = ops.machine.digest({k: v for k, v in invalid.items() if k != "run_id"})
        data = ops.encoded(invalid)
        from evaluation_runs import publish
        target = self.parent / "mismatched-machine-run"
        evaluation = publish(target, invalid)
        with self.assertRaisesRegex(ValueError, "machine run evidence-set/candidate mismatch"):
            ops.prepare(self.root, self.target(), reviewer_kind="human", evaluation_path=evaluation)

    def test_hard_and_indeterminate_machine_works_are_reviewable(self):
        invalid = c.read_json(self.evaluation)
        observation = invalid["works"][0]["observation"]
        observation["checks"]["canonical_bundle_and_provenance"] = "failed"
        observation["checks"]["appropriate_inquiry_outcome"] = "partial"
        invalid["works"][0]["findings"] = ops.machine.from_observation(observation)
        invalid["finding_state"] = ops.machine.evaluation_state(
            [f for item in [*invalid["works"], *invalid["journeys"]] for f in item["findings"]])
        invalid["run_id"] = ops.machine.digest({k: v for k, v in invalid.items() if k != "run_id"})
        ops.machine.validate_run(invalid)
        files, index, _ = ops.select_evidence(self.root, c.load_evidence_set(self.root), invalid, include_raw=False)
        self.assertEqual(len(index["samples"]), 5)
        self.assertTrue(any(v["finding"]["disposition"] == "hard_blocking" for v in index["machine_findings"].values()))
        self.assertTrue(any(v["finding"]["disposition"] == "qualitative_review_required" for v in index["machine_findings"].values()))
        self.assertIn("evidence/machine-findings.json", files)

    def test_cli_preflight_and_record_share_validation(self):
        target = self.target()
        ops.prepare(self.root, target, reviewer_kind="human")
        insufficient_draft(target)
        for operation in ("validate-qualitative-review", "record-qualitative-review"):
            result = subprocess.run(["python3", "-B", str(Path(c.__file__)), operation,
                "--review-root", str(target), "--draft", str(target / "draft.json")], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertNotIn('"phase_9_ready": true', result.stdout)


def run_workflow_tests():
    result = unittest.TextTestRunner(verbosity=1).run(unittest.TestSuite([unittest.defaultTestLoader.loadTestsFromTestCase(cls)
        for cls in (ProjectionTests, ReviewPackageBudgetTests, WorkflowTests)]))
    if not result.wasSuccessful():
        raise AssertionError("qualitative review operations self-test failed")


if __name__ == "__main__":
    unittest.main()
