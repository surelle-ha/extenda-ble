<script setup lang="ts">
const app = useExtenda()
const s = app.s
useIdleScrollbars()
</script>
<template>
  <div class="app-shell">
    <WindowHeader :app="app" />
    <main id="main-content">
      <div v-if="s.insecure" class="warning security-banner" role="alert">
        <AppIcon name="warning" />
        <p>
          <strong>Insecure mode</strong> · No application encryption or Client
          authentication.
        </p>
      </div>
      <div v-if="s.notice" class="notice" role="status">
        {{ s.notice
        }}<button aria-label="Dismiss notice" @click="s.notice = ''">×</button>
      </div>
      <div
        v-if="s.error || s.streamError || s.hostError"
        class="error"
        role="alert"
      >
        <p v-if="s.error">{{ s.error }}</p>
        <p v-if="s.streamError">{{ s.streamError }}</p>
        <p v-if="s.hostError">{{ s.hostError }}</p>
      </div>
      <div v-if="s.bridgeDevice" class="bridge-status" aria-live="polite">
        <AppIcon name="radio" />
        <div>
          <strong>{{
            s.bridgeStatus.startsWith('Advertising')
              ? 'BLE bridge is live'
              : 'BLE bridge'
          }}</strong>
          <p>{{ s.bridgeStatus }}</p>
        </div>
        <button class="text-button" @click="app.stopBridge">Stop</button>
      </div>
      <PageMotion
        ><SettingsPage
          v-if="s.page === 'settings'"
          key="settings"
          :app="app" /><DeviceDetailPage
          v-else-if="s.page === 'device'"
          key="device"
          :app="app" /><DeviceListPage v-else key="devices" :app="app"
      /></PageMotion>
      <footer>
        <span>LOCAL RADIO · REMOTE REACH</span
        ><span>{{ s.insecure ? 'HTTP · UNAUTHENTICATED' : 'MUTUAL TLS' }}</span>
      </footer>
    </main>
    <FloatingNav :app="app" />
  </div>
</template>
