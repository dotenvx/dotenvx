"""Check one immutable public release once. Never publish, retry, or sleep."""
import argparse
import base64
from concurrent.futures import ThreadPoolExecutor
import hashlib
import io
import json
import re
import subprocess
import sys
sys.dont_write_bytecode = True
import tarfile
from urllib.parse import quote
from urllib.request import Request, urlopen
from zipfile import ZipFile

PACKAGES = {
    "nodejs": "dotenvx-nodejs", "next-env": "next-env", "go": "dotenvx-go",
    "primitives": "dotenvx-primitives", "rust": "dotenvx-rust",
    "python": "python-dotenvx", "ruby": "dotenvx-ruby",
}


def fetch(url):
    request = Request(url, headers={"User-Agent": "dotenvx-release-verification (github.com/dotenvx/dotenvx)"})
    with urlopen(request, timeout=30) as response:
        return response.read()


def metadata(url):
    return json.loads(fetch(url))


def require(condition, message):
    if not condition:
        raise ValueError(message)


def release_manifest(package, version):
    require(package in PACKAGES, "Unknown package")
    pattern = r"3\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:-rc(?:0|[1-9][0-9]*))?" if package == "nodejs" else r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)"
    require(re.fullmatch(pattern, version), "Use an exact release version")
    tag = f"{package}-v{version}"
    endpoint = f"repos/dotenvx/dotenvx/contents/{PACKAGES[package]}/release.json?ref={tag}"
    result = json.loads(subprocess.check_output(["gh", "api", endpoint], timeout=30))
    data = json.loads(base64.b64decode(result["content"]))
    require(data.get("version") == version and data.get("tag") == tag, "Manifest does not match the requested tag")
    return data


def verify_npm(name, version, integrity, channel):
    info = metadata(f"https://registry.npmjs.org/{quote(name, safe='')}/{version}")
    require(info.get("name") == name and info.get("version") == version and info.get("dist", {}).get("integrity") == integrity, f"Published contents differ: {name}")
    tags = metadata(f"https://registry.npmjs.org/-/package/{quote(name, safe='')}/dist-tags")
    require(tags.get(channel) == version, f"{name}@{version} is available but no longer/currently not {channel}; inspect the channel before retrying")
    print(f"Verified {name}@{version}: integrity and {channel}")


def verify_files(files, expected):
    require(set(files) == set(expected), "Published file inventory differs")
    for file, checksum in expected.items():
        require(hashlib.sha256(files[file]).hexdigest() == checksum, f"Published source differs: {file}")


def verify(package, data):
    version = data["version"]
    if package == "nodejs":
        channel = "next" if "-rc" in version else "latest"
        # Nine independent read-only checks; no serial registry waits.
        with ThreadPoolExecutor(max_workers=9) as pool:
            list(pool.map(lambda item: verify_npm(item[0], version, item[1]["integrity"], channel), data["packages"].items()))
    elif package == "next-env":
        verify_npm("@dotenvx/next-env", version, data["archive"]["integrity"], "latest")
    elif package in ("primitives", "rust"):
        name = "dotenvx-primitives" if package == "primitives" else "dotenvx-official"
        info = metadata(f"https://crates.io/api/v1/crates/{name}/{version}")["version"]
        require(info["num"] == version and info["yanked"] is False, "Crate identity differs or version is yanked")
        content = fetch(f"https://static.crates.io/crates/{name}/{name}-{version}.crate")
        require(hashlib.sha256(content).hexdigest() == info["checksum"], "Crate checksum differs")
        files = {}
        with tarfile.open(fileobj=io.BytesIO(content), mode="r:gz") as archive:
            for member in archive.getmembers():
                prefix = f"{name}-{version}/"
                require(member.isfile() and member.name.startswith(prefix), "Unexpected crate entry")
                file = member.name[len(prefix):]
                require(file not in files, "Duplicate crate entry")
                files[file] = archive.extractfile(member).read()
        # Cargo normalizes Cargo.toml and retains the exact source as .orig.
        require(set(files) == set(data["files"]) | {"Cargo.toml.orig", ".cargo_vcs_info.json"}, "Crate file inventory differs")
        files["Cargo.toml"] = files.pop("Cargo.toml.orig")
        del files[".cargo_vcs_info.json"]
        verify_files(files, data["files"])
    elif package == "go":
        module = "github.com/dotenvx/dotenvx/dotenvx-go"
        require(data["module"] == module, "Unexpected Go module")
        content = fetch(f"https://proxy.golang.org/{module}/@v/v{version}.zip")
        files = {}
        with ZipFile(io.BytesIO(content)) as archive:
            prefix = f"{module}@v{version}/"
            for file in archive.namelist():
                require(file.startswith(prefix) and file[len(prefix):] not in files, "Unexpected or duplicate module entry")
                files[file[len(prefix):]] = archive.read(file)
        require(json.loads(files.pop("release.json")) == data, "Go release manifest differs")
        verify_files(files, data["files"])
    elif package == "python":
        files = metadata(f"https://pypi.org/pypi/python-dotenvx/{version}/json")["urls"]
        verify = {item["filename"]: item["digests"]["sha256"] for item in files}
        require(verify == data["wheels"], "Published wheel inventory or checksums differ")
    elif package == "ruby":
        files = {}
        for name in ("dotenvx", "dotenvx-rails"):
            for item in metadata(f"https://rubygems.org/api/v1/versions/{name}.json"):
                if item["number"] == version:
                    platform = "" if item["platform"] == "ruby" else f"-{item['platform']}"
                    files[f"{name}-{version}{platform}.gem"] = item["sha"]
        require(files == data["gems"], "Published gem inventory or checksums differ")
    else:
        raise ValueError("Unknown package")
    print(f"Verified {package} {version} against its immutable release manifest")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", choices=PACKAGES)
    parser.add_argument("version")
    args = parser.parse_args()
    try:
        verify(args.package, release_manifest(args.package, args.version))
    except Exception as error:
        parser.exit(1, f"Verification failed: {error}\nIf the registry is still processing the upload, rerun only this verification workflow later. Do not bump or republish the version.\n")
