#!/usr/bin/env python3
"""Restore genre labels on a Picco using the original FB2 and EPUB files.

python3 scripts/picco-genres.py OPUB_FOLDER SOURCE_FOLDER ... -o output/picco-genres.tsv

Only the generated UTF-8 table goes to the card. The source files remain untouched.
"""
import argparse
import hashlib
import io
from pathlib import Path
import re
import struct
import sys
import xml.etree.ElementTree as ET
import zipfile

MAX_FILE = 128 * 1024 * 1024
MAX_XML = 1024 * 1024
# EPUB subjects can include character names, authors and settings. Only
# convert explicit genre labels from this reader's FictionBook vocabulary.
GENRES = {label.casefold(): code for code, label in re.findall(
    r'"(\w+)" => "([^"]+)"',
    (Path(__file__).resolve().parents[1] / "crates/folioink-reader/src/genres.rs").read_text("utf-8")
)}


def labels(values, epub=False):
    result = []
    for value in values:
        for tag in re.split('[,;]', value or ''):
            tag = tag.strip()
            code = GENRES.get(tag.casefold(), tag)
            if epub and code not in GENRES.values():
                continue
            if (code and ':' not in code and code.isprintable() and code.lower() != "unrecognised"
                    and len(code.encode()) <= 256 and code not in result):
                result.append(code)
    return tuple(result[:16])


def source_id(file):
    """Read only the bounded BFPE metadata block."""
    header = file.read(104)
    if len(header) != 104 or header[40:48] != b'\x00\x01\x00\x03BFPE':
        raise ValueError("expected BFPE v3")
    start, size = struct.unpack_from('<II', header, 48)
    if start < 104 or size > 16384 or start + size > MAX_FILE:
        raise ValueError("invalid metadata size")
    file.seek(start)
    data = file.read(size)

    def word(pos):
        return struct.unpack_from('<I', data, pos)[0]

    def ref(pos):
        return pos + word(pos)

    def string(pos):
        ptr = ref(pos)
        length = word(ptr)
        if ptr + 4 + length > len(data):
            raise ValueError("invalid string size")
        return data[ptr + 4:ptr + 4 + length]

    fields = ref(ref(0) + 4)
    if word(fields) > 128:
        raise ValueError("too many fields")
    ids = [string(pair + 8) for i in range(word(fields))
           if string((pair := ref(fields + 4 + i * 4)) + 4) == b'md5sum']
    if len(ids) != 1 or not re.fullmatch(b'[a-fA-F0-9]{32}', ids[0]):
        raise ValueError("missing or ambiguous source id")
    return ids[0].decode().lower()


def original(stream, epub=False):
    # Picco's converter stores MD5 of the original file (XML for zipped
    # FB2). Never guess from a title. Check duplicate sources with SHA-256.
    md5 = hashlib.md5(usedforsecurity=False)
    sha = hashlib.sha256()
    prefix = bytearray()
    length = 0
    while chunk := stream.read(65536):
        length += len(chunk)
        if length > MAX_FILE:
            raise ValueError("oversized source")
        md5.update(chunk)
        sha.update(chunk)
        if not epub and len(prefix) < MAX_XML:
            prefix.extend(chunk[:MAX_XML - len(prefix)])
    if epub:
        stream.seek(0)
        with zipfile.ZipFile(stream) as archive:
            def xml(name):
                if archive.getinfo(name).file_size > MAX_XML:
                    raise ValueError("oversized XML")
                return ET.fromstring(archive.read(name))
            root = xml('META-INF/container.xml').find('.//{*}rootfile')
            if root is None or 'full-path' not in root.attrib:
                raise ValueError("missing EPUB package")
            info = xml(root.attrib['full-path'])
            genres = labels((x.text for x in info.findall('{*}metadata/{*}subject')), epub=True)
    else:
        for _, el in ET.iterparse(io.BytesIO(prefix), events=('end',)):
            if el.tag.split('}')[-1] == 'title-info':
                genres = labels(x.text for x in el.findall('{*}genre'))
                break
        else:
            raise ValueError("missing title-info")
    return md5.hexdigest(), (sha.hexdigest(), genres)


def sources(path):
    ext = path.suffix.lower()
    if ext in ('.fb2', '.epub'):
        with path.open('rb') as file:
            yield original(file, ext == '.epub')
    elif ext in ('.zip', '.fbz'):
        with zipfile.ZipFile(path) as archive:
            for entry in archive.infolist():
                if entry.filename.lower().endswith('.fb2'):
                    with archive.open(entry) as file:
                        yield original(file)


def files(folder):
    if not folder.exists():
        raise FileNotFoundError(folder)
    for path in ([folder] if folder.is_file() else folder.rglob('*')):
        if not path.is_symlink() and path.is_file():
            yield path


def collect(opubs, folders):
    index, result = {}, {}
    failures = (OSError, ValueError, struct.error, ET.ParseError, LookupError,
                RuntimeError, zipfile.BadZipFile)
    for folder in folders:
        for path in files(folder):
            try:
                for key, value in sources(path):
                    if index.setdefault(key, value) != value:
                        index[key] = None
            except failures as error:
                print(f'Skipping {path.name}: {error}', file=sys.stderr)
    count = matched = tagged = 0
    for path in files(opubs):
        if path.suffix.lower() != '.opub':
            continue
        count += 1
        try:
            with path.open('rb') as file:
                data = index.get(source_id(file))
                if not data:
                    continue
                matched += 1
                if not data[1]:
                    continue
                file.seek(0)
                book = hashlib.file_digest(file, 'sha256').hexdigest()
                result[book] = data[1]
                tagged += 1
        except failures as error:
            print(f'Skipping {path.name}: {error}', file=sys.stderr)
    print(f'OPUB {count}, matched {matched}, tagged {tagged}, unique IDs {len(result)}',
          file=sys.stderr)
    return ''.join(key + '\t' + ','.join(tags) + '\n' for key, tags in sorted(result.items()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('opubs', type=Path)
    parser.add_argument('sources', nargs='+', type=Path)
    parser.add_argument('-o', '--output', type=Path, help='New TSV file (default: stdout)')
    args = parser.parse_args()
    table = collect(args.opubs, args.sources)
    if args.output:
        with args.output.open('x', encoding='utf-8', newline='\n') as file:
            file.write(table)
    else:
        sys.stdout.buffer.write(table.encode('utf-8'))


if __name__ == '__main__':
    main()
