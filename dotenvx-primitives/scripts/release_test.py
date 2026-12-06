import copy
import io
import json
import os
from pathlib import Path
import shutil
import tarfile
import tempfile
import unittest
from unittest.mock import patch

import release


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.base = Path(self.temporary.name)
        self.root = self.base / "dotenvx-primitives"
        self.root.mkdir()
        release.stage(release.ROOT, "a" * 40, self.root)

    def context(self):
        version = release.manifest(self.root)["version"]
        tag = f"primitives-v{version}"
        ref = f"refs/tags/{tag}"
        return {"GITHUB_ACTIONS": "true", "GITHUB_REPOSITORY": "dotenvx/dotenvx", "GITHUB_EVENT_NAME": "push", "GITHUB_REF": ref, "RELEASE_TAG": tag, "GITHUB_WORKFLOW_REF": f"dotenvx/dotenvx/.github/workflows/primitives.yml@{ref}"}

    def archive(self, changed=None, extra=None):
        version = release.manifest(self.root)["version"]
        file = self.root / "dist" / f"dotenvx-primitives-{version}.crate"
        file.parent.mkdir(exist_ok=True)
        with tarfile.open(file, "w:gz") as archive:
            for name in release.source_files(self.root) + ["Cargo.toml.orig"]:
                content = (self.root / ("Cargo.toml" if name == "Cargo.toml.orig" else name)).read_bytes()
                if changed == name:
                    content += b"altered"
                info = tarfile.TarInfo(f"dotenvx-primitives-{version}/{name}")
                info.size = len(content)
                archive.addfile(info, io.BytesIO(content))
            if extra:
                info = tarfile.TarInfo(extra)
                info.size = 1
                archive.addfile(info, io.BytesIO(b"x"))
        return file

    def test_manifest_and_source_identity(self):
        release.validate(self.root)
        with self.assertRaisesRegex(ValueError, "tag mismatch"):
            release.validate(self.root, "primitives-v9.9.9")
        (self.root / "src/lib.rs").write_text("altered")
        with self.assertRaisesRegex(ValueError, "source differs"):
            release.validate(self.root)

    def test_staging_rejects_private_paths_and_preserves_public_policy(self):
        source = self.base / "source"
        shutil.copytree(self.root, source)
        policy = self.root / "scripts/policy.py"
        policy.parent.mkdir()
        policy.write_text("public policy")
        sibling = self.base / "README.md"
        sibling.write_text("root readme")
        release.stage(source, "b" * 40, self.root)
        self.assertEqual(policy.read_text(), "public policy")
        self.assertEqual(sibling.read_text(), "root readme")
        before = (self.root / "release.json").read_bytes()
        manifest = source / "Cargo.toml"
        manifest.write_text(manifest.read_text().replace('base64 = "0.22"', 'base64 = { path = "../private" }'))
        with self.assertRaises(ValueError):
            release.stage(source, "c" * 40, self.root)
        self.assertEqual((self.root / "release.json").read_bytes(), before)

    def test_local_dependency_registry_and_publish_substitutions_are_rejected(self):
        manifest = self.root / "Cargo.toml"
        original = manifest.read_text()
        for content in [original.replace('publish = ["crates-io"]', 'publish = false'), original + '\n[patch.crates-io]\nunsafe = { path = "../private" }\n', original.replace('https://github.com/dotenvx/dotenvx', 'https://example.invalid')]:
            manifest.write_text(content)
            with self.assertRaises(ValueError):
                release.manifest(self.root)
        manifest.write_text(original)
        (self.root / "src/unexpected.env").write_text("fixture")
        with self.assertRaises(ValueError):
            release.source_files(self.root)

    def test_publish_requires_exact_public_tag_and_workflow_including_manual_retries(self):
        data = release.validate(self.root)
        env = self.context()
        release.assert_context(data, env)
        release.assert_context(data, {**env, "GITHUB_EVENT_NAME": "workflow_dispatch", "PUBLISH": "true"})
        for changed in [{"GITHUB_REF": "refs/heads/main"}, {"GITHUB_REPOSITORY": "example/build"}, {"GITHUB_ACTIONS": "false"}, {"GITHUB_EVENT_NAME": "pull_request"}, {"GITHUB_EVENT_NAME": "workflow_dispatch", "PUBLISH": "false"}, {"RELEASE_TAG": "primitives-v9.9.9"}, {"GITHUB_WORKFLOW_REF": "other.yml"}]:
            with self.assertRaises(ValueError):
                release.assert_context(data, {**env, **changed})

    def test_packaged_crate_checks_every_source_file_and_rejects_paths_and_duplicates(self):
        archive = self.archive()
        release.unpack(archive, self.base / "valid", self.root)
        self.archive(changed="src/lib.rs")
        with self.assertRaisesRegex(ValueError, "Packaged source differs"):
            release.unpack(archive, self.base / "altered", self.root)
        version = release.manifest(self.root)["version"]
        for path in ["../outside", f"dotenvx-primitives-{version}/.env", f"dotenvx-primitives-{version}/src/lib.rs"]:
            self.archive(extra=path)
            with self.assertRaises(ValueError):
                release.unpack(archive, self.base / "unsafe", self.root)
        self.assertFalse((self.base / "outside").exists())

    def test_preflight_missing_version_matching_retry_conflict_and_registry_errors(self):
        archive = self.archive()
        env = self.context()
        version = release.manifest(self.root)["version"]
        with patch.object(release, "package", return_value=archive):
            self.assertTrue(release.prepare_publish(self.root, env, lambda v: None))
            existing = {"num": version, "checksum": release.digest(archive), "yanked": False}
            self.assertFalse(release.prepare_publish(self.root, env, lambda v: existing))
            for changed in [{"checksum": "changed"}, {"yanked": True}, {"num": "0.0.0"}]:
                with self.assertRaisesRegex(ValueError, "immutable crate"):
                    release.prepare_publish(self.root, env, lambda v: {**existing, **changed})
            def offline(version):
                raise OSError("registry unavailable")
            with self.assertRaises(OSError):
                release.prepare_publish(self.root, env, offline)

    def test_artifact_substitution_and_branch_publication_fail_before_registry_access(self):
        archive = self.archive()
        replacement = self.base / "replacement.crate"
        replacement.write_bytes(b"different archive")
        def forbidden(version):
            self.fail("must not access the registry")
        with patch.object(release, "package", return_value=replacement):
            with self.assertRaisesRegex(ValueError, "differs from the artifact"):
                release.prepare_publish(self.root, self.context(), forbidden)
        with self.assertRaisesRegex(ValueError, "public primitives.yml"):
            release.prepare_publish(self.root, {**self.context(), "GITHUB_REF": "refs/heads/main"}, forbidden)

    def test_workflow_tests_all_platforms_before_oidc_and_defaults_to_no_manual_publication(self):
        workflow = (release.ROOT.parent / ".github/workflows/primitives.yml").read_text().replace("\r\n", "\n")
        publish = workflow.split("\n  publish:\n")[1]
        self.assertIn("needs: [validate, test]", publish)
        self.assertIn("environment: release", publish)
        self.assertIn("inputs.publish == true", publish)
        self.assertIn("default: false", workflow)
        self.assertNotIn("id-token: write", workflow.split("\n  publish:\n")[0])
        self.assertNotIn("always()", publish)
        self.assertNotIn("continue-on-error", workflow)
        self.assertNotIn("BOOTSTRAP_TOKEN", workflow)
        self.assertEqual(workflow.count("id-token: write"), 1)
        for platform in ["ubuntu-24.04", "macos-15", "windows-2022"]:
            self.assertIn(platform, workflow)
        self.assertLess(publish.index("prepare-publish"), publish.index("crates-io-auth-action"))


    def test_accepted_upload_does_not_poll_the_registry(self):
        with patch.object(release, "prepare_publish", return_value=True), patch.object(release.subprocess, "run") as run, patch.object(release, "registry_version", side_effect=AssertionError("must not poll")), patch.object(release.sys, "argv", ["release.py", "publish"]):
            release.main()
        self.assertEqual(run.call_count, 1)
        self.assertEqual(run.call_args.args[0][0:2], ["cargo", "publish"])


if __name__ == "__main__":
    unittest.main()
