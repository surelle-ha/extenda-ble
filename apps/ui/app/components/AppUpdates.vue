<script setup lang="ts">
import type { AppUpdater } from '~/utils/appUpdater'
defineProps<{ updater: AppUpdater; blocked: boolean }>()
</script>

<template>
  <section id="app-updates" class="settings-section app-updates" aria-labelledby="updates-title">
    <h2 id="updates-title">Application updates</h2>
    <p class="muted">{{ updater.s.version ? `Installed version ${updater.s.version}` : 'Desktop application' }}</p>
    <p v-if="!updater.s.supported" class="footnote">{{ updater.s.reason }}</p>
    <template v-else>
      <p class="footnote">Checks automatically on startup and every six hours. You choose when to install.</p>
      <div role="status" aria-live="polite">
        <p v-if="updater.s.status === 'checking'">Checking for updates…</p>
        <p v-else-if="updater.s.status === 'up-to-date'">You’re up to date.</p>
        <p v-else-if="updater.s.status === 'downloading'">
          Downloading {{ updater.s.availableVersion }}{{ updater.progress === undefined ? '…' : ` · ${updater.progress}%` }}
        </p>
        <p v-else-if="updater.s.status === 'installing'">Installing update… The app will restart.</p>
        <p v-else-if="updater.s.status === 'ready'">Update installed. Restart to use the new version.</p>
        <p v-else-if="updater.s.availableVersion">Version {{ updater.s.availableVersion }} is available.</p>
      </div>
      <progress
        v-if="updater.s.status === 'downloading'"
        :value="updater.progress"
        max="100"
        aria-label="Update download progress"
      />
      <details v-if="updater.s.notes && updater.s.status !== 'ready'" class="update-notes">
        <summary>Release notes</summary>
        <p>{{ updater.s.notes }}</p>
      </details>
      <p v-if="updater.s.availableVersion && !updater.installing" class="footnote">
        Installing stops active BLE sessions and restarts the app.
      </p>
      <div class="update-actions">
        <button
          v-if="updater.s.status === 'ready'"
          class="primary"
          @click="updater.restart"
        >Restart now</button>
        <button
          v-else-if="updater.s.availableVersion"
          class="primary"
          :disabled="updater.busy || blocked"
          @click="updater.install"
        >Install and restart</button>
        <button
          v-if="!updater.installing"
          class="secondary"
          :disabled="updater.busy"
          @click="updater.checkForUpdates"
        >{{ updater.s.status === 'checking' ? 'Checking…' : 'Check for updates' }}</button>
      </div>
      <p v-if="updater.s.lastChecked" class="footnote">
        Last checked {{ new Date(updater.s.lastChecked).toLocaleString() }}
      </p>
    </template>
    <p v-if="updater.s.error" class="update-error" role="alert">{{ updater.s.error }}</p>
  </section>
</template>

<style scoped>
.app-updates > * + * { margin-top: 12px; }
.update-actions { display: flex; flex-wrap: wrap; gap: 10px; }
progress { width: 100%; height: 6px; accent-color: var(--accent); }
.update-notes summary { cursor: pointer; color: var(--muted); }
.update-notes p { white-space: pre-wrap; overflow-wrap: anywhere; max-height: 220px; overflow-y: auto; font-size: 12px; margin-top: 10px; }
.update-error { color: #f0aaa2; overflow-wrap: anywhere; font-size: 12px; }
</style>
