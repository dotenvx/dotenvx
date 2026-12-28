#!/bin/sh

set -e
OS=""
ARCH=""
VERSION="2.0.0"
PRIMARY_DIRECTORY="/usr/local/bin"
DIRECTORY="$PRIMARY_DIRECTORY"
FALLBACK_DIRECTORY="$HOME/.local/bin"
GITHUB_RELEASES_URL="https://github.com/dotenvx/dotenvx/releases"
INSTALL_SCRIPT_URL="https://dotenvx.sh"
FORCE=""

#  ./install.sh
#   _________________________________________________________________________________________________
#  |                                                                                                 |
#  |  ____        _                            .---.                                                 |
#  | |  _ \  ___ | |_ ___ _ ____   ____  __   /     \________________                                |
#  | | | | |/ _ \| __/ _ \ '_ \ \ / /\ \/ /   | ( )  ________   _   _|                               |
#  | | |_| | (_) | ||  __/ | | \ V /  >  <    \     /        | | | |                                 |
#  | |____/ \___/ \__\___|_| |_|\_/  /_/\_\    `---'         '-' '-'                                 |
#  |                                                                                                 |
#  |  *Secure Dotenv*–from the creator of [`dotenv`](https://github.com/motdotla/dotenv).            |
#  |                                                                                                 |
#  |  * run anywhere (cross-platform)                                                                |
#  |  * multi-environment                                                                            |
#  |  * encrypted envs                                                                               |
#  |                                                                                                 |
#  |  ## Install                                                                                     |
#  |                                                                                                 |
#  |  ```sh                                                                                          |
#  |  curl -sfS https://dotenvx.sh | sh                                                              |
#  |  ```                                                                                            |
#  |                                                                                                 |
#  |  or self-execute this file:                                                                     |
#  |                                                                                                 |
#  |  ```sh                                                                                          |
#  |  curl -sfS https://dotenvx.sh > install.sh                                                      |
#  |  chmod +x install.sh                                                                            |
#  |  ./install.sh                                                                                   |
#  |  ```                                                                                            |
#  |                                                                                                 |
#  |  more install examples:                                                                         |
#  |                                                                                                 |
#  |  ```sh                                                                                          |
#  |  # curl examples                                                                                |
#  |  curl -sfS "https://dotenvx.sh" | sudo sh                                                       |
#  |  curl -sfS "https://dotenvx.sh?version=2.3.1" | sh                                              |
#  |  curl -sfS "https://dotenvx.sh?directory=." | sh                                                |
#  |  curl -sfS "https://dotenvx.sh?directory=/custom/path&version=2.3.1" | sh                       |
#  |                                                                                                 |
#  |  # self-executing examples                                                                      |
#  |  ./install.sh --version=2.3.1                                                                   |
#  |  ./install.sh --directory=.                                                                     |
#  |  ./install.sh --directory=/custom/path --version=2.3.1                                          |
#  |  ./install.sh --help                                                                            |
#  |  ```                                                                                            |
#  |                                                                                                 |
#  |  ## Usage                                                                                       |
#  |                                                                                                 |
#  |  ```sh                                                                                          |
#  |  $ echo "HELLO=World" > .env                                                                    |
#  |  $ echo "console.log('Hello ' + process.env.HELLO)" > index.js                                  |
#  |                                                                                                 |
#  |  $ node index.js                                                                                |
#  |  Hello undefined # without dotenvx                                                              |
#  |                                                                                                 |
#  |  $ dotenvx run -- node index.js                                                                 |
#  |  Hello World # with dotenvx                                                                     |
#  |  ```                                                                                            |
#  |                                                                                                 |
#  |  see [`dotenvx`](https://github.com/dotenvx/dotenvx) for extended usage guides.                 |
#  |                                                                                                 |
#  |_________________________________________________________________________________________________|

# usage ---------------------------------
usage() {
  echo "Usage: $0 [options] [command]"
  echo ""
  echo "install dotenvx – Secure Dotenv"
  echo ""
  echo "Options:"
  echo "  --os              override operating system (e.g., linux, darwin)"
  echo "  --arch            override architecture (e.g., x64, arm64)"
  echo "  --directory       directory to install dotenvx to (default: \"/usr/local/bin\")"
  echo "  --force           force reinstallation even if already installed (default: false)"
  echo "  --version         version of dotenvx to install (default: \"$VERSION\")"
  echo ""
  echo "Commands:"
  echo "  install           install dotenvx"
  echo "  help              display help"
}

# machine checks ------------------------
is_version_valid() {
  if [ -z "$VERSION" ]; then
    echo "[INSTALLATION_FAILED] VERSION ($VERSION) is blank in install.sh script"
    echo "? set VERSION to valid semantic semver version and try again"

    return 1
  fi

  local semver_regex="^([0-9]+)\.([0-9]+)\.([0-9]+)$"
  if echo "$VERSION" | grep -Eq "$semver_regex"; then
    return 0
  else
    echo "[INSTALLATION_FAILED] VERSION ($VERSION) is not a valid semantic version in install.sh script"
    echo "? set VERSION to valid semantic semver version and try again"

    return 1
  fi
}

is_directory_writable() {
  # check installation directory is writable
  if [ ! -w "$(directory)" ]; then
    echo "[INSTALLATION_FAILED] the installation directory [$(directory)] is not writable by the current user"
    echo "? run as root [$(help_sudo_install_command "$0")] or choose a writable directory like your current directory [$(help_customize_directory_command "$0")]"

    return 1
  fi

  return 0
}

select_install_directory() {
  if [ "$DIRECTORY" = "$PRIMARY_DIRECTORY" ] && [ ! -w "$DIRECTORY" ]; then
    DIRECTORY="$FALLBACK_DIRECTORY"
  fi

  return 0
}

create_install_directory() {
  mkdir -p "$(directory)" 2>/dev/null || true
  return 0
}

is_directory_in_path() {
  if [ "$(directory)" != "$FALLBACK_DIRECTORY" ]; then
    return 0
  fi

  case ":$PATH:" in
  *":$(directory):"*) return 0 ;;
  *)
    echo "[INSTALLATION_FAILED] the installation directory [$(directory)] is not in your PATH"
    echo "? add it to your PATH [$(help_add_directory_to_path_command)] and try again"
    return 1
    ;;
  esac
}

is_curl_installed() {
  local curl_path="$(which_curl)"

  if [ -z "$curl_path" ]; then
    echo "[INSTALLATION_FAILED] curl is required and is not installed"
    echo "? install curl [$(help_install_curl_command)] and try again"

    return 1
  fi

  return 0
}

is_os_supported() {
  local os="$(os)"

  case "$os" in
  linux) os="linux" ;;
  darwin) os="darwin" ;;
  *)
    echo "[INSTALLATION_FAILED] your operating system ${os} is currently unsupported"
    echo "? request support by opening an issue at [https://github.com/dotenvx/dotenvx/issues]"

    return 1
    ;;
  esac

  return 0
}

is_arch_supported() {
  local arch="$(arch)"

  case "$arch" in
  x86_64) arch="x86_64" ;;
  amd64) arch="amd64" ;;
  arm64) arch="arm64" ;;
  aarch64) arch="aarch64" ;;
  armv7l) arch="armv7l" ;;
  *)
    echo "[INSTALLATION_FAILED] your architecture ${arch} is currently unsupported - must be x86_64, amd64, arm64, aarch64, or armv7l"
    echo "? request support by opening an issue at [https://github.com/dotenvx/dotenvx/issues]"

    return 1
    ;;
  esac

  return 0
}

# is_* checks ---------------------------
is_piped() {
  [ "$0" = "sh" ] || [ "$0" = "bash" ]
}

is_ci() {
  [ -n "$CI" ] && [ $CI != 0 ]
}

is_test_mode() {
  [ -n "$TEST_MODE" ] && [ $TEST_MODE != 0 ]
}

is_windows() {
  [ "$(os)" = "windows" ]
}

print_next_run() {
  echo "⮕ next run [dotenvx encrypt]"
}

is_installed() {
  if [ -n "$FORCE" ]; then
    return 1  # force install even if it's already installed
  fi

  local flagged_version="$1"
  local current_version=$("$(directory)/$(binary_name)" --version 2>/dev/null || echo "0")

  # if --version flag passed
  if [ -n "$flagged_version" ]; then
    if [ "$current_version" = "$flagged_version" ]; then
      # return true since version already installed
      return 0
    else
      # return false since version not installed
      return 1
    fi
  fi

  # if no version flag passed
  if [ "$current_version" != "$VERSION" ]; then
    # return false since latest is not installed
    return 1
  fi

  echo "◈ already installed (${current_version}:$(directory)/$(binary_name))"
  print_next_run

  # return true since version already installed
  return 0
}

# helpers -------------------------------
directory() {
  local dir=$DIRECTORY

  case "$dir" in
  ~*/*)
    dir="$HOME/${dir#\~/}"
    ;;
  ~*)
    dir="$HOME/${dir#\~}"
    ;;
  esac

  echo "${dir}"
  return 0
}

os() {
  if [ -n "$OS" ]; then
    echo "$OS"
  else
    echo "$(uname -s | tr '[:upper:]' '[:lower:]')"
  fi
}

arch() {
  if [ -n "$ARCH" ]; then
    echo "$ARCH"
  else
    echo "$(uname -m | tr '[:upper:]' '[:lower:]')"
  fi
}

os_arch() {
  echo "$(os)-$(arch)"

  return 0
}

filename() {
  echo "dotenvx-$VERSION-$(os_arch).tar.gz"

  return 0
}

download_url() {
  echo "$GITHUB_RELEASES_URL/download/v$VERSION/$(filename)"

  return 0
}

checksums_url() {
  echo "$GITHUB_RELEASES_URL/download/v$VERSION/checksums.txt"

  return 0
}

# prints the first whitespace-separated field of each line
first_field() {
  local field rest
  while read -r field rest || [ -n "$field" ]; do
    printf '%s\n' "$field"
  done
}

# prints the checksum listed for exactly this filename, or nothing
checksum_for() {
  local sum name rest
  while read -r sum name rest || [ -n "$sum" ]; do
    if [ "$name" = "$1" ]; then
      printf '%s\n' "$sum"
      return 0
    fi
  done < "$2"
}

sha256_of_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | first_field
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | first_field
  elif command -v openssl >/dev/null 2>&1; then
    openssl dgst -sha256 "$1" | sed 's/.*= *//'
  else
    return 1
  fi
}

verify_checksum() {
  local archive_path="$1"
  local checksums_path="$2"
  local expected
  local actual

  expected=$(checksum_for "$(filename)" "$checksums_path")
  if [ -z "$expected" ]; then
    echo "[INSTALLATION_FAILED] no checksum found for [$(filename)]"
    return 1
  fi

  if ! actual=$(sha256_of_file "$archive_path"); then
    echo "[INSTALLATION_FAILED] sha256sum, shasum, or openssl is required to verify the download"
    return 1
  fi

  if [ "$actual" != "$expected" ]; then
    echo "[INSTALLATION_FAILED] checksum mismatch for [$(filename)]"
    echo "? expected [$expected] but received [$actual]"
    return 1
  fi

  return 0
}

checksum_fingerprint() {
  printf '%.7s\n' "$(checksum_for "$(filename)" "$1")"
}

progress_bar() {
  if $(is_ci); then
    echo "--no-progress-meter"
  else
    echo "--progress-bar"
  fi

  return 0
}

binary_name() {
  if $(is_windows); then
    echo "dotenvx.exe"
  else
    echo "dotenvx"
  fi

  return 0
}

alias_name() {
  if $(is_windows); then
    echo "dx.exe"
  else
    echo "dx"
  fi

  return 0
}

# which_* -------------------------------
which_curl() {
  local result
  result=$(command -v curl 2>/dev/null) # capture the output without displaying it on the screen

  echo "$result"

  return 0
}

which_dotenvx() {
  local result
  result=$(command -v dotenvx 2>/dev/null) # capture the output without displaying it on the screen

  echo "$result"

  return 0
}

# warnings* -----------------------------
warn_of_any_conflict() {
  local dotenvx_path="$(which_dotenvx)"

  if [ "$dotenvx_path" != "" ] && [ "$dotenvx_path" != "$(directory)/$(binary_name)" ]; then
    echo "[DOTENVX_CONFLICT] conflicting dotenvx found at $dotenvx_path" >&2
    echo "? we recommend updating your path to include $(directory)" >&2
  fi

  return 0
}

link_dx_alias() {
  local alias_path="$(directory)/$(alias_name)"

  # do not overwrite an existing dx (another tool or prior install)
  if [ -e "$alias_path" ] || [ -L "$alias_path" ]; then
    return 0
  fi

  ln -s "$(binary_name)" "$alias_path"

  return 0
}

# help text -----------------------------
help_sudo_install_command() {
  if is_piped; then
    echo "curl -sfS $INSTALL_SCRIPT_URL | sudo $0"
  else
    echo "sudo $0"
  fi

  return 0
}

help_customize_directory_command() {
  if is_piped; then
    echo "curl -sfS \"$INSTALL_SCRIPT_URL?directory=.\" | $0"
  else
    echo "$0 --directory=."
  fi

  return 0
}

help_add_directory_to_path_command() {
  echo "export PATH=\"$(directory):\$PATH\""
  return 0
}

help_install_curl_command() {
  if command -v apt-get >/dev/null 2>&1; then
    echo "sudo apt-get update && sudo apt-get install -y curl"
  elif command -v yum >/dev/null 2>&1; then
    echo "sudo yum install -y curl"
  elif command -v brew >/dev/null 2>&1; then
    echo "brew install curl"
  elif command -v pkg >/dev/null 2>&1; then
    echo "sudo pkg install curl"
  else
    echo "install curl manually"
  fi

  return 0
}

# install/run ---------------------------
install_dotenvx() {
  # 0. override version
  VERSION="${1:-$VERSION}"

  # 1. setup tmpdir
  local tmpdir=$(command mktemp -d)
  local archive_path="$tmpdir/$(filename)"
  local checksums_path="$tmpdir/checksums.txt"
  local extract_dir="$tmpdir/extract"

  install_failed_cleanup() {
    echo "[INSTALLATION_FAILED] failed to download release [$(download_url)]"
    echo "? verify the download url and try downloading manually"
    rm -r "$tmpdir"
  }

  # 2. download the release archive and its checksums
  if ! curl $(progress_bar) --fail -L --proto '=https' "$(download_url)" -o "$archive_path"; then
    install_failed_cleanup
    return 1
  fi

  if ! curl $(progress_bar) --fail -L --proto '=https' "$(checksums_url)" -o "$checksums_path"; then
    install_failed_cleanup
    return 1
  fi

  # 3. verify before extracting or installing anything
  if ! verify_checksum "$archive_path" "$checksums_path"; then
    rm -r "$tmpdir"
    return 1
  fi
  echo "▣ verified (sha256:$(checksum_fingerprint "$checksums_path")…)"

  # 4. extract into the temporary directory, then install the verified binary
  mkdir -p "$extract_dir"
  if ! tar xzf "$archive_path" --directory "$extract_dir"; then
    echo "[INSTALLATION_FAILED] failed to extract release [$(filename)]"
    rm -r "$tmpdir"
    return 1
  fi

  if ! mv "$extract_dir/$(binary_name)" "$(directory)/$(binary_name)"; then
    echo "[INSTALLATION_FAILED] failed to install dotenvx to [$(directory)]"
    rm -r "$tmpdir"
    return 1
  fi

  # 5. clean up
  rm -r "$tmpdir"

  # 6. link dx shorthand alias
  link_dx_alias

  # warn of any conflict
  warn_of_any_conflict

  # let user know
  local installed_version="${VERSION:-latest}"
  echo "◈ installed (${installed_version}:$(directory)/$(binary_name))"
  print_next_run

  return 0
}

run() {
  # parse arguments
  for arg in "$@"; do
    case $arg in
    os=* | --os=*)
      OS="${arg#*=}"
      ;;
    arch=* | --arch=*)
      ARCH="${arg#*=}"
      ;;
    version=* | --version=*)
      VERSION="${arg#*=}"
      ;;
    directory=* | --directory=*)
      DIRECTORY="${arg#*=}"
      ;;
    force | --force | force=true)
      FORCE="1"
      ;;
    help | --help)
      usage
      return 0
      ;;
    *)
      # Unknown option
      echo "Unknown option: $arg"
      usage
      return 1
      ;;
    esac
  done

  # machine checks
  is_version_valid
  select_install_directory
  create_install_directory
  is_directory_writable
  is_directory_in_path
  is_curl_installed
  is_os_supported
  is_arch_supported

  # install logic
  if [ -n "$VERSION" ]; then
    # Check if the specified version is already installed
    if is_installed "$VERSION"; then
      link_dx_alias
      echo "◈ already installed (${VERSION}:$(directory)/$(binary_name))"
      print_next_run

      return 0
    else
      install_dotenvx "$VERSION"
    fi
  else
    if is_installed; then
      link_dx_alias
      echo "◈ already installed (${VERSION}:$(directory)/$(binary_name))"
      print_next_run

      return 0
    else
      install_dotenvx
    fi
  fi
}

if ! is_test_mode; then
  run "$@"
  exit $?
fi

# "thanks for using dotenvx!" - mot
