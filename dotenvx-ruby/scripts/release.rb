# frozen_string_literal: true
require 'digest'
require 'fileutils'
require 'json'
require 'net/http'
require 'pathname'
require 'rubygems/package'
require 'tmpdir'

module RubyRelease
  REPOSITORY = 'dotenvx/dotenvx'
  PLATFORMS = %w[aarch64-linux arm64-darwin x86_64-darwin x86_64-linux].freeze

  def self.expected(version)
    PLATFORMS.to_h { |platform| ["dotenvx-#{version}-#{platform}.gem", ['dotenvx', platform]] }
      .merge("dotenvx-rails-#{version}.gem" => ['dotenvx-rails', 'ruby'])
  end

  def self.manifest(root, tag = nil)
    root = Pathname(root)
    data = JSON.parse(root.join('release.json').read)
    version = data.fetch('version')
    abort 'Invalid Ruby release version' unless version.match?(/\A\d+\.\d+\.\d+\z/)
    actual = root.join('lib/dotenvx/version.rb').read[/VERSION\s*=\s*["'](\d+\.\d+\.\d+)["']/, 1]
    abort 'Ruby source version does not match release manifest' unless actual == version
    abort 'Release tag/version mismatch' unless data['tag'] == "ruby-v#{version}" && (tag.nil? || tag.empty? || tag == data['tag'])
    abort 'Invalid artifact source' unless %w[github-release rubygems].include?(data['artifacts'])
    abort 'Expected exactly four native gems and one Rails gem' unless data.fetch('gems').keys.sort == expected(version).keys.sort
    abort 'Invalid gem checksum' unless data['gems'].values.all? { |sha| sha.is_a?(String) && sha.match?(/\A[0-9a-f]{64}\z/) }
    data
  end

  def self.validate(root, tag = nil, gems: File.join(root, 'pkg'))
    data = manifest(root, tag)
    files = expected(data.fetch('version'))
    abort 'Unexpected or missing gem artifacts' unless Dir.glob(File.join(gems, '*.gem')).map { |p| File.basename(p) }.sort == files.keys.sort
    files.each do |file, (name, platform)|
      archive = File.join(gems, file)
      abort "Checksum mismatch: #{file}" unless Digest::SHA256.file(archive).hexdigest == data['gems'][file]
      package = Gem::Package.new(archive)
      package.verify
      spec = package.spec
      abort "Unexpected gem identity: #{file}" unless spec.name == name && spec.version.to_s == data['version'] && spec.platform.to_s == platform
      abort "Gem must not compile on install: #{file}" unless spec.extensions.empty? && spec.runtime_dependencies.none? { |dep| dep.name == 'rb_sys' }
      if name == 'dotenvx'
        extension = platform.end_with?('darwin') ? 'bundle' : 'so'
        abort "Missing native extension: #{file}" unless package.contents.include?("lib/dotenvx/dotenvx_native.#{extension}")
      else
        dependency = spec.runtime_dependencies.find { |dep| dep.name == 'dotenvx' }
        abort 'Rails gem must pin the matching native gem version' unless dependency&.requirement&.requirements == [['=', Gem::Version.new(data['version'])]]
      end
      Dir.mktmpdir('dotenvx-ruby-contents-') do |directory|
        package.extract_files(directory)
        package.contents.grep(/\Alib\/.*\.rb\z/).each do |relative|
          snapshot = File.join(root, relative)
          abort "Ruby source differs from artifact: #{relative}" unless File.file?(snapshot) && File.binread(snapshot) == File.binread(File.join(directory, relative))
        end
      end
    end
    data
  end

  def self.fetch_bytes(url, redirects = 5)
    abort 'Too many download redirects' if redirects.zero?
    uri = URI(url)
    abort 'Artifact downloads require HTTPS' unless uri.is_a?(URI::HTTPS)
    response = Net::HTTP.start(uri.host, uri.port, use_ssl: true, open_timeout: 20, read_timeout: 120) { |http| http.get(uri.request_uri) }
    return fetch_bytes(URI.join(url, response['location']).to_s, redirects - 1) if response.is_a?(Net::HTTPRedirection)
    abort "Artifact download failed: #{response.code}" unless response.is_a?(Net::HTTPSuccess)
    response.body
  end

  def self.download(root, tag = nil, fetch: method(:fetch_bytes), run: ->(*args) { system(*args, exception: true) })
    data = manifest(root, tag)
    destination = File.join(root, 'pkg')
    FileUtils.mkdir_p(destination)
    Dir.mktmpdir('dotenvx-ruby-download-') do |directory|
      if data['artifacts'] == 'github-release'
        run.call('gh', 'release', 'download', data['tag'], '--repo', REPOSITORY, '--pattern', '*.gem', '--dir', directory)
      else
        data['gems'].each_key { |file| File.binwrite(File.join(directory, file), fetch.call("https://rubygems.org/downloads/#{file}")) }
      end
      validate(root, tag, gems: directory)
      # Never replace a local package directory until the complete set is verified.
      FileUtils.rm_f(Dir.glob(File.join(destination, '*.gem')))
      data['gems'].each_key { |file| FileUtils.cp(File.join(directory, file), destination) }
    end
    data
  end

  def self.publish(root, tag, fetch: nil, push: nil)
    data = validate(root, tag)
    env = ENV
    authorized = env['GITHUB_ACTIONS'] == 'true' && env['GITHUB_REPOSITORY'] == REPOSITORY && tag == data['tag'] &&
      ((env['GITHUB_EVENT_NAME'] == 'push' && env['GITHUB_REF'] == "refs/tags/#{tag}") ||
       (env['GITHUB_EVENT_NAME'] == 'workflow_dispatch' && env['PUBLISH'] == 'true' && env['RELEASE_TAG'] == tag))
    abort 'Publish only from the matching Ruby release workflow' unless authorized
    fetch ||= ->(name) { JSON.parse(fetch_bytes("https://rubygems.org/api/v1/versions/#{name}.json")) }
    push ||= ->(file) { system('gem', 'push', file, '--host', 'https://rubygems.org', exception: true) }
    versions = %w[dotenvx dotenvx-rails].to_h { |name| [name, fetch.call(name)] }
    pending = expected(data['version']).filter_map do |file, (name, platform)|
      existing = versions.fetch(name).find { |v| v['number'] == data['version'] && v['platform'] == platform }
      if existing
        abort "Already published with different contents: #{file}" unless existing['sha'] == data['gems'][file]
        puts "Already published #{file} (matching SHA-256)"
        nil
      else
        File.join(root, 'pkg', file)
      end
    end
    pending.each { |file| push.call(file) }
  end
end

if $PROGRAM_NAME == __FILE__
  root = File.expand_path('..', __dir__)
  tag = ENV['RELEASE_TAG']
  case ARGV.shift
  when 'manifest' then RubyRelease.manifest(root, tag)
  when 'download' then RubyRelease.download(root, tag)
  when 'verify' then RubyRelease.validate(root, tag); puts 'Ruby release contents verified'
  when 'publish' then RubyRelease.publish(root, tag)
  else abort 'Use manifest, download, verify, or publish'
  end
end
