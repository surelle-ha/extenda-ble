<script setup lang="ts">
import type { Extenda } from '~/composables/useExtenda'
defineProps<{ app: Extenda }>()
</script>
<template>
  <nav class="floating-nav" aria-label="Main navigation">
    <button
      class="nav-item"
      :class="{ current: app.s.page !== 'settings' }"
      :aria-current="app.s.page !== 'settings' ? 'page' : undefined"
      @click="app.navigate('devices')"
    >
      <AppIcon name="devices" /><span>Devices</span>
    </button>
    <button
      class="connect-orb"
      :class="{ connected: app.active, working: app.s.busy }"
      :disabled="app.s.busy"
      :aria-label="
        app.active
          ? 'Stop active connections'
          : 'Connect using configured direction'
      "
      :aria-pressed="app.active"
      @click="app.toggle"
    >
      <AppIcon :name="app.active ? 'stop' : 'power'" :size="27" />
    </button>
    <button
      class="nav-item"
      :class="{ current: app.s.page === 'settings' }"
      :aria-current="app.s.page === 'settings' ? 'page' : undefined"
      @click="app.navigate('settings')"
    >
      <AppIcon name="settings" /><span>Settings</span>
    </button>
  </nav>
</template>
