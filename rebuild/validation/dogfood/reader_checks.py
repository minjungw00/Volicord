"""Verify an operator-declared set of observable checks against a Viewer export."""

import argparse
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import shlex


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


def has_piped_object_extraction(line, sed_prefix, fields):
    """Recognize a literal stderr file piped to a quoted jq object projection."""
    for pipe in re.finditer(r'\|\s*jq(?=\s)', line):
        try:
            source = shlex.shlex(line[:pipe.start()], posix=True, punctuation_chars=True)
            source.whitespace_split = True
            source.commenters = ''
            sed = list(source)
            jq_args = line[pipe.end():]
            flags_and_filter = shlex.split(jq_args)
        except ValueError:
            continue
        if len(sed) != 4 or sed[:3] != sed_prefix or not sed[3] or sed[3].startswith('-'):
            continue
        if re.search(r'[$`*?\[\]]', sed[3]) or not flags_and_filter:
            continue
        flags, program = flags_and_filter[:-1], flags_and_filter[-1]
        if not all(re.fullmatch(r'-[cer]+', flag) or flag in {
                '--compact-output', '--exit-status', '--raw-output'} for flag in flags):
            continue
        quoted = re.search(r'''(?:^|\s)(['"])(\{[^'"]+\})\1\s*$''', jq_args)
        if not quoted or quoted[2] != program:
            continue
        names = [member.strip() for member in program[1:-1].split(',')]
        if len(names) == len(fields) and set(names) == set(fields):
            return True
    return False


def has_paired_extraction(blocks, prefix, fields):
    """Recognize the supported literal sed-to-jq example without executing prose."""
    if not all(isinstance(field, str) and re.fullmatch(r'[a-zA-Z_][a-zA-Z0-9_]*', field) for field in fields):
        raise ValueError('extract fields must be simple JSON member names')
    expression = r'\[\s*' + r'\s*,\s*'.join(re.escape('.' + field) for field in fields) + r'\s*\]\s*\|\s*@tsv'
    sed_prefix = ['sed', '-n', 's/^' + prefix + '//p']
    for language, text in blocks:
        if language not in {'sh', 'bash'}:
            continue
        lines = text.splitlines()
        if any(has_piped_object_extraction(line, sed_prefix, fields) for line in lines):
            return True
        for source, output in zip(lines, lines[1:]):
            # A shell continues the same pipeline on the line after a pipe.
            # Apply the same restricted command and argument checks as above.
            if source.rstrip().endswith('|') and has_piped_object_extraction(
                f'{source} {output}', sed_prefix, fields,
            ):
                return True
            try:
                sed, jq = shlex.split(source), shlex.split(output)
            except ValueError:
                continue
            if (len(sed) == 6 and sed[:3] == sed_prefix and sed[4] == '>'
                    and len(jq) == 4 and jq[:2] == ['jq', '-er'] and jq[3] == sed[5]
                    and re.fullmatch(expression, jq[2])):
                return True
    return False


def inspect_json_lines(blocks, examples):
    issues = []
    lines = [line for lang, text in blocks if lang == 'text' for line in text.splitlines()]
    for index, example in enumerate(examples):
        prefix, required = example['prefix'], example['fields']
        if not isinstance(prefix, str) or not prefix or prefix.splitlines() != [prefix]:
            raise ValueError('expected an exact nonempty JSON example line prefix')
        if set(example) - {'prefix', 'fields', 'extract_fields'}:
            raise ValueError('unknown JSON line check')
        objects = list(example_objects(line[len(prefix):] for line in lines if line.startswith(prefix)))
        extracted = example.get('extract_fields')
        if not has_required_fields(objects, required):
            issues.append(f'missing_prefixed_json_example:{index}:{",".join(required)}')
        elif extracted is not None:
            if (not isinstance(extracted, list) or not extracted or len(set(extracted)) != len(extracted)
                    or not set(extracted) <= set(required) or re.search(r'[/\\^$.*\[\]]', prefix)):
                raise ValueError('invalid literal extraction contract')
            if (len(objects) != 1 or set(objects[0]) != set(required)
                    or not all(isinstance(objects[0][key], str) and objects[0][key] for key in extracted)
                    or not has_paired_extraction(blocks, prefix, extracted)):
                issues.append(f'unusable_published_extraction:{index}:{",".join(extracted)}')
    return issues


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
    issues.extend(inspect_json_lines([(language, ''.join(lines)) for language, lines in reader.blocks],
                                     contract.get('json_lines', [])))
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
