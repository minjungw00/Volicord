"""Prepare one campaign's Fontconfig and inventory its actual Korean coverage."""

import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import subprocess
from xml.etree import ElementTree as xml


def prepare(output, directories):
    output = output.resolve()
    roots = tuple(sorted({path.resolve(strict=True) for path in directories}))
    if any(not path.is_dir() for path in roots):
        raise ValueError('supplemental font paths must be directories')
    if output.exists():
        raise FileExistsError(output)
    output.mkdir(parents=True)
    tree = xml.Element('fontconfig')
    xml.SubElement(tree, 'include').text = '/etc/fonts/fonts.conf'
    for root in roots:
        xml.SubElement(tree, 'dir').text = str(root)
    xml.SubElement(tree, 'cachedir').text = str(output / 'cache')
    config = output / 'fonts.conf'
    xml.ElementTree(tree).write(config, encoding='utf-8', xml_declaration=True)
    fonts = subprocess.run(['fc-list', '--format', '%{file}\n', ':lang=ko'], check=True,
                           capture_output=True, text=True, timeout=120,
                           env={**os.environ, 'FONTCONFIG_FILE': str(config)})
    paths = sorted({Path(line) for line in fonts.stdout.splitlines() if line})
    inventory = []
    for path in paths:
        with path.open('rb') as stream:
            inventory.append({'file': str(path), 'sha256': file_digest(stream, 'sha256').hexdigest()})
    result = {'state': 'ready' if paths else 'font_prerequisite_blocked', 'config': str(config),
              'font_directories': [str(path) for path in roots], 'korean_fonts': inventory}
    (output / 'font-inventory.json').write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', required=True, type=Path)
    parser.add_argument('--font-directory', type=Path, action='append', default=[])
    args = parser.parse_args()
    result = prepare(args.output, args.font_directory)
    print(json.dumps(result, ensure_ascii=False))
    return int(result['state'] != 'ready')


if __name__ == '__main__':
    raise SystemExit(main())
