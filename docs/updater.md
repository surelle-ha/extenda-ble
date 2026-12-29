# Desktop updates

The desktop app checks for a newer stable release at startup, every six hours,
and when the network comes back online. Settings → Application updates also has
a **Check for updates** button. A banner on the Devices page announces a new
version. Downloads and installation start only after **Install and restart**.

The download is verified with Tauri's signing key before active BLE sessions are
stopped. The app then installs the update and restarts. Download errors leave
existing sessions running and can be retried. After restarting, configured roles
resume only if the existing auto-start setting is enabled.

## Installation types

- Windows x64: install the `*-setup.exe` release asset. The NSIS installer supports
  subsequent in-app updates. A portable ZIP displays instructions to install the
  setup package instead; it does not update an unrelated installed copy.
- Linux x86_64: use the `.AppImage` release asset for in-app updates. Keep it in a
  directory writable by your user and make it executable with `chmod +x`.
  BlueZ and the normal Bluetooth permissions are still required.
- Debian and Arch packages: update with the package manager. The app does not
  overwrite package-managed binaries with an AppImage.
- Browser previews and debug builds do not check for updates.

Older builds without this updater require one manual installation of an
updater-enabled release before they can receive future in-app updates. GUI
updates do not update the separately downloaded CLI.

## Signing key

The public key is committed in `apps/tauri/tauri.conf.json`. The matching private
key generated during updater setup is stored locally at
`.updater/extenda-ble.key`. The entire `.updater/` directory is ignored by Git.
Back up this file securely outside the checkout; keep using the same key for
every release. Replacing the public key prevents existing installations from
trusting the new release.

The GitHub repository needs the `TAURI_SIGNING_PRIVATE_KEY` Actions secret, whose
value is the **contents** of that private key. This generated key has no password;
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` may remain unset. If using a password-protected
key, store its password in that additional secret.

To configure the secret from PowerShell while signed in with GitHub CLI:

```powershell
Get-Content -Raw .updater/extenda-ble.key |
  gh secret set TAURI_SIGNING_PRIVATE_KEY --repo surelle-ha/extenda-ble
```

Do not regenerate the key on a new checkout. Retrieve the backed-up original
instead. GitHub does not allow reading the private key back from an Actions secret.
This updater signature is separate from Windows Authenticode code signing.

## Publishing a new version

1. Set the same higher SemVer in `[workspace.package].version` in `Cargo.toml`
   and `version` in `apps/tauri/tauri.conf.json`; update `Cargo.lock` and the Arch
   `pkgver` as part of the version bump.
2. Commit the changes and push a matching `vVERSION` tag, for example `v0.5.0`.
3. The **Signed desktop release** workflow builds signed Windows NSIS and Linux
   AppImage artifacts, plus the existing Debian, portable Windows and CLI
   downloads, into a draft GitHub release.
4. After both builds succeed, the workflow validates `latest.json` for both
   supported update platforms and publishes the release. A failed build leaves
   the draft unpublished, so installed apps keep using the previous stable feed.

The app reads
`https://github.com/surelle-ha/extenda-ble/releases/latest/download/latest.json`.
The action generates the manifest with the new version, release notes, download
URLs and the actual signature contents. Merely uploading an EXE or pushing a
commit does not make an update available. Update checks require network access
to GitHub and its release asset hosts. Until the first updater-enabled release is
published, a missing feed is reported as a check error in Settings.

## Local builds and verification

Normal `pnpm app:build` and existing packaging scripts do not require a signing
key. Signed bundles opt into `apps/tauri/tauri.release.conf.json`:

```powershell
pnpm ui:build
$env:TAURI_SIGNING_PRIVATE_KEY = (Resolve-Path .updater/extenda-ble.key).Path
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
Push-Location apps/tauri
try {
  pnpm exec tauri build --config tauri.release.conf.json --bundles nsis -- --locked
} finally { Pop-Location }
```

On Linux use `--bundles appimage,deb` with the same release configuration and
export the signing key environment variable. The installer/AppImage and matching
`.sig` are emitted under `target/release/bundle/`.

Run `pnpm ui:test`, `pnpm ui:check`, `pnpm ui:build`, and
`cargo clippy -p extenda-app --all-targets --locked -- -D warnings` for local checks.
For an end-to-end release test, install an updater-enabled version, publish a
higher signed version, check in Settings, install, and verify the displayed
version after restart. Also test an offline check and an interrupted download.
Linux packaging and real upgrade installation require their respective systems.

Implementation follows the [Tauri updater plugin](https://v2.tauri.app/plugin/updater/)
and [Tauri GitHub Action](https://github.com/tauri-apps/tauri-action/tree/v1).
