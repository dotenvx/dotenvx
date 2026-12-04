"""Validate the immutable Python wheel release and prepare only missing uploads."""
import argparse
from email.parser import BytesParser
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import urllib.error
import urllib.request
from zipfile import ZipFile

FAMILIES = {"linux-x86_64", "linux-aarch64", "macos-x86_64", "macos-arm64", "windows-x86_64"}
REPOSITORY = "dotenvx/dotenvx"


def fail(message):
    raise SystemExit(message)


def wheel_family(filename, version):
    match = re.fullmatch(r"python_dotenvx-" + re.escape(version) + r"-cp38-abi3-(.+)\.whl", filename)
    if not match:
        fail("Unexpected wheel name or ABI: " + filename)
    families = set()
    for tag in match[1].split("."):
        if re.fullmatch(r"manylinux(?:2014|_\d+_\d+)_x86_64", tag):
            families.add("linux-x86_64")
        elif re.fullmatch(r"manylinux(?:2014|_\d+_\d+)_aarch64", tag):
            families.add("linux-aarch64")
        elif re.fullmatch(r"macosx_\d+_\d+_x86_64", tag):
            families.add("macos-x86_64")
        elif re.fullmatch(r"macosx_\d+_\d+_arm64", tag):
            families.add("macos-arm64")
        elif tag == "win_amd64":
            families.add("windows-x86_64")
        else:
            fail("Unsupported wheel platform: " + tag)
    if len(families) != 1:
        fail("Ambiguous wheel platforms: " + filename)
    return families.pop(), {"cp38-abi3-" + tag for tag in match[1].split(".")}


def check_wheel(path, version):
    family, tags = wheel_family(path.name, version)
    prefix = "python_dotenvx-" + version + ".dist-info/"
    with ZipFile(path) as wheel:
        if wheel.testzip() is not None:
            fail("Corrupt wheel: " + path.name)
        metadata = BytesParser().parsebytes(wheel.read(prefix + "METADATA"))
        if metadata.get_all("Name") != ["python-dotenvx"] or metadata.get_all("Version") != [version]:
            fail("Wheel package identity mismatch: " + path.name)
        info = BytesParser().parsebytes(wheel.read(prefix + "WHEEL"))
        if set(info.get_all("Tag", [])) != tags or info.get("Root-Is-Purelib", "").lower() != "false":
            fail("Wheel tags or native-library metadata mismatch: " + path.name)
        extension = ".pyd" if family.startswith("windows-") else ".so"
        native = [name for name in wheel.namelist() if name.startswith("dotenvx/_native") and name.endswith(extension)]
        if len(native) != 1 or not wheel.getinfo(native[0]).file_size:
            fail("Missing native extension: " + path.name)
    return family


def manifest(root, tag=None):
    root = Path(root)
    data = json.loads((root / "release.json").read_text(encoding="utf-8"))
    version = data["version"]
    if not isinstance(version, str) or not re.fullmatch(r"\d+\.\d+\.\d+", version):
        fail("Invalid Python release version")
    if data["tag"] != "python-v" + version or (tag and tag != data["tag"]):
        fail("Release tag/version mismatch")
    if data["artifacts"] not in {"github-release", "pypi"}:
        fail("Invalid artifact source")
    if len(data["wheels"]) != 5:
        fail("Expected exactly five supported wheels")
    families = [wheel_family(name, version)[0] for name in data["wheels"]]
    if set(families) != FAMILIES:
        fail("Missing or duplicate wheel platform")
    if not all(isinstance(sha, str) and re.fullmatch(r"[0-9a-f]{64}", sha) for sha in data["wheels"].values()):
        fail("Invalid wheel checksum")
    return data


def verify(root, tag=None, wheels=None):
    root = Path(root)
    data = manifest(root, tag)
    wheels = Path(wheels) if wheels is not None else root / "dist"
    files = sorted(wheels.iterdir())
    if {p.name for p in files} != set(data["wheels"]) or not all(p.is_file() for p in files):
        fail("Expected exactly five supported wheels")
    for path in files:
        if hashlib.sha256(path.read_bytes()).hexdigest() != data["wheels"][path.name]:
            fail("Wheel checksum mismatch: " + path.name)
        check_wheel(path, data["version"])
        with ZipFile(path) as wheel:
            for name in wheel.namelist():
                if name.startswith("dotenvx/") and name.endswith(".py"):
                    if ".." in Path(name).parts:
                        fail("Invalid wheel source path")
                    snapshot = root / "src" / name
                    # Git's Windows checkout may use CRLF; wheel sources use LF.
                    if not snapshot.is_file() or snapshot.read_bytes().replace(b"\r\n", b"\n") != wheel.read(name).replace(b"\r\n", b"\n"):
                        fail("Python source differs from wheel: " + name)
    return data


def fetch_bytes(url):
    if not url.startswith("https://"):
        fail("Artifact downloads require HTTPS")
    request = urllib.request.Request(url, headers={"User-Agent": "python-dotenvx-release"})
    with urllib.request.urlopen(request, timeout=120) as response:
        if not response.url.startswith("https://"):
            fail("Artifact downloads require HTTPS")
        return response.read()


def pypi_files(version):
    request = urllib.request.Request("https://pypi.org/pypi/python-dotenvx/" + version + "/json", headers={"User-Agent": "python-dotenvx-release"})
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)["urls"]
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return []
        raise


def download(root, tag=None, fetch_metadata=pypi_files, fetch=fetch_bytes, run=subprocess.run):
    root = Path(root)
    data = manifest(root, tag)
    with tempfile.TemporaryDirectory(prefix="python-dotenvx-download-") as temporary:
        directory = Path(temporary)
        if data["artifacts"] == "github-release":
            run(["gh", "release", "download", data["tag"], "--repo", REPOSITORY, "--pattern", "*.whl", "--dir", str(directory)], check=True)
        else:
            published = {item["filename"]: item for item in fetch_metadata(data["version"])}
            for name, digest in data["wheels"].items():
                item = published.get(name)
                if not item or item["digests"]["sha256"] != digest:
                    fail("Published wheel checksum mismatch: " + name)
                (directory / name).write_bytes(fetch(item["url"]))
        verify(root, tag, wheels=directory)
        destination = root / "dist"
        destination.mkdir(exist_ok=True)
        for old in destination.glob("*.whl"):
            old.unlink()
        for name in data["wheels"]:
            shutil.copyfile(directory / name, destination / name)
    return data


def prepare_upload(root, tag, fetch=pypi_files):
    root = Path(root)
    data = verify(root, tag)
    env = os.environ
    authorized = env.get("GITHUB_ACTIONS") == "true" and env.get("GITHUB_REPOSITORY") == REPOSITORY and tag == data["tag"] and (
        (env.get("GITHUB_EVENT_NAME") == "push" and env.get("GITHUB_REF") == "refs/tags/" + tag) or
        (env.get("GITHUB_EVENT_NAME") == "workflow_dispatch" and env.get("PUBLISH") == "true" and env.get("RELEASE_TAG") == tag))
    if not authorized:
        fail("Prepare uploads only from the matching Python release workflow")
    existing = {item["filename"]: item["digests"]["sha256"] for item in fetch(data["version"])}
    pending = []
    for name, digest in data["wheels"].items():
        if name in existing:
            if existing[name] != digest:
                fail("Already published with different contents: " + name)
            print("Already published " + name + " (matching SHA-256)")
        else:
            pending.append(name)
    upload = root / ".pypi-upload"
    if upload.exists():
        shutil.rmtree(upload)
    upload.mkdir()
    for name in pending:
        shutil.copyfile(root / "dist" / name, upload / name)
    if env.get("GITHUB_OUTPUT"):
        with open(env["GITHUB_OUTPUT"], "a") as output:
            output.write("count=" + str(len(pending)) + "\n")
    return pending


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["manifest", "download", "verify", "prepare-upload"])
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    tag = os.environ.get("RELEASE_TAG")
    if args.command == "manifest":
        manifest(root, tag)
    elif args.command == "download":
        download(root, tag)
    elif args.command == "verify":
        verify(root, tag)
        print("Python release contents verified")
    else:
        prepare_upload(root, tag)


if __name__ == "__main__":
    main()
