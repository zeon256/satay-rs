#!/usr/bin/env bash
# Generates TypeScript clients for every workspace fixture into ./generated so
# `pnpm run typecheck` and `pnpm run lint` check the emitted code itself.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$here/../.." && pwd)"
out="$here/generated"

cargo build --quiet --manifest-path "$repo_root/Cargo.toml" -p satay-cli
satay="$repo_root/target/debug/satay"

rm -rf "$out"
mkdir -p "$out"

specs=("$repo_root"/tests/fixtures/*.yaml "$repo_root/examples/openapi.yaml")
for spec in "${specs[@]}"; do
  name="$(basename "${spec%.*}")"
  "$satay" generate typescript --input "$spec" --output "$out/$name"
  "$satay" generate typescript --input "$spec" --output "$out/$name-split" --split
done
