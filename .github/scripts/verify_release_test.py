import hashlib
import importlib.util
import io
import json
from pathlib import Path
import tarfile
import unittest
import sys
sys.dont_write_bytecode = True
from unittest.mock import patch
from urllib.error import HTTPError
from zipfile import ZipFile

spec = importlib.util.spec_from_file_location("verify_release", Path(__file__).with_name("verify-release.py"))
verify = importlib.util.module_from_spec(spec)
spec.loader.exec_module(verify)


class VerificationTests(unittest.TestCase):
    def test_missing_registry_version_fails_once_without_retrying(self):
        missing = HTTPError("https://registry.npmjs.org/fixture", 404, "Not found", {}, None)
        with patch.object(verify, "fetch", side_effect=missing) as fetch:
            with self.assertRaises(HTTPError):
                verify.verify_npm("@dotenvx/dotenvx", "3.0.0-rc7", "expected", "next")
        self.assertEqual(fetch.call_count, 1)

    def test_npm_checks_exact_identity_integrity_and_channel(self):
        info = {"name": "@dotenvx/dotenvx", "version": "3.0.0-rc7", "dist": {"integrity": "expected"}}
        for changed in [{}, {"name": "other"}, {"version": "3.0.0-rc6"}, {"dist": {"integrity": "changed"}}]:
            with patch.object(verify, "metadata", side_effect=[{**info, **changed}, {"next": "3.0.0-rc7"}]):
                if changed:
                    with self.assertRaises(ValueError):
                        verify.verify_npm(info["name"], info["version"], "expected", "next")
                else:
                    verify.verify_npm(info["name"], info["version"], "expected", "next")
        with patch.object(verify, "metadata", side_effect=[info, {"next": "3.0.0-rc6"}]):
            with self.assertRaises(ValueError):
                verify.verify_npm(info["name"], info["version"], "expected", "next")

    def test_invalid_tags_fail_before_github_requests(self):
        with patch.object(verify.subprocess, "check_output") as run:
            for package, version in [("other", "1.0.0"), ("nodejs", "3.0.0"), ("ruby", "../main"), ("rust", "1.0.0;echo no"), ("go", "01.0.0")]:
                with self.assertRaises(ValueError):
                    verify.release_manifest(package, version)
            run.assert_not_called()

    def test_go_proxy_zip_must_match_every_tagged_file_and_manifest(self):
        content = b"package dotenvx\n"
        data = {"module": "github.com/dotenvx/dotenvx/dotenvx-go", "version": "1.1.9", "files": {"load.go": hashlib.sha256(content).hexdigest()}}
        for altered in [False, True]:
            archive = io.BytesIO()
            prefix = data["module"] + "@v1.1.9/"
            with ZipFile(archive, "w") as zipfile:
                zipfile.writestr(prefix + "release.json", json.dumps(data))
                zipfile.writestr(prefix + "load.go", b"changed" if altered else content)
            with patch.object(verify, "fetch", return_value=archive.getvalue()):
                if altered:
                    with self.assertRaises(ValueError):
                        verify.verify("go", data)
                else:
                    verify.verify("go", data)

    def test_crate_checks_registry_checksum_and_tagged_source(self):
        source = b"pub fn load() {}"
        manifest = b"[package]\nname = 'fixture'\n"
        data = {"version": "1.1.8", "files": {"Cargo.toml": hashlib.sha256(manifest).hexdigest(), "src/lib.rs": hashlib.sha256(source).hexdigest()}}
        archive = io.BytesIO()
        with tarfile.open(fileobj=archive, mode="w:gz") as tar:
            for file, content in {"Cargo.toml": b"normalized", "Cargo.toml.orig": manifest, "src/lib.rs": source, ".cargo_vcs_info.json": b"{}"}.items():
                entry = tarfile.TarInfo("dotenvx-official-1.1.8/" + file)
                entry.size = len(content)
                tar.addfile(entry, io.BytesIO(content))
        info = {"version": {"num": "1.1.8", "yanked": False, "checksum": hashlib.sha256(archive.getvalue()).hexdigest()}}
        with patch.object(verify, "fetch", return_value=archive.getvalue()), patch.object(verify, "metadata", return_value=info):
            verify.verify("rust", data)
            data["files"]["src/lib.rs"] = "changed"
            with self.assertRaises(ValueError):
                verify.verify("rust", data)

    def test_python_and_ruby_verify_complete_artifact_sets(self):
        with patch.object(verify, "metadata", return_value={"urls": [{"filename": "fixture.whl", "digests": {"sha256": "expected"}}]}):
            verify.verify("python", {"version": "3.1.10", "wheels": {"fixture.whl": "expected"}})
            with self.assertRaises(ValueError):
                verify.verify("python", {"version": "3.1.10", "wheels": {}})
        versions = [{"number": "5.1.16", "platform": "ruby", "sha": "expected"}]
        with patch.object(verify, "metadata", return_value=versions):
            verify.verify("ruby", {"version": "5.1.16", "gems": {"dotenvx-5.1.16.gem": "expected", "dotenvx-rails-5.1.16.gem": "expected"}})


if __name__ == "__main__":
    unittest.main()
