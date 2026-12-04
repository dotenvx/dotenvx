import contextlib
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import shutil
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile

spec = importlib.util.spec_from_file_location("python_release", Path(__file__).with_name("release.py"))
release = importlib.util.module_from_spec(spec)
spec.loader.exec_module(release)


class PythonReleaseTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="python-release-test-")
        self.root = Path(self.temp.name)
        (self.root / "src/dotenvx").mkdir(parents=True)
        (self.root / "src/dotenvx/__init__.py").write_bytes(b"# fixture\n")
        (self.root / "dist").mkdir()
        self.data = {"version": "1.2.3", "tag": "python-v1.2.3", "artifacts": "github-release", "wheels": {}}
        for platform in ["manylinux_2_17_x86_64.manylinux2014_x86_64", "manylinux_2_17_aarch64.manylinux2014_aarch64", "macosx_10_12_x86_64", "macosx_11_0_arm64", "win_amd64"]:
            name = "python_dotenvx-1.2.3-cp38-abi3-" + platform + ".whl"
            with ZipFile(self.root / "dist" / name, "w") as wheel:
                prefix = "python_dotenvx-1.2.3.dist-info/"
                wheel.writestr(prefix + "METADATA", "Metadata-Version: 2.1\nName: python-dotenvx\nVersion: 1.2.3\n")
                tags = "".join("Tag: cp38-abi3-" + p + "\n" for p in platform.split("."))
                wheel.writestr(prefix + "WHEEL", "Wheel-Version: 1.0\nRoot-Is-Purelib: false\n" + tags)
                wheel.writestr("dotenvx/_native.pyd" if platform == "win_amd64" else "dotenvx/_native.abi3.so", "native fixture")
                wheel.writestr("dotenvx/__init__.py", "# fixture\n")
            self.data["wheels"][name] = hashlib.sha256((self.root / "dist" / name).read_bytes()).hexdigest()
        self.save()

    def tearDown(self):
        self.temp.cleanup()

    def save(self):
        (self.root / "release.json").write_text(json.dumps(self.data))

    def context(self):
        return {"GITHUB_ACTIONS": "true", "GITHUB_REPOSITORY": "dotenvx/dotenvx", "GITHUB_EVENT_NAME": "push", "GITHUB_REF": "refs/tags/python-v1.2.3", "RELEASE_TAG": "python-v1.2.3"}

    def existing(self):
        return [{"filename": name, "digests": {"sha256": digest}, "url": "https://files.pythonhosted.org/" + name} for name, digest in self.data["wheels"].items()]

    def test_validates_exact_tag_platforms_and_manifest_before_network_access(self):
        self.assertEqual(5, len(release.verify(self.root, "python-v1.2.3")["wheels"]))
        for tag in ["v1.2.3", "python-v9.9.9"]:
            with self.assertRaises(SystemExit):
                release.verify(self.root, tag)
        for name in ["python_dotenvx-1.2.3-cp38-abi3-win_arm64.whl", "../bad.whl", "python_dotenvx-1.2.3-cp39-abi3-win_amd64.whl"]:
            with self.assertRaises(SystemExit):
                release.wheel_family(name, "1.2.3")
        self.data["artifacts"] = "other"; self.save()
        with self.assertRaises(SystemExit):
            release.manifest(self.root)

    def test_rejects_corrupt_extra_missing_wheels_and_modified_python_sources(self):
        wheel = next((self.root / "dist").iterdir())
        original = wheel.read_bytes()
        wheel.write_bytes(original + b"modified")
        with self.assertRaises(SystemExit):
            release.verify(self.root)
        wheel.write_bytes(original)
        extra = self.root / "dist/unexpected.whl"; extra.write_bytes(b"bad")
        with self.assertRaises(SystemExit):
            release.verify(self.root)
        extra.unlink()
        source = self.root / "src/dotenvx/__init__.py"
        source.write_bytes(b"# fixture\r\n")
        release.verify(self.root)  # Git's Windows line-ending conversion is supported.
        source.write_bytes(b"# modified\n")
        with self.assertRaises(SystemExit):
            release.verify(self.root)
        source.write_bytes(b"# fixture\n")
        wheel.unlink()
        with self.assertRaises(SystemExit):
            release.verify(self.root)

    def test_rejects_wheel_metadata_and_native_extension_mismatches(self):
        wheel = next((self.root / "dist").iterdir())
        with ZipFile(wheel) as archive:
            contents = archive.read("python_dotenvx-1.2.3.dist-info/METADATA")
        with ZipFile(wheel, "w") as archive:
            archive.writestr("python_dotenvx-1.2.3.dist-info/METADATA", contents.replace(b"Version: 1.2.3", b"Version: 9.9.9"))
        with self.assertRaises(SystemExit):
            release.check_wheel(wheel, "1.2.3")

    def test_retry_checks_all_remote_hashes_before_preparing_any_upload(self):
        existing = self.existing()
        with patch.dict(os.environ, self.context()), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual([], release.prepare_upload(self.root, "python-v1.2.3", fetch=lambda _: existing))
            existing.pop()
            self.assertEqual(1, len(release.prepare_upload(self.root, "python-v1.2.3", fetch=lambda _: existing)))
            upload = self.root / ".pypi-upload"
            self.assertEqual(1, len(list(upload.iterdir())))
            shutil.rmtree(upload)
            existing[0]["digests"]["sha256"] = "wrong"
            with self.assertRaises(SystemExit):
                release.prepare_upload(self.root, "python-v1.2.3", fetch=lambda _: existing)
            self.assertFalse(upload.exists())

    def test_requires_matching_repository_tag_or_explicit_manual_publication(self):
        for extra in [{"GITHUB_REPOSITORY": "example/other"}, {"GITHUB_ACTIONS": "false"}, {"GITHUB_REF": "refs/tags/v1.2.3"}, {"GITHUB_EVENT_NAME": "pull_request"}, {"GITHUB_EVENT_NAME": "workflow_dispatch", "PUBLISH": "false"}, {"GITHUB_EVENT_NAME": "workflow_dispatch", "PUBLISH": "true", "RELEASE_TAG": "python-v9.9.9"}]:
            with patch.dict(os.environ, {**self.context(), **extra}), self.assertRaises(SystemExit):
                release.prepare_upload(self.root, "python-v1.2.3", fetch=lambda _: self.fail("must not contact PyPI"))
        with patch.dict(os.environ, {**self.context(), "GITHUB_EVENT_NAME": "workflow_dispatch", "PUBLISH": "true"}), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual([], release.prepare_upload(self.root, "python-v1.2.3", fetch=lambda _: self.existing()))

    def test_downloads_pinned_github_assets_and_verifies_before_replacing_local_wheels(self):
        originals = {path.name: path.read_bytes() for path in (self.root / "dist").iterdir()}
        def run(args, check):
            self.assertTrue(check)
            self.assertEqual(["gh", "release", "download", "python-v1.2.3", "--repo", "dotenvx/dotenvx", "--pattern", "*.whl", "--dir"], args[:-1])
            for name, data in originals.items():
                (Path(args[-1]) / name).write_bytes(data)
        release.download(self.root, run=run)
        self.data["artifacts"] = "pypi"; self.save()
        release.download(self.root, fetch_metadata=lambda _: self.existing(), fetch=lambda url: originals[url.rsplit("/", 1)[1]])
        with self.assertRaises(SystemExit):
            release.download(self.root, fetch_metadata=lambda _: self.existing(), fetch=lambda _: b"corrupt")
        for name, data in originals.items():
            self.assertEqual(data, (self.root / "dist" / name).read_bytes())
        existing = self.existing(); existing[0]["digests"]["sha256"] = "wrong"
        with self.assertRaises(SystemExit):
            release.download(self.root, fetch_metadata=lambda _: existing, fetch=lambda _: self.fail("must not download changed release"))


if __name__ == "__main__":
    unittest.main()
