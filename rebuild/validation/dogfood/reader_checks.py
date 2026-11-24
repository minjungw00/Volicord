"""Verify an operator-declared set of observable checks against a Viewer export."""

import argparse
from html.parser import HTMLParser
import json
from pathlib import Path
import re


class WorkReading(HTMLParser):
    VOID = frozenset('area base br col embed hr img input link meta param source track wbr'.split())

    def __init__(self, work):
        super().__init__(convert_charrefs=True)
        self.work = 'work-' + work
        self.stack = []
        self.found = False
        self.text = []
        self.blocks = []

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        selected, reading, code = self.stack[-1][1:] if self.stack else (False, False, None)
        if tag == 'section' and attrs.get('id') == self.work:
            selected = self.found = True
        if selected and attrs.get('data-reading-group') in ('work', 'checks'):
            reading = True
        if reading and tag == 'code' and 'data-example-language' in attrs:
            code = []
            self.blocks.append((attrs['data-example-language'], code))
        if tag not in self.VOID:
            self.stack.append((tag, selected, reading, code))

    def handle_endtag(self, tag):
        for index in range(len(self.stack) - 1, -1, -1):
            if self.stack[index][0] == tag:
                del self.stack[index:]
                break

    def handle_data(self, text):
        if self.stack and self.stack[-1][2]:
            self.text.append(text)
            block = self.stack[-1][3]
            if block is not None:
                block.append(text)


def example_objects(documents):
    for document in documents:
        try:
            parsed = json.loads(document)
        except ValueError:
            continue
        if isinstance(parsed, dict):
            yield parsed


def has_required_fields(objects, required):
    return any(all(key in obj and obj[key] is not None for key in required) for obj in objects)


def inspect(content, work, contract):
    if set(contract) - {'json_examples', 'json_lines', 'measurements'}:
        raise ValueError('unknown reader check')
    reader = WorkReading(work)
    reader.feed(content)
    reader.close()
    if not reader.found:
        return ['missing_work']
    issues = []
    objects = list(example_objects(''.join(lines) for language, lines in reader.blocks if language == 'json'))
    for index, required in enumerate(contract.get('json_examples', [])):
        if not has_required_fields(objects, required):
            issues.append(f'missing_executable_example:{index}:{",".join(required)}')
    text_lines = [line for language, lines in reader.blocks if language == 'text'
                  for line in ''.join(lines).splitlines()]
    for index, example in enumerate(contract.get('json_lines', [])):
        prefix, required = example['prefix'], example['fields']
        if not isinstance(prefix, str) or not prefix or prefix.splitlines() != [prefix]:
            raise ValueError('expected an exact nonempty JSON example line prefix')
        objects = example_objects(line[len(prefix):] for line in text_lines if line.startswith(prefix))
        if not has_required_fields(objects, required):
            issues.append(f'missing_prefixed_json_example:{index}:{",".join(required)}')
    text = re.sub(r'(?<=\d),(?=\d{3}(?:\D|$))', '', ' '.join(reader.text))
    for index, required in enumerate(contract.get('measurements', [])):
        if not all(re.search(r'(?<![\d.])' + re.escape(value) + r'(?![\d.])', text) for value in required):
            issues.append(f'missing_measurement:{index}:{",".join(required)}')
    return issues


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--snapshot', required=True, type=Path)
    parser.add_argument('--work', required=True)
    parser.add_argument('--contract', required=True, type=Path)
    args = parser.parse_args()
    if not re.fullmatch(r'[a-f0-9]{32}', args.work):
        parser.error('expected an exact Work ID')
    contract = json.loads(args.contract.read_bytes())
    issues = inspect(args.snapshot.read_text(), args.work, contract)
    print(json.dumps({'work': args.work, 'state': 'incomplete' if issues else 'complete', 'issues': issues}))
    return int(bool(issues))


if __name__ == '__main__':
    raise SystemExit(main())
