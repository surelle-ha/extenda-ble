#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
pnpm ui:build
cargo build --release --locked -p extenda-server -p extenda-client
mkdir -p dist/v2/debian
for role in server client; do
  if [ "$role" = server ]; then
    (cd apps/tauri && pnpm exec tauri build --bundles deb --features server --config server.conf.json)
  else
    (cd apps/tauri && pnpm exec tauri build --bundles deb)
  fi
done
cp target/release/bundle/deb/*.deb dist/v2/debian/
cp target/release/extenda-server target/release/extenda-client dist/v2/debian/
