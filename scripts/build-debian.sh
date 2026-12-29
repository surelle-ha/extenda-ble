#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
pnpm ui:build
cargo build --release --locked -p extenda-cli
(cd apps/tauri && pnpm exec tauri build --bundles deb)
mkdir -p dist/v3/debian
bundle=$(node -p "const c=JSON.parse(require('fs').readFileSync('apps/tauri/tauri.conf.json','utf8')); c.productName+'_'+c.version+'_amd64.deb'")
cp "target/release/bundle/deb/${bundle}" dist/v3/debian/
cp target/release/extenda-ble-cli dist/v3/debian/
