#!/bin/bash
# Publie la version écrite dans src-tauri/tauri.conf.json.
# À lancer sur le Mac qui garde la clé (~/.tauri/vox.key) et le certificat « Vox » (trousseau).
set -euo pipefail
cd "$(dirname "$0")/.."
stop() { echo "$1" >&2; exit 1; }

version=$(jq -r .version src-tauri/tauri.conf.json)
tag=v$version
url=https://github.com/maxencepzt/vox/releases/download/$tag

git fetch -q --tags origin main
[ -z "$(git status --porcelain)" ] || stop "Il reste des changements non enregistrés."
[ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] || stop "Place-toi sur main, à jour."
! git rev-parse -q --verify "refs/tags/$tag" >/dev/null || stop "$tag existe déjà : augmente la version dans src-tauri/tauri.conf.json."

# macOS d'abord : s'il échoue, rien n'est encore visible sur GitHub.
pnpm install --frozen-lockfile
rm -rf src-tauri/target/release/bundle
APPLE_SIGNING_IDENTITY=Vox TAURI_SIGNING_PRIVATE_KEY=$HOME/.tauri/vox.key TAURI_SIGNING_PRIVATE_KEY_PASSWORD='' \
  pnpm tauri build --bundles app,dmg --config '{"bundle":{"createUpdaterArtifacts":true}}'

files=$(mktemp -d)
trap 'rm -rf "$files"' EXIT
cp src-tauri/target/release/bundle/macos/Vox.app.tar.gz{,.sig} src-tauri/target/release/bundle/dmg/*.dmg "$files"

trap 'echo "Publication interrompue, rien n’est proposé. Pour recommencer : gh release delete $tag --cleanup-tag --yes" >&2' ERR
# Le brouillon reçoit aussi les fichiers de package.yml, que le tag déclenche.
gh release create "$tag" --draft --target main --title "Vox $version" --generate-notes "$files"/*
start=$(date -u +%Y-%m-%dT%H:%M:%SZ)
git tag "$tag"
git push -q origin "$tag"
echo "Windows et Linux se construisent sur GitHub, compte une demi-heure."
until run=$(gh run list --workflow package.yml --branch "$tag" --created ">=$start" --limit 1 --json databaseId -q '.[0].databaseId // empty') && [ -n "$run" ]; do sleep 5; done
gh run watch "$run" --exit-status --interval 30 >/dev/null

gh release download "$tag" --pattern '*.sig' --dir "$files" --clobber
{
  for entry in darwin-aarch64:.app.tar.gz windows-x86_64:-setup.exe linux-x86_64:.AppImage linux-x86_64-deb:.deb; do
    signature=$(ls "$files"/*"${entry#*:}.sig")
    name=$(basename "$signature" .sig)
    jq -n --arg target "${entry%%:*}" --rawfile signature "$signature" --arg url "$url/$name" \
      '{($target): {signature: $signature, url: $url}}'
  done
} | jq -s --arg version "$version" '{version: $version, platforms: add}' >"$files/latest.json"
gh release upload "$tag" "$files/latest.json"
# À partir d'ici, chaque Vox installé propose la mise à jour.
gh release edit "$tag" --draft=false --latest
