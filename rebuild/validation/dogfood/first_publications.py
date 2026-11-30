#!/usr/bin/env python3
"""Export originally admitted campaign prose for local first-publication review."""
import argparse
from contextlib import contextmanager
import hashlib
from html import escape
import json
from pathlib import Path
import re
import shutil
import tempfile
import zipfile

from campaign_artifacts import CampaignError, json_bytes, read_evidence_set_artifact, register_artifact, write_json
from collection_runs import (
    ProductOutputLimitError, ProductReadReceiptError, install_cli_termination_handler, runtime_path,
)
from evidence_paths import bounded_read, decode_json_object, digest, sha256
import explanation_evidence
from publication import publish_file


SCOPE = re.compile(r'explanation:(work_name|work_summary|work|decision|repository):([0-9a-f]+):(en|ko)')
INDEX_PATH = 'collection/first-publication-index.json'
INDEX_KIND = 'dogfood_first_publication_index'
INDEX_VERSION = 2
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


def valid_body_digest(value):
    return isinstance(value, str) and re.fullmatch(r'sha256:[0-9a-f]{64}', value) is not None


def _verify_publication_batch(status, batch, project, bindings):
    observed = {}
    if (not isinstance(status, dict) or status.get('operation') != 'first_publication_evidence'
            or type(status.get('schema_version')) is not int or status['schema_version'] not in (1, 2)
            or status.get('project_id') != project or not isinstance(status.get('records'), list)
            or len(status['records']) != len(batch)):
        raise CampaignError('Product first publication receipt has the wrong scope')
    for request, result in zip(batch, status['records']):
        if not isinstance(result, dict) or result.get('id') != request['id']:
            raise CampaignError('Product first publication receipt has the wrong identity')
        expected = request.get('body_sha256')
        state = result.get('state')
        if state == 'unavailable':
            if (set(result) != {'id', 'state', 'reason'} or not isinstance(result['reason'], str)
                    or not result['reason']):
                raise CampaignError('invalid Product first publication unavailability')
            result['reason'].encode('utf-8')
        elif state == 'available':
            fields = {'id', 'state', 'body_sha256'} | ({'body_json'} if expected is not None else set())
            if status['schema_version'] == 2:
                fields.add('publication')
            if set(result) != fields or not valid_body_digest(result['body_sha256']):
                raise CampaignError('invalid Product first publication body proof')
            if 'publication' in fields:
                publication = lifecycle_records([result['publication']])[0]
                frozen = bindings.get(request['id']) if bindings is not None else None
                if (publication['id'] != request['id'] or (frozen is not None
                        and any(publication[field] != frozen[field] for field in PUBLICATION_FIELDS))):
                    raise CampaignError('retained first publication identity changed')
            if expected is not None:
                body = result['body_json']
                if result['body_sha256'] != expected or not isinstance(body, str):
                    raise CampaignError('Product first publication body differs from the sealed digest')
                encoded = body.encode('utf-8')
                if 'sha256:' + digest(encoded) != expected:
                    raise CampaignError('Product first publication body differs from the sealed digest')
                projection = decode_json_object(encoded, 'first publication body')
                if (set(projection) != {'paragraphs', 'diagrams'} or not isinstance(projection['diagrams'], list)
                        or not isinstance(projection['paragraphs'], list) or any(
                            not isinstance(unit, dict) or set(unit) != {'question', 'text'}
                            or not all(isinstance(value, str) for value in unit.values())
                            for unit in projection['paragraphs'])):
                    raise CampaignError('invalid Product first publication body projection')
                # JSON can escape lone surrogates, which cannot be exported as UTF-8.
                json.dumps(projection, ensure_ascii=False).encode('utf-8')
                result = result | {'body': projection}
        else:
            raise CampaignError('invalid Product first publication state')
        observed[request['id']] = result
    return observed


def _unavailable_proofs(batch, reason):
    return {request['id']: {'id': request['id'], 'state': 'unavailable', 'reason': reason}
            for request in batch}


def _read_publication_batch(binary, runtime, project, batch, bindings):
    try:
        with tempfile.TemporaryDirectory(prefix='volicord-first-publication-input-') as directory:
            path = Path(directory) / 'editions.json'
            write_json(path, batch)
            status, _ = explanation_evidence.invoke(binary, runtime, project,
                ['advanced', 'first-publication-evidence', '--input', str(path)])
    except (ProductReadReceiptError, ProductOutputLimitError) as error:
        return _unavailable_proofs(batch, str(error))
    except (OSError, CampaignError, RecursionError):
        return _unavailable_proofs(batch, 'Product first publication batch could not be read')
    try:
        return _verify_publication_batch(status, batch, project, bindings)
    except CampaignError as error:
        return _unavailable_proofs(batch, str(error))
    except (ValueError, RecursionError):
        return _unavailable_proofs(batch, 'invalid Product first publication response encoding')


def product_first_publications(binary, runtime, project, requests, *, bindings=None):
    """Retain verified batches independently."""
    observed = {}
    for start in range(0, len(requests), 16):
        batch = requests[start:start + 16]
        observed.update(_read_publication_batch(binary, runtime, project, batch, bindings))
    return observed


def product_first_publication_index(binary, runtime, project):
    status, _ = explanation_evidence.invoke(binary, runtime, project,
        ['advanced', 'first-publication-evidence', '--index'])
    if (not isinstance(status, dict) or status.get('project_id') != project
            or status.get('operation') != 'first_publication_index'
            or type(status.get('schema_version')) is not int or status['schema_version'] != 1):
        raise CampaignError('first publication metadata is not bound to this Project')
    return lifecycle_records(status.get('records'))


@contextmanager
def private_runtime(runtime):
    """Copy the local stores for Product evidence reads."""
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
        yield clone


def journey_scope(journey):
    return {'project_id': journey['project_id'], 'work_item_ids': journey['ordered_work_item_ids']}


def unavailable_index(manifest, reason, *, version=INDEX_VERSION):
    return {'kind': INDEX_KIND, 'schema_version': version, 'candidate_head': manifest['candidate_head'],
        'campaign_id': manifest['campaign_id'], 'journeys': {
            j['journey_id']: journey_scope(j) | {'state': 'unavailable', 'reason': reason, 'records': []}
            for j in manifest['journey_final_evidence']
        }}


def read_index(root, manifest, *, read_member=bounded_read, minimum_version=0):
    if INDEX_PATH not in manifest['artifacts']:
        if minimum_version:
            raise CampaignError('collection is missing its required sealed first publication index')
        return None
    data = read_evidence_set_artifact(root, manifest, INDEX_PATH, read_member=read_member)
    index = decode_json_object(data, INDEX_PATH)
    if (index.get('kind') != INDEX_KIND or type(index.get('schema_version')) is not int
            or index['schema_version'] not in (1, INDEX_VERSION)
            or index['schema_version'] < minimum_version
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
        if index['schema_version'] == INDEX_VERSION and any(
            'body_sha256' not in record or (
                record['body_sha256'] is not None and not valid_body_digest(record['body_sha256'])
            ) or (record['body_sha256'] is None and (
                not isinstance(record.get('unavailable_reason'), str) or not record['unavailable_reason']
            )) for record in records):
            raise CampaignError('first publication index has an invalid body digest or unavailable state')
    return data, index


def inherited_index_bytes(previous, manifest, *, version=INDEX_VERSION):
    """Derive the only valid replay from retained first-publication evidence."""
    if previous is None:
        return json_bytes(unavailable_index(manifest, 'original collection has no frozen first publication index',
            version=version))
    data, index = previous
    if index['schema_version'] == version:
        return data
    if index['schema_version'] != 1 or version != INDEX_VERSION:
        raise CampaignError('unsupported inherited first publication index version')
    upgraded = index | {'schema_version': version, 'journeys': {
        journey: entry | {'records': [
            record | {'body_sha256': None, 'unavailable_reason': 'original collection lacked an admitted body digest'}
            for record in entry['records']
        ]} for journey, entry in index['journeys'].items()
    }}
    return json_bytes(upgraded)


def freeze_index(root, campaign, journeys, *, collected_source=None):
    """Seal exact publication identities while collecting, by committed order."""
    target = root / INDEX_PATH
    if collected_source is not None:
        previous = read_index(*collected_source)
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(inherited_index_bytes(previous, campaign | {'journey_final_evidence': journeys}))
    else:
        index = unavailable_index(campaign | {'journey_final_evidence': journeys},
            'original Runtime lifecycle evidence was unavailable during collection')
        for journey in journeys:
            label = journey['journey_id']
            runtime = campaign['journeys'][label]['runtime_home']
            project = journey['project_id']
            binary = Path(campaign['candidate_binary'])
            try:
                with private_runtime(runtime) as clone:
                    records = product_first_publication_index(binary, clone, project)
                    first = select_first(records, set(journey['ordered_work_item_ids']))
                    selections = [
                        {field: record[field] for field in (*PUBLICATION_FIELDS, 'state')}
                        for _, record in sorted(first.items()) if record is not None
                    ]
                    proofs = product_first_publications(binary, clone, project,
                        [{'id': record['id']} for record in selections],
                        bindings={record['id']: record for record in selections})
                    for record in selections:
                        proof = proofs[record['id']]
                        record['body_sha256'] = proof.get('body_sha256')
                        if record['body_sha256'] is None:
                            record['unavailable_reason'] = proof['reason']
            except (ProductReadReceiptError, ProductOutputLimitError) as error:
                index['journeys'][label]['reason'] = str(error)
                continue
            except (OSError, CampaignError, RecursionError):
                continue
            index['journeys'][label] = journey_scope(journey) | {'state': 'observed', 'records': selections}
        write_json(target, index)
    register_artifact(root, target)


def export_entries(binary, runtime, entry):
    selected = select_first(entry['records'], set(entry['work_item_ids']))
    if entry['state'] == 'unavailable':
        return [edition_basis(key, record) | {'state': 'unavailable', 'reason': entry['reason']}
                for key, record in sorted(selected.items())]
    proven = [record for record in entry['records'] if record.get('body_sha256')]
    proofs = {}
    if proven:
        project = entry['project_id']
        requests = [{'id': frozen['id'], 'body_sha256': frozen['body_sha256']} for frozen in proven]
        try:
            with private_runtime(runtime) as clone:
                proofs = product_first_publications(binary, clone, project, requests,
                    bindings={record['id']: record for record in proven})
        except (OSError, CampaignError):
            proofs = _unavailable_proofs(requests, 'Original Journey Runtime could not be read for first publication export')
    result = []
    for key, frozen in sorted(selected.items()):
        basis = edition_basis(key, frozen)
        if frozen is None:
            result.append(basis)
            continue
        proof = proofs.get(frozen['id'], {})
        if proof.get('state') == 'available':
            result.append(basis | proof['body'] | {'state': 'preserved',
                'subject': SCOPE.fullmatch(frozen['purpose']).group(2), 'body_sha256': proof['body_sha256']})
        else:
            result.append(basis | {'state': 'unavailable',
                'reason': proof.get('reason', frozen.get('unavailable_reason', 'collection lacked an admitted body digest'))})
    return result


def document(title, content, language='ko'):
    return f'''<!doctype html><html lang="{language}"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>{escape(title)}</title>
<style>body{{max-width:70ch;margin:28px auto;padding:0 18px;font:16px/1.65 system-ui}}
h2{{border-top:1px solid #ccc;padding-top:1em}}article{{margin-bottom:2em}}
pre,p{{white-space:pre-wrap;overflow-wrap:anywhere}}small{{color:#505b64}}</style>
<h1>{escape(title)}</h1>{content}</html>'''


def reading_html(entries, language):
    status_labels = {'unavailable': '본문 열람 불가', 'not_observed': '게시 확인 기록 없음'} if language == 'ko' else {
        'unavailable': 'Body unavailable', 'not_observed': 'Publication unobserved',
    }
    blocks = []
    for entry in entries:
        if entry['language'] != language:
            continue
        identity = entry.get('publication') or entry.get('subject')
        status = status_labels.get(entry['state'])
        paragraphs = entry.get('paragraphs', [])
        title = next((p['text'] for p in paragraphs if p['question'] == 'heading'), entry['kind'])
        label = escape(' · '.join(part for part in (entry['kind'], identity, status) if part))
        prose = ''.join(f'<div><small>{escape(p["question"])}</small><p>{escape(p["text"])}</p></div>'
                        for p in paragraphs if p['question'] != 'heading')
        if 'reason' in entry:
            prose += f'<p>{escape(entry["reason"])}</p>'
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
    if any(record.get('body_sha256') for journey in index['journeys'].values() for record in journey['records']):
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
<p>First admitted content by scope and language. Available bodies retain the exact authored text.
Each edition without a readable body shows its status.
This review archive records different publication times and has no claims about
unpublished drafts or the rendered Viewer at those times.</p><ul>''' + ''.join(links) + '</ul>')
    manifest['presentation_sha256'] = {name: hashlib.sha256(text.encode()).hexdigest() for name, text in files.items()}
    files['first-publications.json'] = json.dumps(manifest, ensure_ascii=False, indent=2) + '\n'
    with publish_file(destination) as staged:
        with zipfile.ZipFile(staged, 'x', compression=zipfile.ZIP_DEFLATED, compresslevel=6) as archive:
            for name, text in files.items():
                archive.writestr(name, text)
        with zipfile.ZipFile(staged) as archive:
            if (archive.namelist() != list(files) or archive.testzip() is not None
                    or any(archive.read(name) != text.encode() for name, text in files.items())):
                raise CampaignError('first publication archive did not verify')
        archive_sha256 = sha256(staged)
    return {'archive': str(destination), 'sha256': archive_sha256,
            'states': {state: sum(e['state'] == state for j in manifest['journeys'].values() for e in j['entries'])
                       for state in ('preserved', 'unavailable', 'not_observed')}}


if __name__ == '__main__':
    install_cli_termination_handler()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--campaign-root', required=True, type=Path)
    parser.add_argument('--archive', required=True, type=Path)
    args = parser.parse_args()
    print(json.dumps(export(args.campaign_root.resolve(), args.archive.resolve())))
