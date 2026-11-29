#!/usr/bin/env python3
"""Export originally admitted campaign prose for local first-publication review."""
import argparse
from contextlib import closing, contextmanager
import hashlib
from html import escape
import json
from pathlib import Path
import re
import shutil
import sqlite3
import tempfile
import zipfile

from campaign_artifacts import CampaignError, read_evidence_set_artifact, register_artifact, write_json
from collection_runs import runtime_path
from evidence_paths import bounded_read, decode_json_object, digest, sha256
import explanation_evidence


SCOPE = re.compile(r'explanation:(work_name|work_summary|work|decision|repository):([0-9a-f]+):(en|ko)')
LIMIT = 164_864  # Product's retained explanation envelope limit.
INDEX_PATH = 'collection/first-publication-index.json'
INDEX_KIND = 'dogfood_first_publication_index'
PUBLICATION_FIELDS = ('id', 'kind', 'purpose', 'created_at_unix_micros')


def lifecycle_records(records):
    if (not isinstance(records, list) or any(
            not isinstance(record, dict)
            or not all(isinstance(record.get(field), str) for field in ('id', 'kind', 'purpose'))
            or re.fullmatch('[0-9a-f]{32}', record['id']) is None
            or record.get('state') not in ('current', 'stale', 'invalidated', 'deleted')
            or type(record.get('created_at_unix_micros')) is not int
            for record in records) or len({record['id'] for record in records}) != len(records)):
        raise CampaignError('first publication lifecycle records are malformed')
    return records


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


def edition_basis(key, record):
    kind, subject, language = key
    result = {'kind': kind, 'language': language, 'subject': subject or None, 'state': 'not_observed'}
    if record is not None:
        result.update(publication=record['id'], created_at_unix_micros=record['created_at_unix_micros'])
    return result


def retained_prose(connection, project, key, record):
    result = edition_basis(key, record)
    if record is None:
        return result
    kind, _, language = key
    publication = record['id']
    purpose = record['purpose']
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
        raise CampaignError('first publication body disagrees with exact identity')
    return result | {
        'state': 'preserved', 'subject': subject, 'original_sha256': hashlib.sha256(body).hexdigest(),
        'paragraphs': [{'question': unit['question'], 'text': unit['text']} for unit in realization['paragraphs']],
        'diagrams': realization['diagrams'],
    }


@contextmanager
def private_lifecycle(binary, runtime, project):
    """Observe Product lifecycle metadata in a private, verified Runtime copy."""
    runtime = runtime_path(str(runtime))
    if not (runtime / 'privacy.sqlite3').is_file():
        raise CampaignError('original Privacy store is unavailable')
    with tempfile.TemporaryDirectory(prefix='volicord-first-publication-') as private:
        clone = Path(private)
        stores = [runtime / name for name in ('canonical.sqlite3', 'privacy.sqlite3', 'forgetting.sqlite3')]
        inputs = [*stores, *(db.with_name(db.name + '-wal') for db in stores)]
        def hashes():
            return {file: sha256(file) for file in inputs if file.is_file()}
        before = hashes()
        for file, expected in before.items():
            destination = clone / file.name
            shutil.copyfile(file, destination)
            if sha256(destination) != expected:
                raise CampaignError('campaign database changed during first publication capture')
        if hashes() != before:
            raise CampaignError('campaign database changed during first publication capture')
        status, _ = explanation_evidence.invoke(binary, clone, project, ['privacy', 'status'])
        if not isinstance(status, dict) or status.get('project_id') != project or status.get('operation') != 'privacy_status':
            raise CampaignError('first publication metadata is not bound to this Project')
        yield lifecycle_records(status.get('managed_records')), clone / 'privacy.sqlite3'


def journey_scope(journey):
    return {'project_id': journey['project_id'], 'work_item_ids': journey['ordered_work_item_ids']}


def unavailable_index(manifest, reason):
    return {'kind': INDEX_KIND, 'schema_version': 1, 'candidate_head': manifest['candidate_head'],
        'campaign_id': manifest['campaign_id'], 'journeys': {
            j['journey_id']: journey_scope(j) | {'state': 'unavailable', 'reason': reason, 'records': []}
            for j in manifest['journey_final_evidence']
        }}


def read_index(root, manifest, *, read_member=bounded_read):
    if INDEX_PATH not in manifest['artifacts']:
        return None
    data = read_evidence_set_artifact(root, manifest, INDEX_PATH, read_member=read_member)
    index = decode_json_object(data, INDEX_PATH)
    if (index.get('kind') != INDEX_KIND or type(index.get('schema_version')) is not int
            or index['schema_version'] != 1
            or any(index.get(key) != manifest[key] for key in ('candidate_head', 'campaign_id'))
            or not isinstance(index.get('journeys'), dict)
            or index['journeys'].keys() != manifest['journeys'].keys()):
        raise CampaignError('invalid frozen first publication index')
    for journey in manifest['journey_final_evidence']:
        entry = index['journeys'][journey['journey_id']]
        if (not isinstance(entry, dict)
                or any(entry.get(key) != value for key, value in journey_scope(journey).items())
                or not isinstance(entry.get('records'), list)
                or entry.get('state') not in ('observed', 'unavailable')
                or (entry['state'] == 'unavailable' and (entry['records'] or not entry.get('reason')))):
            raise CampaignError('first publication index differs from the collected Journey scope')
        records = lifecycle_records(entry['records'])
        first = select_first(records, set(entry['work_item_ids']))
        if len(records) != sum(record is not None for record in first.values()):
            raise CampaignError('first publication index contains an unknown or repeated edition scope')
    return data, index


def freeze_index(root, campaign, journeys, *, collected_source=None):
    """Seal exact publication identities while collecting, by committed order."""
    target = root / INDEX_PATH
    if collected_source is not None:
        previous = read_index(*collected_source)
        if previous is not None:
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(previous[0])
        else:
            write_json(target, unavailable_index(campaign | {'journey_final_evidence': journeys},
                'original collection has no frozen first publication index'))
    else:
        index = unavailable_index(campaign | {'journey_final_evidence': journeys},
            'original Runtime lifecycle evidence was unavailable during collection')
        for journey in journeys:
            label = journey['journey_id']
            runtime = campaign['journeys'][label]['runtime_home']
            project = journey['project_id']
            try:
                with private_lifecycle(Path(campaign['candidate_binary']), runtime, project) as (records, _):
                    first = select_first(records, set(journey['ordered_work_item_ids']))
                    selections = [
                        {field: record[field] for field in (*PUBLICATION_FIELDS, 'state')}
                        for _, record in sorted(first.items()) if record is not None
                    ]
            except (OSError, CampaignError):
                continue
            index['journeys'][label] = journey_scope(journey) | {'state': 'observed', 'records': selections}
        write_json(target, index)
    register_artifact(root, target)


def export_entries(binary, runtime, entry):
    selected = select_first(entry['records'], set(entry['work_item_ids']))
    if entry['state'] == 'unavailable':
        return [edition_basis(key, record) | {'state': 'unavailable', 'reason': entry['reason']}
                for key, record in sorted(selected.items())]
    if not entry['records']:
        return [edition_basis(key, record) for key, record in sorted(selected.items())]
    project = entry['project_id']
    with private_lifecycle(binary, runtime, project) as (records, database):
        current = {record['id']: record for record in records}
        with closing(sqlite3.connect(database.as_uri() + '?mode=ro', uri=True)) as db:
            schema = db.execute('SELECT schema_kind, schema_version FROM privacy_metadata WHERE singleton=1').fetchone()
            if schema != ('volicord-project-privacy', 2):
                raise CampaignError('first publication capture requires the verified Privacy schema')
            result = []
            for key, frozen in sorted(selected.items()):
                if frozen is None or frozen['state'] not in ('current', 'stale'):
                    result.append(retained_prose(db, project, key, frozen))
                    continue
                record = current.get(frozen['id'])
                if record is None:
                    result.append(edition_basis(key, frozen) | {'state': 'unavailable',
                        'reason': 'frozen publication identity is absent from the retained Runtime'})
                    continue
                if any(record.get(field) != frozen[field] for field in PUBLICATION_FIELDS):
                    raise CampaignError('retained first publication identity changed')
                result.append(retained_prose(db, project, key, record))
            return result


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
    import campaign

    collected = campaign.read_collected_evidence(root)
    state, evidence = collected.campaign, collected.manifest
    sealed = read_index(root, evidence)
    index = sealed[1] if sealed is not None else unavailable_index(evidence,
        'original collection has no frozen first publication index')
    if any(journey['records'] for journey in index['journeys'].values()):
        campaign.verify_candidate_artifacts(state)
    binary = Path(state['candidate_binary'])
    manifest = {'candidate': state['candidate_head'],
                'basis': 'first admitted edition identity frozen at collection per scope and language',
                'first_publication_index_sha256': digest(sealed[0]) if sealed is not None else None,
                **collected.collection_reference(), 'journeys': {}}
    files = {}
    links = []
    for journey in evidence['journey_final_evidence']:
        label = journey['journey_id']
        project = journey['project_id']
        runtime = state['journeys'][label]['runtime_home']
        entries = export_entries(binary, runtime, index['journeys'][label])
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
            raise CampaignError('first publication archive did not verify')
    return {'archive': str(destination), 'sha256': sha256(destination),
            'states': {state: sum(e['state'] == state for j in manifest['journeys'].values() for e in j['entries'])
                       for state in ('preserved', 'unavailable', 'not_observed')}}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--campaign-root', required=True, type=Path)
    parser.add_argument('--archive', required=True, type=Path)
    args = parser.parse_args()
    print(json.dumps(export(args.campaign_root.resolve(), args.archive.resolve())))
