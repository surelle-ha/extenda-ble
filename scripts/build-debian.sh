#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
pnpm ui:build
cargo build --release --locked -p extenda-cli
(cd apps/tauri && pnpm exec tauri build --bundles deb)
mkdir -p dist/v3/debian
cp target/release/bundle/deb/extenda_0.3.0_amd64.deb dist/v3/debian/
cp target/release/extenda-cli dist/v3/debian/
