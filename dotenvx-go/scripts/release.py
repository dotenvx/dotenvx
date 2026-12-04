"""Stage and validate the Go module, then publish its subdirectory tag."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

import tempfile
import time
from zipfile import ZipFile, ZIP_DEFLATED

# Keep validation and test runs from adding files to the module tree.
sys.dont_write_bytecode = True

ROOT = Path(__file__).resolve().parents[1]
REPOSITORY = "dotenvx/dotenvx"
MODULE = "github.com/dotenvx/dotenvx/dotenvx-go"
PLATFORMS = ["darwin_amd64", "darwin_arm64", "linux_amd64", "linux_arm64"]
SOURCES = ["go.mod", "dotenvx.go", "native.go", "native_unsupported.go", "README.md", "CHANGELOG.md", "LICENSE"]
POLICY = [".gitattributes", ".gitignore", "DEVELOPMENT.md", "scripts/release.py", "scripts/release_test.py"]
FILES = POLICY + SOURCES + ["load_test.go", "native_unsupported_test.go", "testdata/encrypted.json", "testdata/mlkem768.json"] + [f"lib/{platform}/libdotenvx_go_native.a" for platform in PLATFORMS]


def digest(file):
    return hashlib.sha256(Path(file).read_bytes()).hexdigest()


def version(value):
    if not isinstance(value, str) or not re.fullmatch(r"[01]\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)", value):
        raise ValueError("Expected a stable Go v0/v1 version; v2 needs a /v2 module path")


def tree_files(root):
    """Inventory the actual tree; never follow links or silently omit inputs."""
    root = Path(root)
    if root.is_symlink() or not root.is_dir():
        raise ValueError("Expected a regular module directory")
    files = []
    directories = {parent.as_posix() for file in FILES for parent in Path(file).parents}
    for candidate in root.rglob("*"):
        name = candidate.relative_to(root).as_posix()
        if candidate.is_symlink() or not (candidate.is_file() or candidate.is_dir()):
            raise ValueError(f"Expected a regular module file or directory: {name}")
        if candidate.is_dir():
            if name not in directories:
                raise ValueError(f"Unexpected module directory: {name}")
        else:
            files.append(name)
    return sorted(files)


def source_files(root):
    actual_tree = set(tree_files(root))
    unexpected = actual_tree - set(FILES) - {"release.json"}
    if unexpected:
        raise ValueError(f"Unexpected module files: {', '.join(sorted(unexpected))}")
    actual = []
    for file in FILES:
        candidate = root / file
        if candidate.is_symlink() or any((root / parent).is_symlink() for parent in Path(file).parents if parent != Path(".")) or not candidate.is_file():
            raise ValueError(f"Missing regular module file: {file}")
        if candidate.stat().st_size > 100 * 1024 * 1024:
            raise ValueError("Module file exceeds GitHub's file-size limit")
        if file.endswith(".a"):
            with candidate.open("rb") as archive:
                if archive.read(8) != b"!<arch>\n":
                    raise ValueError("Expected a complete static archive, not an LFS pointer or thin archive")
        actual.append(file)
    if sum((root / file).stat().st_size for file in actual) > 500 * 1024 * 1024:
        raise ValueError("Module exceeds Go's uncompressed module-size limit")
    # The module has no Go dependencies, replacement directives, or toolchain hooks.
    if (root / "go.mod").read_text().strip() != f"module {MODULE}\n\ngo 1.22":
        raise ValueError("Unexpected Go module path or directives")
    return actual


def validate(root=ROOT, tag=None):
    root = Path(root)
    data = json.loads((root / "release.json").read_text())
    version(data.get("version"))
    if data.get("schema") != 1 or data.get("module") != MODULE or data.get("tag") != f"go-v{data['version']}" or data.get("module_tag") != f"dotenvx-go/v{data['version']}" or tag and tag != data["tag"] or not re.fullmatch(r"[0-9a-f]{40}", data.get("source_commit", "")):
        raise ValueError("Go release tag, module, or source identity mismatch")
    if data.get("files") != {file: digest(root / file) for file in source_files(root)}:
        raise ValueError("Go release files differ from their manifest")
    return data


def stage(source, libraries, tests, release_version, commit, root=ROOT):
    source, libraries, tests, root = Path(source), Path(libraries), Path(tests), Path(root)
    version(release_version)
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError("Expected a full source commit")
    if source.resolve() == root.resolve():
        raise ValueError("Stage into a different directory")
    if (source / "go.mod").read_text().strip() != f"module {MODULE}\n\ngo 1.22":
        raise ValueError("Source must use the public subdirectory module path")
    # Validate all native artifacts before modifying the destination snapshot.
    for platform in PLATFORMS:
        file = libraries / platform / "libdotenvx_go_native.a"
        if file.is_symlink() or not file.is_file() or not 8 < file.stat().st_size <= 100 * 1024 * 1024:
            raise ValueError(f"Missing or invalid native archive for {platform}")
        with file.open("rb") as archive:
            if archive.read(8) != b"!<arch>\n":
                raise ValueError("Invalid native archive")
    for file in SOURCES:
        shutil.copyfile(source / file, root / file)
    # The public repo owns its workflow, release tooling, and unsupported-platform test.
    text = tests.read_text().replace("../dotenvx-cli/fixtures/", "testdata/")
    (root / "load_test.go").write_text("//go:build cgo && (darwin || linux) && (amd64 || arm64)\n\n" + text)
    (root / "testdata").mkdir(exist_ok=True)
    for file in ["encrypted.json", "mlkem768.json"]:
        shutil.copyfile(tests.parent.parent / "dotenvx-cli/fixtures" / file, root / "testdata" / file)
    for platform in PLATFORMS:
        destination = root / "lib" / platform / "libdotenvx_go_native.a"
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(libraries / platform / "libdotenvx_go_native.a", destination)
    subprocess.run(["gofmt", "-w", str(root / "load_test.go")], check=True)
    data = {"schema": 1, "module": MODULE, "version": release_version, "tag": f"go-v{release_version}", "module_tag": f"dotenvx-go/v{release_version}", "source_commit": commit, "files": {file: digest(root / file) for file in source_files(root)}}
    (root / "release.json").write_text(json.dumps(data, indent=2) + "\n")
    validate(root)
    return data


def write_module_zip(root, destination, module_version):
    # Inventory the real module tree, including policy, docs and release.json.
    # Validation rejects every extra file instead of hiding it from consumers.
    validate(root)
    with ZipFile(destination, "w", ZIP_DEFLATED) as archive:
        for file in tree_files(root):
            archive.write(root / file, f"{MODULE}@{module_version}/{file}")


def verify_download(root, downloaded, data):
    # Go's proxy packages the real repository subtree, not our old file list.
    # Check the full downloaded inventory and the manifest itself as well.
    downloaded_data = validate(downloaded)
    if downloaded_data != data or digest(downloaded / "release.json") != digest(root / "release.json"):
        raise ValueError("Published Go module differs from the tested snapshot")


def test_install(root=ROOT):
    root = Path(root)
    data = validate(root, os.environ.get("RELEASE_TAG") or None)
    v = "v" + data["version"]
    with tempfile.TemporaryDirectory() as temporary:
        base = Path(temporary)
        proxy = base / "proxy" / MODULE / "@v"
        proxy.mkdir(parents=True)
        (proxy / f"{v}.info").write_text(json.dumps({"Version": v, "Time": "2026-01-01T00:00:00Z"}))
        (proxy / f"{v}.mod").write_bytes((root / "go.mod").read_bytes())
        write_module_zip(root, proxy / f"{v}.zip", v)
        consumer = base / "consumer"
        consumer.mkdir()
        (consumer / "go.mod").write_text(f"module go-release-consumer\n\ngo 1.22\n\nrequire {MODULE} {v}\n")
        for file in ["load_test.go", "native_unsupported_test.go"]:
            shutil.copyfile(root / file, consumer / file)
        shutil.copytree(root / "testdata", consumer / "testdata")
        env = {**os.environ, "GOPROXY": (base / "proxy").as_uri(), "GOSUMDB": "off", "GOMODCACHE": str(base / "modcache"), "GOWORK": "off"}
        subprocess.run(["go", "get", f"{MODULE}@{v}"], cwd=consumer, env=env, check=True)
        subprocess.run(["go", "test", "-count=1", "./..."], cwd=consumer, env=env, check=True)
        if env.get("CGO_ENABLED", "1") != "0" and sys.platform != "win32":
            example = (root / "README.md").read_text().split("```go\n", 1)[1].split("```", 1)[0]
            (consumer / "cmd/smoke").mkdir(parents=True)
            (consumer / "cmd/smoke/main.go").write_text(example)
            (consumer / ".env").write_text("HELLO=World\n")
            smoke_env = {k: value for k, value in env.items() if not k.startswith("DOTENV") and k != "HELLO"}
            output = subprocess.run(["go", "run", "./cmd/smoke"], cwd=consumer, env=smoke_env, check=True, capture_output=True, text=True)
            if output.stdout.strip() != "Hello World" or output.stderr.strip() != "⟐ injected env (1) from .env":
                raise ValueError("Installed README quickstart did not produce the expected output")
        print(f"Verified installed {MODULE}@{v} without a source checkout, replace directive, or Rust toolchain")


def assert_context(data, env, commit):
    ref = f"refs/tags/{data['tag']}"
    if not (env.get("GITHUB_ACTIONS") == "true" and env.get("GITHUB_REPOSITORY") == REPOSITORY and env.get("GITHUB_REF") == ref and env.get("RELEASE_TAG") == data["tag"] and env.get("GITHUB_SHA") == commit and re.fullmatch(r"[0-9a-f]{40}", commit) and env.get("GITHUB_WORKFLOW_REF") == f"{REPOSITORY}/.github/workflows/go.yml@{ref}" and (env.get("GITHUB_EVENT_NAME") == "push" or env.get("GITHUB_EVENT_NAME") == "workflow_dispatch" and env.get("PUBLISH") == "true")):
        raise ValueError("Publish only from the public go.yml workflow at its exact staging tag; manual retries require publish=true")


def existing_ref(tag):
    result = subprocess.run(["gh", "api", f"repos/{REPOSITORY}/git/ref/tags/{tag}"], text=True, capture_output=True)
    if result.returncode:
        if "HTTP 404" in result.stderr:
            return None
        raise RuntimeError(result.stderr)
    return json.loads(result.stdout)["object"]


def prepare_publish(root=ROOT, env=None, read=existing_ref):
    env = os.environ if env is None else env
    data = validate(root, env.get("RELEASE_TAG"))
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
    assert_context(data, env, commit)
    if data.get("bootstrap_native_origin"):
        raise ValueError("The migration snapshot cannot publish; prepare a new Go source release")
    existing = read(data["module_tag"])
    if existing and (existing.get("type") != "commit" or existing.get("sha") != commit):
        raise ValueError("Existing immutable Go module tag points to a different commit")
    return data, commit, not existing


def publish(root=ROOT):
    data, commit, missing = prepare_publish(root)
    if missing:
        subprocess.run(["gh", "api", f"repos/{REPOSITORY}/git/refs", "--method", "POST", "-f", f"ref=refs/tags/{data['module_tag']}", "-f", f"sha={commit}"], check=True, stdout=subprocess.DEVNULL)
    # A Git tag is Go's publication boundary. Confirm the real proxy/checksum
    # path serves the same source and four native libraries after creating it.
    with tempfile.TemporaryDirectory() as temporary:
        env = {**os.environ, "GOPROXY": "https://proxy.golang.org", "GOSUMDB": "sum.golang.org", "GOMODCACHE": temporary, "GOWORK": "off"}
        for attempt in range(40):
            result = subprocess.run(["go", "mod", "download", "-json", f"{MODULE}@v{data['version']}"], cwd=root, env=env, capture_output=True, text=True)
            if result.returncode == 0:
                downloaded = Path(json.loads(result.stdout)["Dir"])
                verify_download(root, downloaded, data)
                print(f"Verified published {MODULE}@v{data['version']}")
                return
            time.sleep(5)
        raise ValueError("Module tag exists but proxy propagation was not verified; rerun this workflow without moving the tag")


def main():
    command, *args = sys.argv[1:]
    if command == "stage":
        stage(*args)
    elif command == "validate":
        validate(tag=os.environ.get("RELEASE_TAG") or None)
    elif command == "test-install":
        test_install()
    elif command == "publish":
        publish()
    else:
        raise ValueError("Unknown release command")


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        sys.exit(str(error))
