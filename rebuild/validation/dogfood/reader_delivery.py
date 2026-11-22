"""Check actual read paths in a verified collection's native Viewer exports."""
from html.parser import HTMLParser
from pathlib import Path
import hashlib
import json
import re

import collection_runs


class ReadingPaths(HTMLParser):
    VOID = frozenset('area base br col embed hr img input link meta param source track wbr'.split())

    def __init__(self, language, works):
        super().__init__()
        self.language = language
        self.works = set(works)
        self.stack = []
        self.editions = set()
        self.repository_publications = {'repository_intro': set(), 'repository_article': set()}
        self.verification = {work: set() for work in works}
        self.verification_headings = []
        self.check_links = {work: set() for work in works}
        self.html_language = None
        self.snapshot_identity = None

    def handle_starttag(self, tag, attributes):
        a = dict(attributes)
        classes = set(a.get('class', '').split())
        parent = self.stack[-1][1:] if self.stack else ('', None, '', '', None, None, '')
        path, work, group, anchor, publication, verification_section, parent_id = parent
        element = a.get('id', '')
        if tag == 'html':
            self.html_language = a.get('lang')
        if tag == 'body':
            self.snapshot_identity = tuple(a.get(k) for k in ('data-viewer-mode', 'data-project-id', 'data-requested-language'))
        if 'repository-card' in classes:
            path, publication = 'repository_intro', None
        elif 'snapshot-page' in classes and element == 'repository-explanation':
            path, publication = 'repository_article', None
        elif 'snapshot-page' in classes and element.startswith('work-') and element[5:] in self.works:
            path, work, group, anchor, publication, verification_section = 'work', element[5:], '', '', None, None
        elif classes & {'decision-reading', 'related-decision', 'decision-document'}:
            path = ''
        group = a.get('data-reading-group', group)
        if (path == 'work' and group == 'work' and tag == 'section'
                and {'article-section', 'verification-reading'} <= classes):
            verification_section = len(self.verification_headings)
            self.verification_headings.append({})
        anchor = element or anchor
        marker = a.get('data-reader-publication', '')
        bound_publication = marker if re.fullmatch('[0-9a-f]{32}', marker) else None
        publication = bound_publication or publication
        role = a.get('data-question')
        exact_language = a.get('data-content-language', a.get('lang')) == self.language
        if path == 'repository_intro':
            if tag == 'p' and bound_publication and exact_language:
                self.editions.add((None, path))
                self.repository_publications[path].add(bound_publication)
            if tag == 'a' and 'repository-reading-link' in classes and a.get('href') == '#repository-explanation':
                self.editions.add((None, 'repository_link'))
        elif path == 'repository_article':
            if role and role not in ('Heading', 'Synopsis', 'SectionHeading', 'Limits') and publication and exact_language:
                self.editions.add((None, path))
                self.repository_publications[path].add(publication)
        elif path == 'work':
            publication_scope = a.get('data-publication-scope')
            if publication_scope == 'name' and a.get('data-title-basis') == 'generated-interpretation' and exact_language:
                self.editions.add((work, 'name'))
            if publication_scope == 'summary':
                group = 'summary'
            if group == 'summary' and role == 'Synopsis' and exact_language:
                self.editions.add((work, 'summary'))
            if group in ('work', 'checks') and role and role not in ('Heading', 'Synopsis', 'SectionHeading', 'Limits') and publication and exact_language:
                self.editions.add((work, 'article'))
                if role == 'Verification' and group == 'work':
                    self.verification[work].add((anchor, verification_section, publication))
            if (group == 'work' and verification_section is not None and tag in ('h2', 'h3', 'h4')
                    and role == 'SectionHeading' and exact_language and publication):
                # The Viewer can link to the heading unit around the heading.
                headings = self.verification_headings[verification_section]
                headings.setdefault(publication, set()).update(filter(None, (parent_id, element)))
            if group == 'checks' and tag == 'a' and a.get('href', '').startswith('#'):
                self.check_links[work].add(a['href'][1:])
        if tag not in self.VOID:
            self.stack.append((tag, path, work, group, anchor, publication, verification_section, element))

    def handle_startendtag(self, tag, attributes):
        self.handle_starttag(tag, attributes)
        if tag not in self.VOID:
            self.handle_endtag(tag)

    def handle_endtag(self, tag):
        for index in range(len(self.stack) - 1, -1, -1):
            if self.stack[index][0] == tag:
                del self.stack[index:]
                break

    def missing(self):
        expected = {(None, scope) for scope in ('repository_intro', 'repository_link', 'repository_article')}
        expected.update((work, scope) for work in self.works for scope in ('name', 'summary', 'article'))
        missing = expected - self.editions
        intro, article = self.repository_publications.values()
        if intro and article and not intro & article:
            missing.add((None, 'repository_publication_binding'))
        missing.update((work, 'verification_navigation') for work in self.works
                       if any(not self.verification_reachable(work, *target) for target in self.verification[work]))
        return [{'work': work, 'scope': scope} for work, scope in sorted(missing, key=lambda p: (p[0] or '', p[1]))]

    def verification_reachable(self, work, anchor, section, publication):
        links = self.check_links[work]
        if anchor in links:
            return True
        return section is not None and bool(links & self.verification_headings[section].get(publication, set()))


def verify(root: Path, languages):
    """Leave incomplete reader evidence collectible, with a separate delivery verdict."""
    c = collection_runs.api()
    publication = collection_runs.verify_publication(root)
    if publication['collection_state'] != 'collected':
        raise c.CampaignError('reader verification needs a collected campaign')
    evidence = c.read_json(root / 'evidence-set.json')
    rows = []
    for journey in evidence['journey_final_evidence']:
        binding = journey['artifact_inventory']['viewer_snapshot']
        summary = json.loads(c.document_realization.bound_bytes(root, root / binding['file']))
        if (summary['candidate_head'] != evidence['candidate_head']
                or summary['project_id'] != journey['project_id']):
            raise c.CampaignError('reader snapshot summary has the wrong candidate or Project')
        for language in languages:
            row = {'journey': journey['journey_id'], 'project': journey['project_id'], 'language': language}
            snapshot = summary.get('reader_snapshots', {}).get(language)
            if not snapshot or snapshot.get('status') != 'passed':
                rows.append(row | {'missing': [{'work': None, 'scope': 'localized_snapshot'}]})
                continue
            content = c.document_realization.bound_bytes(root, root / snapshot['relative_evidence_path'])
            if (snapshot['requested_language'] != language or len(content) != snapshot['bytes']
                    or hashlib.sha256(content).hexdigest() != snapshot['sha256']):
                raise c.CampaignError('reader snapshot differs from its exact language binding')
            paths = ReadingPaths(language, journey['ordered_work_item_ids'])
            paths.feed(content.decode('utf-8'))
            paths.close()
            if (paths.html_language != snapshot['locale']
                    or paths.snapshot_identity != ('snapshot', journey['project_id'], language)):
                raise c.CampaignError('reader snapshot locale, language or Project differs from its binding')
            rows.append(row | {'snapshot_sha256': snapshot['sha256'], 'missing': paths.missing()})
    return {'kind': 'campaign_reader_delivery', 'candidate_head': evidence['candidate_head'],
            'collection_publication': publication['publication_id'], 'rows': rows,
            'state': 'incomplete' if any(row['missing'] for row in rows) else 'complete',
            'semantic_quality_verified': False}
