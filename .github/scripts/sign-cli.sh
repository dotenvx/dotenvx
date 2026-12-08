#!/usr/bin/env bash
# Sign the core CLI archives of release v<CLI_VERSION> with Sigstore (keyless)
# and publish <archive>.sigstore.json next to each archive on the GitHub
# release and on R2 (served at install.dotenvx.com/install/releases/download/).
#
# Before signing, every archive must match its .sha256 and be byte-identical on
# GitHub and install.dotenvx.com, so one signature covers both downloads.
# Re-runs keep bundles that already verify, so published files never change.
set -euo pipefail
: "${CLI_VERSION:?Missing CLI_VERSION}"
: "${GH_TOKEN:?Missing GH_TOKEN}"
: "${CLOUDFLARE_R2_ACCESS_KEY_ID:?Missing CLOUDFLARE_R2_ACCESS_KEY_ID}"
: "${CLOUDFLARE_R2_SECRET_ACCESS_KEY:?Missing CLOUDFLARE_R2_SECRET_ACCESS_KEY}"
: "${CLOUDFLARE_R2_BUCKET:?Missing CLOUDFLARE_R2_BUCKET}"
: "${CLOUDFLARE_R2_ENDPOINT:?Missing CLOUDFLARE_R2_ENDPOINT}"

version="${CLI_VERSION#v}"
if [[ ! "$version" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-rc(0|[1-9][0-9]*))?$ ]]; then
  printf 'Expected a CLI version such as 3.0.0 or 3.0.0-rc9, got %s\n' "$CLI_VERSION" >&2
  exit 1
fi

repository="${GITHUB_REPOSITORY:-dotenvx/dotenvx}"
tag="v$version"
identity="https://github.com/dotenvx/dotenvx/.github/workflows/sign-cli.yml@refs/heads/main"
issuer="https://token.actions.githubusercontent.com"
mirror="https://install.dotenvx.com/install/releases/download/$tag"
expected=12

export AWS_ACCESS_KEY_ID="$CLOUDFLARE_R2_ACCESS_KEY_ID"
export AWS_SECRET_ACCESS_KEY="$CLOUDFLARE_R2_SECRET_ACCESS_KEY"
export AWS_DEFAULT_REGION=auto
export AWS_REQUEST_CHECKSUM_CALCULATION=when_required
if ! command -v aws >/dev/null 2>&1; then
  python3 -m pip install --quiet awscli
fi

verify() {
  cosign verify-blob --bundle "$1.sigstore.json" \
    --certificate-identity "$identity" --certificate-oidc-issuer "$issuer" "$1" >/dev/null
}

workspace=$(mktemp -d)
trap 'rm -rf "$workspace"' EXIT
cd "$workspace"

gh release view "$tag" --repo "$repository" --json assets --jq '.assets[].name' > assets
gh release download "$tag" --repo "$repository" \
  --pattern "dotenvx-$version-*.tar.gz" --pattern "dotenvx-$version-*.zip" \
  --pattern "dotenvx-$version-*.sha256" --pattern "*.sigstore.json"
rm -f ./*-armor*

shopt -s nullglob
archives=(dotenvx-"$version"-*.tar.gz dotenvx-"$version"-*.zip)
if [[ "${#archives[@]}" -ne "$expected" ]]; then
  printf 'Expected %s core archives on %s, found %s\n' "$expected" "$tag" "${#archives[@]}" >&2
  exit 1
fi

for archive in "${archives[@]}"; do
  sha256sum -c "$archive.sha256" >/dev/null
  curl -fsS --retry 3 -o "mirror-$archive" "$mirror/$archive"
  cmp "$archive" "mirror-$archive" || { printf '%s differs between GitHub and install.dotenvx.com\n' "$archive" >&2; exit 1; }

  bundle="$archive.sigstore.json"
  plain="${archive/-$version-/-}"
  if [[ -f "$bundle" ]] && verify "$archive"; then
    printf 'Already signed: %s\n' "$archive"
  else
    rm -f "$bundle"
    cosign sign-blob --yes --bundle "$bundle" "$archive" >/dev/null
    verify "$archive"
    printf 'Signed: %s\n' "$archive"
  fi
  # The unversioned release asset is a byte-identical copy, so the bundle applies to it too.
  cmp -s "$bundle" "$plain.sigstore.json" 2>/dev/null || cp "$bundle" "$plain.sigstore.json"

  for name in "$bundle" "$plain.sigstore.json"; do
    if grep -Fxq "$name" assets; then
      gh release download "$tag" --repo "$repository" --pattern "$name" --output "existing-$name" --clobber
      cmp -s "$name" "existing-$name" || gh release upload "$tag" "$name" --repo "$repository" --clobber
    else
      gh release upload "$tag" "$name" --repo "$repository"
    fi
  done

  aws s3 cp "$bundle" "s3://$CLOUDFLARE_R2_BUCKET/forge/dotenvx-cli/builds/$version/$bundle" \
    --endpoint-url "$CLOUDFLARE_R2_ENDPOINT" \
    --content-type application/json --only-show-errors
done

curl -fsS --retry 3 -o mirror-check.sigstore.json "$mirror/${archives[0]}.sigstore.json"
cmp "${archives[0]}.sigstore.json" mirror-check.sigstore.json

{
  printf 'Signed %s core archives of `%s` with Sigstore.\n\n' "$expected" "$tag"
  printf '```sh\ncosign verify-blob --bundle %s.sigstore.json \\\n  --certificate-identity %s \\\n  --certificate-oidc-issuer %s \\\n  %s\n```\n' \
    "${archives[0]}" "$identity" "$issuer" "${archives[0]}"
} >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
