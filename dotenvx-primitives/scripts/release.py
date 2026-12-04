"""Validate, sync, test, and publish only the dotenvx-primitives crate."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import time
import tempfile
import tomllib
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
NAME = "dotenvx-primitives"
REPOSITORY = "dotenvx/dotenvx"
REGISTRY = "https://crates.io"
FIXED = {"Cargo.toml", "Cargo.lock", "README.md", "CHANGELOG.md", "LICENSE"}
INCLUDE = ["/src/**", "/tests/**", "/Cargo.toml", "/Cargo.lock", "/README.md", "/CHANGELOG.md", "/LICENSE"]


def digest(file):
    return hashlib.sha256(Path(file).read_bytes()).hexdigest()


def manifest(root):
    data = tomllib.loads((root / "Cargo.toml").read_text())
    pkg = data["package"]
    if pkg["name"] != NAME or not re.fullmatch(r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)", pkg["version"]):
        raise ValueError("Expected dotenvx-primitives and an exact stable Rust version")
    if pkg.get("repository") != f"https://github.com/{REPOSITORY}" or pkg.get("publish") != ["crates-io"] or pkg.get("include") != INCLUDE:
        raise ValueError("Unexpected repository, publication registry, or package file allowlist")
    def dependencies(item):
        if isinstance(item, dict):
            if any(key in item for key in ("path", "git", "registry", "registry-index", "workspace", "patch", "replace")):
                raise ValueError("Only self-contained source and crates.io dependencies are allowed")
            for child in item.values():
                dependencies(child)
        elif isinstance(item, list):
            for child in item:
                dependencies(child)
    dependencies({key: value for key, value in data.items() if key not in ("package", "features")})
    return pkg


def source_files(root):
    files = set(FIXED)
    for directory in ("src", "tests"):
        if (root / directory).is_symlink():
            raise ValueError("Source directory links are forbidden")
        for file in (root / directory).rglob("*"):
            if file.is_symlink() or not file.is_file() and not file.is_dir():
                raise ValueError("Source links and special files are forbidden")
            if file.is_file():
                relative = file.relative_to(root).as_posix()
                if not (re.fullmatch(r"(?:src|tests)/[A-Za-z0-9_./-]+\.rs", relative) or re.fullmatch(r"tests/fixtures/[A-Za-z0-9_-]+\.json", relative)) or ".." in file.relative_to(root).parts:
                    raise ValueError("Only Rust source and JSON test fixtures belong in src/ and tests/")
                files.add(file.relative_to(root).as_posix())
    for file in files:
        if (root / file).is_symlink() or not (root / file).is_file():
            raise ValueError(f"Missing regular source file: {file}")
    if not {"src/lib.rs", "tests/crypto.rs", "tests/parse.rs", "tests/policy_json.rs", "tests/fixtures/policy-json.json"}.issubset(files):
        raise ValueError("Missing library or public API installation tests")
    return sorted(files)


def validate(root=ROOT, tag=None):
    root = Path(root)
    pkg = manifest(root)
    data = json.loads((root / "release.json").read_text())
    expected_tag = f"primitives-v{pkg['version']}"
    if data.get("schema") != 1 or data.get("crate") != NAME or data.get("version") != pkg["version"] or data.get("tag") != expected_tag or tag and tag != expected_tag or not re.fullmatch(r"[0-9a-f]{40}", data.get("source_commit", "")):
        raise ValueError("Release manifest, source commit, or tag mismatch")
    hashes = {file: digest(root / file) for file in source_files(root)}
    if data.get("files") != hashes:
        raise ValueError("Rust source differs from the release manifest")
    return data


def stage(source, commit, root=ROOT):
    source, root = Path(source), Path(root)
    if source.resolve() == root.resolve():
        raise ValueError("Stage into a different directory")
    pkg = manifest(source)
    files = source_files(source)
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError("Expected a full source commit")
    # Preserve public publication policy and all other SDK folders.
    for directory in ("src", "tests"):
        shutil.rmtree(root / directory, ignore_errors=True)
    for file in files:
        destination = root / file
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source / file, destination)
    data = {"schema": 1, "crate": NAME, "version": pkg["version"], "tag": f"primitives-v{pkg['version']}", "source_commit": commit, "files": {file: digest(root / file) for file in files}}
    (root / "release.json").write_text(json.dumps(data, indent=2) + "\n")
    validate(root)
    return data


def assert_context(data, env):
    ref = f"refs/tags/{data['tag']}"
    if not (env.get("GITHUB_ACTIONS") == "true" and env.get("GITHUB_REPOSITORY") == REPOSITORY and env.get("GITHUB_REF") == ref and env.get("RELEASE_TAG") == data["tag"] and env.get("GITHUB_WORKFLOW_REF") == f"{REPOSITORY}/.github/workflows/primitives.yml@{ref}" and (env.get("GITHUB_EVENT_NAME") == "push" or env.get("GITHUB_EVENT_NAME") == "workflow_dispatch" and env.get("PUBLISH") == "true")):
        raise ValueError("Publish only from the public primitives.yml workflow at its matching Rust tag; manual retries require publish=true")


def package(root=ROOT):
    data = validate(root, os.environ.get("RELEASE_TAG") or None)
    subprocess.run(["cargo", "package", "--locked", "--all-features"], cwd=root, check=True)
    return Path(root) / "target/package" / f"{NAME}-{data['version']}.crate"


def unpack(archive, destination, root=ROOT):
    data = validate(root, os.environ.get("RELEASE_TAG") or None)
    prefix = f"{NAME}-{data['version']}"
    expected = set(source_files(Path(root))) | {"Cargo.toml.orig", ".cargo_vcs_info.json"}
    with tarfile.open(archive, "r:gz") as crate:
        seen = set()
        for member in crate.getmembers():
            parts = Path(member.name).parts
            if not member.isfile() or len(parts) < 2 or parts[0] != prefix or ".." in parts:
                raise ValueError("Unexpected crate path or entry")
            file = Path(*parts[1:]).as_posix()
            if file not in expected or file in seen:
                raise ValueError("Unexpected or repeated crate file")
            seen.add(file)
            content = crate.extractfile(member).read()
            # Cargo normalizes Cargo.toml but retains the original manifest.
            original = "Cargo.toml" if file == "Cargo.toml.orig" else file
            if original in data["files"] and file != "Cargo.toml" and hashlib.sha256(content).hexdigest() != data["files"][original]:
                raise ValueError(f"Packaged source differs: {file}")
            out = Path(destination) / file
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_bytes(content)
    if not set(data["files"]).issubset(seen) or "Cargo.toml.orig" not in seen:
        raise ValueError("Crate is missing release files")
    return data


def registry_version(version):
    request = urllib.request.Request(f"{REGISTRY}/api/v1/crates/{NAME}/{version}", headers={"User-Agent": "dotenvx-primitives-release (github.com/dotenvx/dotenvx)"})
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)["version"]
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return None
        raise


def prepare_publish(root=ROOT, env=None, read=registry_version):
    env = os.environ if env is None else env
    data = validate(root, env.get("RELEASE_TAG"))
    assert_context(data, env)
    archive = Path(root) / "dist" / f"{NAME}-{data['version']}.crate"
    candidate = package(root)
    if digest(archive) != digest(candidate):
        raise ValueError("Rebuilt crate differs from the artifact tested on all platforms")
    with tempfile.TemporaryDirectory() as temporary:
        unpack(archive, temporary, root)
    existing = read(data["version"])
    if existing:
        if existing.get("num") != data["version"] or existing.get("checksum") != digest(archive) or existing.get("yanked") is not False:
            raise ValueError("Existing immutable crate differs or is yanked; use a new version")
        return False
    return True


def main():
    command, *args = sys.argv[1:]
    if command == "stage":
        stage(*args)
    elif command == "validate":
        validate(tag=os.environ.get("RELEASE_TAG") or None)
    elif command == "package":
        print(package())
    elif command == "unpack":
        unpack(*args)
    elif command == "test":
        data = validate(tag=os.environ.get("RELEASE_TAG") or None)
        archive = ROOT / "dist" / f"{NAME}-{data['version']}.crate"
        with tempfile.TemporaryDirectory() as temporary:
            unpack(archive, temporary)
            for features in ([], ["--all-features"]):
                subprocess.run(["cargo", "test", "--locked", *features], cwd=temporary, check=True)
    elif command == "prepare-publish":
        enabled = prepare_publish()
        with open(os.environ["GITHUB_OUTPUT"], "a") as output:
            output.write(f"publish={str(enabled).lower()}\n")
    elif command == "publish":
        if prepare_publish():
            subprocess.run(["cargo", "publish", "--locked", "--all-features", "--registry", "crates-io"], cwd=ROOT, check=True)
            data = validate()
            archive = ROOT / "dist" / f"{NAME}-{data['version']}.crate"
            for attempt in range(40):
                existing = registry_version(data["version"])
                if existing:
                    if existing.get("checksum") != digest(archive) or existing.get("yanked") is not False:
                        raise ValueError("Published crate does not match the tested artifact")
                    print(f"Verified {NAME} {data['version']} on crates.io")
                    break
                time.sleep(3)
            else:
                raise ValueError("Upload completed but registry propagation was not verified; inspect crates.io before retrying")
    else:
        raise ValueError("Unknown release command")


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        sys.exit(str(error))
