require 'minitest/autorun'
require 'tmpdir'
require 'fileutils'
require 'json'
require_relative '../scripts/release'

class RubyReleaseTest < Minitest::Test
  def setup
    @root = Dir.mktmpdir('ruby-release-test-')
    FileUtils.mkdir_p(File.join(@root, 'lib/dotenvx'))
    FileUtils.mkdir_p(File.join(@root, 'pkg'))
    File.write(File.join(@root, 'lib/dotenvx/version.rb'), "module Dotenvx; VERSION = '1.2.3'; end\n")
    @data = { 'version' => '1.2.3', 'tag' => 'ruby-v1.2.3', 'artifacts' => 'github-release', 'gems' => {} }
    RubyRelease.expected('1.2.3').each do |filename, (name, platform)|
      Dir.chdir(@root) do
        file = name == 'dotenvx' ? "lib/dotenvx/dotenvx_native.#{platform.end_with?('darwin') ? 'bundle' : 'so'}" : 'lib/dotenvx-rails.rb'
        FileUtils.mkdir_p(File.dirname(file))
        File.write(file, 'native fixture')
        spec = Gem::Specification.new do |s|
          s.name = name; s.version = '1.2.3'; s.platform = platform
          s.summary = 'Release fixture'; s.authors = ['Test']; s.files = [file]
          s.add_dependency('dotenvx', '= 1.2.3') if name == 'dotenvx-rails'
        end
        capture_io { Gem::Package.build(spec) }
        FileUtils.mv(filename, File.join('pkg', filename))
        @data['gems'][filename] = Digest::SHA256.file(File.join('pkg', filename)).hexdigest
      end
    end
    save
  end

  def teardown
    FileUtils.rm_rf(@root)
  end

  def save
    File.write(File.join(@root, 'release.json'), JSON.pretty_generate(@data))
  end

  def rejected(&block)
    assert_raises(SystemExit) { capture_io(&block) }
  end

  def with_env(extra)
    previous = extra.to_h { |key, _| [key, ENV[key]] }
    extra.each { |key, value| value.nil? ? ENV.delete(key) : ENV[key] = value }
    yield
  ensure
    previous.each { |key, value| value.nil? ? ENV.delete(key) : ENV[key] = value }
  end

  def publish_env
    { 'GITHUB_ACTIONS' => 'true', 'GITHUB_REPOSITORY' => 'dotenvx/dotenvx',
      'GITHUB_EVENT_NAME' => 'push', 'GITHUB_REF' => 'refs/tags/ruby-v1.2.3', 'RELEASE_TAG' => 'ruby-v1.2.3' }
  end

  def existing_versions
    RubyRelease.expected('1.2.3').map { |file, (name, platform)|
      [name, { 'number' => '1.2.3', 'platform' => platform, 'sha' => @data['gems'][file] }]
    }.group_by(&:first).transform_values { |values| values.map(&:last) }
  end

  def test_rejects_wrong_tag_source_version_artifact_source_and_filenames
    assert_equal 5, RubyRelease.validate(@root, 'ruby-v1.2.3')['gems'].size
    rejected { RubyRelease.validate(@root, 'v1.2.3') }
    rejected { RubyRelease.validate(@root, 'ruby-v9.9.9') }
    @data['artifacts'] = 'https://example.invalid'; save
    rejected { RubyRelease.manifest(@root) }
    @data['artifacts'] = 'github-release'
    @data['gems']['../bad.gem'] = 'a' * 64; save
    rejected { RubyRelease.manifest(@root) }
    @data['gems'].delete('../bad.gem'); save
    File.write(File.join(@root, 'lib/dotenvx/version.rb'), "VERSION = '9.9.9'")
    rejected { RubyRelease.manifest(@root) }
  end

  def test_rejects_corrupt_missing_and_extra_gems
    archive = Dir.glob(File.join(@root, 'pkg/*.gem')).first
    bytes = File.binread(archive)
    File.binwrite(archive, bytes + 'changed')
    rejected { RubyRelease.validate(@root) }
    File.binwrite(archive, bytes)
    File.write(File.join(@root, 'pkg/unexpected.gem'), 'bad')
    rejected { RubyRelease.validate(@root) }
    File.delete(File.join(@root, 'pkg/unexpected.gem'))
    File.delete(archive)
    rejected { RubyRelease.validate(@root) }
  end

  def test_checks_all_existing_remote_checksums_before_any_push_and_supports_retry
    versions = existing_versions
    pushed = []
    with_env(publish_env) do
      capture_io { RubyRelease.publish(@root, 'ruby-v1.2.3', fetch: ->(name) { versions[name] }, push: ->(file) { pushed << file }) }
      assert_empty pushed
      versions['dotenvx'].shift
      capture_io { RubyRelease.publish(@root, 'ruby-v1.2.3', fetch: ->(name) { versions[name] }, push: ->(file) { pushed << file }) }
      assert_equal 1, pushed.size
      pushed.clear
      versions['dotenvx-rails'][0]['sha'] = 'wrong'
      rejected { RubyRelease.publish(@root, 'ruby-v1.2.3', fetch: ->(name) { versions[name] }, push: ->(file) { pushed << file }) }
      assert_empty pushed
    end
  end

  def test_publication_requires_matching_tag_and_repository_or_explicit_manual_publish
    [{ 'GITHUB_REPOSITORY' => 'example/other' }, { 'GITHUB_ACTIONS' => 'false' },
      { 'GITHUB_EVENT_NAME' => 'pull_request' }, { 'GITHUB_REF' => 'refs/tags/v1.2.3' },
      { 'GITHUB_REF' => 'refs/heads/main' }, { 'GITHUB_EVENT_NAME' => 'workflow_dispatch', 'PUBLISH' => 'false' },
      { 'GITHUB_EVENT_NAME' => 'workflow_dispatch', 'PUBLISH' => 'true', 'RELEASE_TAG' => 'ruby-v9.9.9' }].each do |extra|
      with_env(publish_env.merge(extra)) do
        rejected { RubyRelease.publish(@root, 'ruby-v1.2.3', fetch: ->(_) { flunk 'must not access network' }) }
      end
    end
    with_env(publish_env.merge('GITHUB_EVENT_NAME' => 'workflow_dispatch', 'PUBLISH' => 'true')) do
      capture_io { RubyRelease.publish(@root, 'ruby-v1.2.3', fetch: ->(name) { existing_versions[name] }, push: ->(_) { flunk 'already published' }) }
    end
  end

  def test_downloads_only_the_pinned_release_and_verifies_before_replacing_local_gems
    original = Dir.glob(File.join(@root, 'pkg/*.gem')).to_h { |file| [File.basename(file), File.binread(file)] }
    runner = lambda do |*args|
      assert_equal ['gh', 'release', 'download', 'ruby-v1.2.3', '--repo', 'dotenvx/dotenvx', '--pattern', '*.gem', '--dir'], args[0...-1]
      original.each { |name, bytes| File.binwrite(File.join(args.last, name), bytes) }
    end
    RubyRelease.download(@root, run: runner)
    @data['artifacts'] = 'rubygems'; save
    RubyRelease.download(@root, fetch: ->(url) { original.fetch(File.basename(url)) })
    rejected { RubyRelease.download(@root, fetch: ->(_) { 'corrupt' }) }
    original.each { |name, bytes| assert_equal bytes, File.binread(File.join(@root, 'pkg', name)) }
  end
end
