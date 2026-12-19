"""Regression checks for the release builder. Does not publish or download anything."""

import hashlib
import io
import json
from pathlib import Path
import stat
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile

from inventory import check_mpl_sources
import package as release
from smoke import checksums, inventory_check


class PackageTests(unittest.TestCase):
    def setUp(self):
        self.payload = {release.EXE: b"binary", "LICENSE": b"license"}

    def test_portable_archive_is_repeatable(self):
        first = release.zip_bytes(self.payload)
        second = release.zip_bytes(dict(reversed(self.payload.items())))
        self.assertEqual(first, second)
        release.verify_zip(first, self.payload)

    def test_missing_extra_or_corrupt_file_fails(self):
        for changed in (
            {"LICENSE": b"license"},
            dict(self.payload, extra=b"unexpected"),
            dict(self.payload, LICENSE=b"changed"),
        ):
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                release.verify_zip(release.zip_bytes(changed), self.payload)

    def test_zip_link_fails_even_with_matching_bytes(self):
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, mode="w") as archive:
            entry = zipfile.ZipInfo("file")
            entry.create_system = 3
            entry.external_attr = (stat.S_IFLNK | 0o777) << 16
            archive.writestr(entry, b"name")
        with self.assertRaisesRegex(ValueError, "entry type"):
            release.verify_zip(buf.getvalue(), {"file": b"name"})

    def test_npm_rejects_duplicate_entries_links_and_changed_content(self):
        for case in ("duplicate", "link", "changed", "extra"):
            buf = io.BytesIO()
            with tarfile.open(fileobj=buf, mode="w:gz") as archive:
                entry = tarfile.TarInfo("package/LICENSE")
                if case == "link":
                    entry.type = tarfile.SYMTYPE
                    entry.linkname = "file"
                else:
                    entry.size = 1
                archive.addfile(entry, io.BytesIO(b"X" if case == "changed" else b"A"))
                if case == "duplicate":
                    archive.addfile(entry, io.BytesIO(b"A"))
                if case == "extra":
                    archive.addfile(tarfile.TarInfo("package/.npmrc"))
            with self.subTest(case=case), self.assertRaises(ValueError):
                release.verify_npm(buf.getvalue(), {"LICENSE": b"A"})

    def test_output_is_confined_to_its_directory(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder)
            with self.assertRaises(ValueError):
                release.write_tree(path / "dist", {"../outside": b"test"})
            self.assertFalse((path / "outside").exists())

    def test_reject_modified_checksum_and_unexpected_file(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            data = b"original"
            filename = "sample.zip"
            digest = hashlib.sha256(data).hexdigest()
            (root / filename).write_bytes(data)
            listing = root / "SHA256SUMS.txt"
            listing.write_text(f"{digest}  {filename}\n")
            checksums(root, {filename})
            listing.write_text(f"{'0' * 64}  {filename}\n")
            with self.assertRaisesRegex(ValueError, "Checksum mismatch"):
                checksums(root, {filename})
            listing.write_text(f"{digest}  ../unexpected.zip\n")
            with self.assertRaisesRegex(ValueError, "Unexpected checksum"):
                checksums(root, {filename})

    def test_reject_stale_sbom_and_disconnected_graph(self):
        checksum = "e" * 64
        app = {"bom-ref": "app", "name": release.NAME, "version": "1.0.0",
               "hashes": [{"alg": "SHA-256", "content": checksum}]}
        graph = [{"ref": "app", "dependsOn": ["dep"]}, {"ref": "dep", "dependsOn": []}]
        sbom = {"metadata": {"component": app}, "dependencies": graph,
                "components": [{"bom-ref": "dep"}]}
        inventory_check(sbom, "1.0.0", checksum)
        with self.assertRaisesRegex(ValueError, "SBOM checksum"):
            inventory_check(sbom, "1.0.0", "0" * 64)
        graph[0]["dependsOn"] = []
        with self.assertRaisesRegex(ValueError, "Unreachable component"):
            inventory_check(sbom, "1.0.0", checksum)

    def test_mpl_list_matches_bundled_sources(self):
        files = {"licenses/sources/sample-1.0.crate": b"source"}
        note = "[sample](https://static.crates.io/crates/sample/sample-1.0.crate)"
        check_mpl_sources(files, note)
        with self.assertRaisesRegex(ValueError, "MPL"):
            check_mpl_sources(files, note.replace("1.0", "1.1"))

    def test_only_staged_manifest_is_installable(self):
        source = json.loads((release.ROOT / "package.json").read_bytes())
        staged = release.manifest()
        self.assertTrue(source["private"])
        self.assertIn("prepack", source["scripts"])
        self.assertNotIn("scripts", staged)
        self.assertNotIn("private", staged)
        self.assertEqual(staged["bin"], {release.NAME: release.LAUNCHER})

    def test_reject_inconsistent_distribution_metadata(self):
        source = json.loads((release.ROOT / "package.json").read_bytes())
        for field, value in (
            ("name", "md-converters"), ("version", "0.0.0"), ("private", False),
            ("os", ["linux"]), ("cpu", ["arm64"]), ("engines", {"node": ">=10"}),
            ("license", "ISC"), ("author", ""), ("bin", {}), ("dependencies", {"extra": "*"}),
        ):
            with self.subTest(field=field), patch.object(
                Path, "read_bytes", return_value=json.dumps({**source, field: value}).encode()
            ), self.assertRaises(ValueError):
                release.manifest()


if __name__ == "__main__":
    unittest.main()
