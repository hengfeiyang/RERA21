"""Test the shipped data helper and download delegate offline on Apple Silicon."""
from io import BytesIO
from pathlib import Path
import stat
import struct
import subprocess
from tempfile import TemporaryDirectory
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[3]
MAC = ROOT / "tools/macos"
TOOL = ROOT / "target/aarch64-apple-darwin/release/rera21-asset-tool"
NAMES = ["language.mix", "multi.mix", "ra2.mix"]
# Tiny synthetic MIX with one unencrypted record.
MIX = struct.pack("<HIIII", 1, 5, 123, 0, 5) + b"hello"


class Assets(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.zip = self.root / "pack.zip"
        self.dest = self.root / "游戏 Data"

    def pack(self, names, compression=zipfile.ZIP_DEFLATED):
        with zipfile.ZipFile(self.zip, "w", compression) as output:
            for name in names:
                output.writestr(name, MIX)

    def run_helper(self, *args, success=True):
        run = subprocess.run([TOOL, *args], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0 if success else 1, run.stderr)

    def reject(self):
        self.run_helper("install", self.zip, self.dest, success=False)
        self.assertFalse(self.dest.exists())

    def test_download_and_install(self):
        self.pack(["data/" + n.upper() for n in NAMES] + ["data/other.exe", "__MACOSX/ra2.mix"])
        test = self.root / "download-test"
        subprocess.run(["xcrun", "clang", "-fobjc-arc", "-Wall", "-Wextra", "-Werror",
                        "-mmacosx-version-min=11.0", "-framework", "Foundation", MAC / "AssetDownload.m",
                        MAC / "tests/AssetDownloadTests.m", "-o", test], check=True)
        received = self.root / "received"
        subprocess.run([test, self.zip, received], check=True, timeout=20)
        self.run_helper("install", received, self.dest)
        self.assertEqual(sorted(p.name for p in self.dest.iterdir()), NAMES)
        self.run_helper("check", self.dest)
        for name in NAMES:
            self.assertEqual((self.dest / name).read_bytes(), MIX)

    def test_local_folder(self):
        self.dest.mkdir()
        for name in NAMES:
            (self.dest / name.upper()).write_bytes(MIX)
        self.run_helper("check", self.dest)
        (self.dest / "RA2.MIX").write_bytes(b"broken")
        self.run_helper("check", self.dest, success=False)
        (self.dest / "RA2.MIX").unlink()
        self.run_helper("check", self.dest, success=False)

    def test_never_overwrite_existing_pack(self):
        self.pack(NAMES, zipfile.ZIP_STORED)
        self.run_helper("install", self.zip, self.dest)
        sentinel = self.dest / "ra2.mix"
        sentinel.write_bytes(b"player data")
        self.run_helper("install", self.zip, self.dest, success=False)
        self.assertEqual(sentinel.read_bytes(), b"player data")

    def test_streamed_zip(self):
        # A browser can write the CRC and sizes after each member.
        class Stream(BytesIO):
            def seek(self, *args):
                raise OSError("not seekable")

        stream = Stream()
        with zipfile.ZipFile(stream, "w", zipfile.ZIP_STORED) as output:
            for name in NAMES:
                output.writestr(name, MIX)
        self.zip.write_bytes(stream.getvalue())
        self.run_helper("install", self.zip, self.dest)
        self.run_helper("check", self.dest)

    def test_nested_sets_missing_files_and_aliases(self):
        for names in (NAMES[:2], NAMES + ["RA2.MIX"], NAMES[:2] + ["other/ra2.mix"],
                      ["../" + n for n in NAMES], ["/" + n for n in NAMES]):
            with self.subTest(names=names):
                self.pack(names)
                self.reject()
                self.assertFalse((self.root / "ra2.mix").exists())

    def test_symlinks(self):
        alias = zipfile.ZipInfo("ra2.mix")
        alias.create_system = 3
        alias.external_attr = (stat.S_IFLNK | 0o777) << 16
        self.pack(NAMES[:2] + [alias])
        self.reject()

    def test_damaged_archive_and_wrong_response(self):
        self.pack(NAMES, zipfile.ZIP_STORED)
        self.zip.write_bytes(self.zip.read_bytes().replace(b"hello", b"world", 1))
        self.reject()
        self.zip.write_bytes(b"<html>not a ZIP</html>")
        self.reject()

    def test_oversize_archive(self):
        with self.zip.open("wb") as output:
            output.truncate((1 << 30) + 1)
        self.reject()


if __name__ == "__main__":
    unittest.main(verbosity=2)
