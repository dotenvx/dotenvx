import json
from pathlib import Path
import shutil
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import release


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.base = Path(self.temporary.name)
        self.root = self.base / 'public'
        self.source = self.base / 'source'
        self.libraries = self.base / 'libraries'
        self.tests = self.base / 'private-tests/dotenvx-go/load_test.go'
        for folder in (self.root, self.source, self.tests.parent):
            folder.mkdir(parents=True)
        for file in release.SOURCES:
            shutil.copyfile(release.ROOT / file, self.source / file)
        shutil.copyfile(release.ROOT / 'native_unsupported_test.go', self.root / 'native_unsupported_test.go')
        text = (release.ROOT / 'load_test.go').read_text().split('\n\n', 1)[1].replace('testdata/', '../dotenvx-cli/fixtures/')
        self.tests.write_text(text)
        fixtures = self.tests.parent.parent / 'dotenvx-cli/fixtures'
        fixtures.mkdir(parents=True)
        for file in ('encrypted.json', 'mlkem768.json'):
            shutil.copyfile(release.ROOT / 'testdata' / file, fixtures / file)
        for platform in release.PLATFORMS:
            file = self.libraries / platform / 'libdotenvx_go_native.a'
            file.parent.mkdir(parents=True)
            file.write_bytes(b'!<arch>\n' + platform.encode())
        self.data = release.stage(self.source, self.libraries, self.tests, '1.1.8', 'a' * 40, self.root)
        self.commit = 'b' * 40

    def env(self):
        ref = 'refs/tags/go-v1.1.8'
        return {'GITHUB_ACTIONS': 'true', 'GITHUB_REPOSITORY': 'dotenvx/dotenvx', 'GITHUB_REF': ref, 'RELEASE_TAG': 'go-v1.1.8', 'GITHUB_SHA': self.commit, 'GITHUB_EVENT_NAME': 'push', 'GITHUB_WORKFLOW_REF': f'dotenvx/dotenvx/.github/workflows/go.yml@{ref}'}

    def test_snapshot_and_subdirectory_identity(self):
        release.validate(self.root)
        self.assertEqual(self.data['module_tag'], 'dotenvx-go/v1.1.8')
        self.assertEqual(self.data['tag'], 'go-v1.1.8')
        self.assertEqual(self.data['module'], 'github.com/dotenvx/dotenvx/dotenvx-go')
        self.assertEqual(len([file for file in self.data['files'] if file.endswith('.a')]), 4)
        with self.assertRaises(ValueError):
            release.validate(self.root, 'go-v9.9.9')
        (self.root / 'dotenvx.go').write_text('changed')
        with self.assertRaisesRegex(ValueError, 'differ from'):
            release.validate(self.root)

    def test_missing_lfs_thin_archives_and_wrong_module_fail_before_staging(self):
        original = (self.root / 'release.json').read_bytes()
        file = self.libraries / 'linux_arm64/libdotenvx_go_native.a'
        before = file.read_bytes()
        for data in (b'version https://git-lfs.github.com/spec/v1', b'!<thin>\ninvalid'):
            file.write_bytes(data)
            with self.assertRaises(ValueError):
                release.stage(self.source, self.libraries, self.tests, '1.1.8', 'a' * 40, self.root)
            self.assertEqual((self.root / 'release.json').read_bytes(), original)
        file.write_bytes(before)
        (self.source / 'go.mod').write_text('module github.com/dotenvx/dotenvx-go\n\ngo 1.22\n')
        with self.assertRaisesRegex(ValueError, 'subdirectory module'):
            release.stage(self.source, self.libraries, self.tests, '1.1.8', 'a' * 40, self.root)
        for version in ('2.0.0', '1.1.8-rc1', '1.01.0', 'v1.1.8'):
            with self.assertRaises(ValueError):
                release.version(version)

    def test_source_links_and_replacement_directives_are_forbidden(self):
        file = self.root / 'go.mod'
        file.write_text(file.read_text() + '\nreplace example.com/unsafe => ../private\n')
        with self.assertRaisesRegex(ValueError, 'module path or directives'):
            release.validate(self.root)
        file.write_bytes((self.source / 'go.mod').read_bytes())
        library = self.root / 'lib/linux_amd64/libdotenvx_go_native.a'
        library.unlink()
        library.symlink_to(self.libraries / 'linux_amd64/libdotenvx_go_native.a')
        with self.assertRaisesRegex(ValueError, 'regular module file'):
            release.validate(self.root)

    def test_staging_preserves_public_policy_and_other_sdks(self):
        protected = self.root / 'scripts/policy.py'
        protected.parent.mkdir()
        protected.write_text('public policy')
        sibling = self.base / 'README.md'
        sibling.write_text('root readme')
        release.stage(self.source, self.libraries, self.tests, '1.1.8', 'a' * 40, self.root)
        self.assertEqual(protected.read_text(), 'public policy')
        self.assertEqual(sibling.read_text(), 'root readme')

    def test_publication_requires_exact_stage_ref_workflow_and_commit(self):
        env = self.env()
        release.assert_context(self.data, env, self.commit)
        release.assert_context(self.data, {**env, 'GITHUB_EVENT_NAME': 'workflow_dispatch', 'PUBLISH': 'true'}, self.commit)
        for changed in [{'GITHUB_REF': 'refs/heads/main'}, {'GITHUB_REF': 'refs/tags/dotenvx-go/v1.1.8'}, {'GITHUB_SHA': 'c' * 40}, {'GITHUB_REPOSITORY': 'example/build'}, {'GITHUB_WORKFLOW_REF': 'other.yml'}, {'GITHUB_EVENT_NAME': 'pull_request'}, {'GITHUB_EVENT_NAME': 'workflow_dispatch', 'PUBLISH': 'false'}]:
            with self.assertRaises(ValueError):
                release.assert_context(self.data, {**env, **changed}, self.commit)

    def test_existing_module_tag_is_idempotent_and_conflicts_cannot_be_repointed(self):
        with patch.object(release.subprocess, 'check_output', return_value=self.commit):
            self.assertTrue(release.prepare_publish(self.root, self.env(), lambda tag: None)[2])
            self.assertFalse(release.prepare_publish(self.root, self.env(), lambda tag: {'type': 'commit', 'sha': self.commit})[2])
            for existing in ({'type': 'commit', 'sha': 'c' * 40}, {'type': 'tag', 'sha': self.commit}):
                with self.assertRaisesRegex(ValueError, 'immutable Go module tag'):
                    release.prepare_publish(self.root, self.env(), lambda tag: existing)

    def test_only_final_module_ref_is_created_then_real_proxy_is_verified(self):
        calls = []
        def run(args, **kwargs):
            calls.append((args, kwargs))
            if args[0] == 'go':
                self.assertEqual(kwargs['env']['GOSUMDB'], 'sum.golang.org')
                self.assertEqual(kwargs['env']['GOPROXY'], 'https://proxy.golang.org')
                return SimpleNamespace(returncode=0, stdout=json.dumps({'Dir': str(self.root)}))
            return SimpleNamespace(returncode=0)
        with patch.object(release, 'prepare_publish', return_value=(self.data, self.commit, True)), patch.object(release.subprocess, 'run', side_effect=run):
            release.publish(self.root)
        self.assertEqual(calls[0][0], ['gh', 'api', 'repos/dotenvx/dotenvx/git/refs', '--method', 'POST', '-f', 'ref=refs/tags/dotenvx-go/v1.1.8', '-f', f'sha={self.commit}'])
        self.assertEqual(calls[1][0][-1], 'github.com/dotenvx/dotenvx/dotenvx-go@v1.1.8')
        calls.clear()
        with patch.object(release, 'prepare_publish', return_value=(self.data, self.commit, False)), patch.object(release.subprocess, 'run', side_effect=run):
            release.publish(self.root)
        self.assertEqual(len(calls), 1)
        self.assertEqual(calls[0][0][0], 'go')

    def test_bootstrap_native_snapshot_cannot_create_a_release_tag(self):
        data = json.loads((self.root / 'release.json').read_text())
        data['bootstrap_native_origin'] = {'Path': 'github.com/dotenvx/dotenvx-go', 'Version': 'v1.1.7'}
        (self.root / 'release.json').write_text(json.dumps(data))
        def forbidden(tag):
            self.fail('must not query or create module refs')
        with patch.object(release.subprocess, 'check_output', return_value=self.commit):
            with self.assertRaisesRegex(ValueError, 'migration snapshot cannot publish'):
                release.prepare_publish(self.root, self.env(), forbidden)

    def test_module_tag_is_success_gated_and_manual_runs_default_to_no_publish(self):
        workflow = (release.ROOT.parent / '.github/workflows/go.yml').read_text().replace('\r\n', '\n')
        publication = workflow.split('\n  publish:\n')[1]
        self.assertIn('needs: [validate, test, unsupported]', publication)
        self.assertIn('environment: release', publication)
        self.assertIn('inputs.publish == true', publication)
        self.assertIn('default: false', workflow)
        self.assertNotIn('contents: write', workflow.split('\n  publish:\n')[0])
        self.assertNotIn('always()', workflow)
        self.assertNotIn('continue-on-error', workflow)
        self.assertNotIn('id-token:', workflow)
        for runner in ('ubuntu-24.04', 'ubuntu-24.04-arm', 'macos-15-intel', 'macos-15', 'windows-2022'):
            self.assertIn(runner, workflow)


if __name__ == '__main__':
    unittest.main()
