"""Small synthetic converter files for the offline genre table."""
import hashlib
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
import zipfile

SCRIPT = Path(__file__).resolve().parents[2] / "scripts/picco-genres.py"


def converted(source):
    checksum = hashlib.md5(source, usedforsecurity=False).hexdigest().encode()
    # Root, one field vector, one (name, value) pair and its two strings.
    strings = struct.pack('<I', 6) + b'md5sum' + struct.pack('<I', 32) + checksum
    fields = struct.pack('<8I', 4, 0, 4, 1, 4, 0, 8, 14) + strings
    header = bytearray(104)
    header[40:48] = b'\x00\x01\x00\x03BFPE'
    struct.pack_into('<II', header, 48, len(header), len(fields))
    struct.pack_into('<I', header, 96, len(header) + len(fields))
    return header + fields


class GenreTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def invoke(self, *options):
        return subprocess.run([sys.executable, str(SCRIPT), self.root, self.root, *options],
                              capture_output=True, timeout=10)

    def test_hash_matches_xml_even_when_renamed_zipped_or_duplicated(self):
        xml = ('<?xml version="1.0" encoding="windows-1251"?>'
               '<FictionBook xmlns="urn:test"><description><title-info>'
               '<genre>sf_fantasy, Приключения</genre><genre>sf_fantasy</genre>'
               '<genre>Категория: лишний разделитель</genre>'
               '<genre>Общий</genre><genre>unrecognised</genre>'
               '</title-info></description></FictionBook>').encode('cp1251')
        with zipfile.ZipFile(self.root/'source.zip', 'w') as z:
            z.writestr("book.fb2", xml)
        opub = converted(xml)
        (self.root/'new.opub').write_bytes(opub)
        (self.root/'again.OPUB').write_bytes(opub)
        (self.root/'source.opub').write_bytes(converted(xml + b' '))
        (self.root/'corrupt.opub').write_bytes(opub[:-8])
        run = self.invoke()
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(run.stdout.decode(), hashlib.sha256(opub).hexdigest()
                         + '\tsf_fantasy,adventure,Общий\n')

    def test_epub_keeps_only_known_genres_and_preserves_existing_files(self):
        path = self.root/'novel.epub'
        with zipfile.ZipFile(path, 'w') as z:
            z.writestr('META-INF/container.xml',
                       '<container><rootfile full-path="book.opf"/></container>')
            z.writestr('book.opf', '<package><metadata><subject>Фэнтези</subject>'
                       '<subject>Unknown Author</subject></metadata></package>')
        opub = converted(path.read_bytes())
        (self.root/'novel.opub').write_bytes(opub)
        output = self.root/'genres.tsv'
        run = self.invoke('-o', output)
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(output.read_text(), hashlib.sha256(opub).hexdigest() + '\tsf_fantasy\n')
        output.write_text('keep')
        self.assertNotEqual(self.invoke('-o', output).returncode, 0)
        self.assertEqual(output.read_text(), 'keep')


if __name__ == '__main__':
    unittest.main()
