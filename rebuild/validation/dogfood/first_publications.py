#!/usr/bin/env python3
"""Export originally admitted campaign prose for local first-publication review."""
import argparse
from contextlib import closing
import hashlib
from html import escape
import json
from pathlib import Path
import re
import shutil
import sqlite3
import tempfile
import zipfile

import campaign
import collection_runs
import explanation_evidence


SCOPE = re.compile(r'explanation:(work_name|work_summary|work|decision|repository):([0-9a-f]+):(en|ko)')
LIMIT = 164_864  # Product's retained explanation envelope limit.


def select_first(records, works):
    expected = {
        (kind, work, language): None
        for work in works
        for kind in ('work_name', 'work_summary', 'work')
        for language in ('en', 'ko')
    }
    expected.update({('repository', '', language): None for language in ('en', 'ko')})
    observed = dict(expected)
    for record in records:  # Product returns committed storage order.
        match = SCOPE.fullmatch(record.get('purpose', ''))
        if match is None or record.get('kind') != 'cached_summary':
            continue
        kind, subject, language = match.groups()
        if kind == 'repository':
            if len(subject) != 64:
                continue
            key = kind, '', language  # Repository authorship may advance to a new analysis.
        else:
            if len(subject) != 32 or (kind != 'decision' and subject not in works):
                continue
            key = kind, subject, language
        if observed.get(key) is None:
            observed[key] = record
    return observed


def retained_prose(connection, project, key, record):
    kind, subject, language = key
    result = {'kind': kind, 'language': language, 'subject': subject or None, 'state': 'not_observed'}
    if record is None:
        return result
    publication = record['id']
    purpose = record['purpose']
    result.update(publication=publication, created_at_unix_micros=record['created_at_unix_micros'])
    if record['state'] not in ('current', 'stale'):
        return result | {'state': 'unavailable', 'retention_state': record['state']}
    row = connection.execute(
        """SELECT json_extract(record_json, '$.content') FROM managed_derived
           WHERE id=? AND project_id=? AND json_extract(record_json, '$.purpose')=?
             AND json_extract(record_json, '$.state') IN ('current', 'stale')
             AND length(CAST(json_extract(record_json, '$.content') AS BLOB)) BETWEEN 1 AND ?""",
        (bytes.fromhex(publication), bytes.fromhex(project), purpose, LIMIT),
    ).fetchone()
    if row is None:
        return result | {'state': 'unavailable', 'reason': 'original bounded body unavailable'}
    body = row[0].encode()
    stored = json.loads(body)
    subject = SCOPE.fullmatch(purpose).group(2)
    bound_subject = stored['subject']
    identity = bound_subject['identity']
    if isinstance(identity, list):
        identity = bytes(identity).hex()
    realization = stored['realization']
    if (stored['project_id'] != project or bound_subject['kind'] != kind
            or identity != subject or realization['language'] != language):
        raise campaign.CampaignError('first publication body disagrees with exact identity')
    return result | {
        'state': 'preserved', 'subject': subject, 'original_sha256': hashlib.sha256(body).hexdigest(),
        'paragraphs': [{'question': unit['question'], 'text': unit['text']} for unit in realization['paragraphs']],
        'diagrams': realization['diagrams'],
    }


def document(title, content, language='ko'):
    return f'''<!doctype html><html lang="{language}"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>{escape(title)}</title>
<style>body{{max-width:70ch;margin:28px auto;padding:0 18px;font:16px/1.65 system-ui}}
h2{{border-top:1px solid #ccc;padding-top:1em}}article{{margin-bottom:2em}}
pre,p{{white-space:pre-wrap;overflow-wrap:anywhere}}small{{color:#505b64}}</style>
<h1>{escape(title)}</h1>{content}</html>'''


def reading_html(entries, language):
    blocks = []
    for entry in entries:
        if entry['language'] != language:
            continue
        identity = entry.get('publication', entry['state'])
        paragraphs = entry.get('paragraphs', [])
        title = next((p['text'] for p in paragraphs if p['question'] == 'heading'), entry['kind'])
        label = escape(f"{entry['kind']} · {identity}")
        prose = ''.join(f'<div><small>{escape(p["question"])}</small><p>{escape(p["text"])}</p></div>'
                        for p in paragraphs if p['question'] != 'heading')
        diagrams = entry.get('diagrams')
        if diagrams:
            diagram_label = '도식 작성 데이터' if language == 'ko' else 'Authored diagram data'
            prose += f'<details><summary>{diagram_label}</summary><pre>{escape(json.dumps(diagrams, ensure_ascii=False, indent=2))}</pre></details>'
        blocks.append(f'<article><h2>{escape(title)}</h2><small>{label}</small>{prose}</article>')
    title = '최초 게시 내용' if language == 'ko' else 'First published content'
    return document(title, ''.join(blocks), language)


def export(root, destination):
    receipt = collection_runs.verify_publication(root)
    if receipt['collection_state'] != 'collected':
        raise campaign.CampaignError('first publication review requires a verified collection')
    state = campaign.load_campaign(root)
    evidence = campaign.load_evidence_set(root)
    campaign.verify_candidate_artifacts(state)
    binary = Path(state['candidate_binary'])
    manifest = {'candidate': state['candidate_head'], 'basis': 'first successfully admitted retained edition per scope and language',
                'collection_publication': receipt['publication_id'], 'journeys': {}}
    files = {}
    links = []
    for journey in evidence['journey_final_evidence']:
        label = journey['journey_id']
        project = journey['project_id']
        runtime = Path(state['journeys'][label]['runtime_home'])
        with tempfile.TemporaryDirectory(prefix='volicord-first-publication-') as private:
            clone = Path(private)
            stores = [runtime / name for name in ('canonical.sqlite3', 'privacy.sqlite3', 'forgetting.sqlite3')]
            files_to_copy = stores + [db.with_name(db.name + '-wal') for db in stores]
            hashes = {file: campaign.harness.sha256(file) for file in files_to_copy if file.is_file()}
            for file, digest in hashes.items():
                copy = clone / file.name
                shutil.copyfile(file, copy)
                if campaign.harness.sha256(copy) != digest:
                    raise campaign.CampaignError('campaign database changed during first publication capture')
            if hashes != {file: campaign.harness.sha256(file) for file in files_to_copy if file.is_file()}:
                raise campaign.CampaignError('campaign database changed during first publication capture')
            index, _ = explanation_evidence.invoke(binary, clone, project, ['privacy', 'status'])
            if index.get('project_id') != project or index.get('operation') != 'privacy_status':
                raise campaign.CampaignError('first publication metadata is not bound to this Project')
            selected = select_first(index['managed_records'], set(journey['ordered_work_item_ids']))
            db = clone / 'privacy.sqlite3'
            with closing(sqlite3.connect(db.as_uri() + '?mode=ro', uri=True)) as database:
                schema = database.execute('SELECT schema_kind, schema_version FROM privacy_metadata WHERE singleton=1').fetchone()
                if schema != ('volicord-project-privacy', 2):
                    raise campaign.CampaignError('first publication capture requires the verified Privacy schema')
                entries = [retained_prose(database, project, key, record) for key, record in sorted(selected.items())]
        manifest['journeys'][label] = {'project': project, 'entries': entries}
        for language in ('ko', 'en'):
            name = f'{label}-{language}.html'
            files[name] = reading_html(entries, language)
            links.append(f'<li><a href="{name}">{escape(label)} · {language}</a></li>')
    files['index.html'] = document('최초 게시본 검토', '''<p>각 범위와 언어의 최초 게시 내용을
제공합니다. 본문은 실제로 저장된 표현입니다. 이 자료는 미게시 초안, 같은 시각의 Viewer
화면, 최초 완료 응답, 최종 결과와 구분됩니다. 자료가 보존되지 않은 항목은 상태로 표시합니다.</p>
<p>First admitted content by scope and language. The exact authored text is retained.
This review archive records different publication times and has no claims about
unpublished drafts or the rendered Viewer at those times.</p><ul>''' + ''.join(links) + '</ul>')
    manifest['presentation_sha256'] = {name: hashlib.sha256(text.encode()).hexdigest() for name, text in files.items()}
    files['first-publications.json'] = json.dumps(manifest, ensure_ascii=False, indent=2) + '\n'
    with zipfile.ZipFile(destination, 'x', compression=zipfile.ZIP_DEFLATED, compresslevel=6) as archive:
        for name, text in files.items():
            archive.writestr(name, text)
    with zipfile.ZipFile(destination) as archive:
        if archive.testzip() is not None or any(archive.read(name) != text.encode() for name, text in files.items()):
            raise campaign.CampaignError('first publication archive did not verify')
    return {'archive': str(destination), 'sha256': campaign.harness.sha256(destination),
            'states': {state: sum(e['state'] == state for j in manifest['journeys'].values() for e in j['entries'])
                       for state in ('preserved', 'unavailable', 'not_observed')}}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--campaign-root', required=True, type=Path)
    parser.add_argument('--archive', required=True, type=Path)
    args = parser.parse_args()
    print(json.dumps(export(args.campaign_root.resolve(), args.archive.resolve())))
