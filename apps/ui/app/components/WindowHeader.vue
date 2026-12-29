<script setup lang="ts">
import { isTauri } from '@tauri-apps/api/core'
import { getVersion } from '@tauri-apps/api/app'
import { getCurrentWindow } from '@tauri-apps/api/window'
import type { Extenda } from '~/composables/useExtenda'
const props = defineProps<{ app: Extenda }>()
const maximized = ref(false)
const version = ref('desktop')
let unlisten: (() => void) | undefined
onMounted(async () => {
  if (!isTauri()) return
  version.value = await getVersion()
  const window = getCurrentWindow()
  maximized.value = await window.isMaximized()
  unlisten = await window.onResized(async () => {
    maximized.value = await window.isMaximized()
  })
})
onUnmounted(() => unlisten?.())
async function action(kind: 'minimize' | 'maximize' | 'close') {
  if (!isTauri()) return
  try {
    const window = getCurrentWindow()
    if (kind === 'minimize') await window.minimize()
    else if (kind === 'maximize') await window.toggleMaximize()
    else await window.close()
  } catch (error) {
    props.app.s.error = String(error)
  }
}
async function drag(event: MouseEvent) {
  if (
    !isTauri() ||
    event.button !== 0 ||
    (event.target as Element).closest('button')
  )
    return
  try {
    if (event.detail === 2) await action('maximize')
    else await getCurrentWindow().startDragging()
  } catch (error) {
    props.app.s.error = String(error)
  }
}
</script>
<template>
  <header class="app-header">
    <div class="window-titlebar" @mousedown="drag">
      <div class="window-caption">
        <button
          v-if="app.s.page === 'device'"
          class="header-back"
          aria-label="Back to devices"
          @click="app.navigate('devices')"
        >
          <AppIcon name="back" :size="19" />
        </button>
        <span v-else class="brand-symbol"
          ><AppIcon name="link" :size="18"
        /></span>
        <span class="brand">extenda<span class="brand-dot">-</span>ble</span>
      </div>
      <div class="window-controls" aria-label="Window controls">
        <button
          aria-label="Minimize window"
          title="Minimize"
          @click="action('minimize')"
        >
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10" /></svg>
        </button>
        <button
          :aria-label="maximized ? 'Restore window' : 'Maximize window'"
          :title="maximized ? 'Restore' : 'Maximize'"
          @click="action('maximize')"
        >
          <svg viewBox="0 0 16 16" aria-hidden="true">
            <path v-if="maximized" d="M5 3h8v8M3 5h8v8H3z" />
            <path v-else d="M3 3h10v10H3z" />
          </svg>
        </button>
        <button
          class="window-close"
          aria-label="Close window"
          title="Close"
          @click="action('close')"
        >
          <svg viewBox="0 0 16 16" aria-hidden="true">
            <path d="m4 4 8 8m0-8-8 8" />
          </svg>
        </button>
      </div>
    </div>
    <div class="header-state">
      <span
        class="status-dot"
        :class="{
          live:
            app.s.status === 'Live' ||
            ['scanning', 'demo'].includes(app.s.localStatus),
        }"
      />
      <span>{{
        app.s.status === 'Live'
          ? app.s.remoteIsDemo
            ? 'Diagnostic source connected'
            : 'Remote connected'
          : app.s.hosting
            ? app.s.localStatus === 'Recovering'
              ? 'Sharing is recovering'
              : 'Sharing local radio'
            : 'Ready to connect'
      }}</span>
      <span class="version">{{
        version === 'desktop' ? version : `v${version}`
      }}</span>
    </div>
  </header>
</template>
<style scoped>
.app-header {
  position: sticky;
  top: 0;
  z-index: 40;
  padding: 0 14px 0 20px;
  background: #0b0e10f7;
  border-bottom: 1px solid var(--line);
  backdrop-filter: blur(18px);
}
.window-titlebar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: 47px;
  gap: 12px;
  user-select: none;
}
.window-caption {
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
  flex: 1;
  height: 100%;
  cursor: default;
}
.brand {
  font-size: 20px;
  font-weight: 620;
  letter-spacing: -0.9px;
  white-space: nowrap;
}
.brand-dot {
  color: var(--accent);
}
.brand-symbol {
  display: grid;
  place-items: center;
  flex-shrink: 0;
  width: 27px;
  height: 27px;
  border: 1px solid #3d5445;
  border-radius: 8px;
  color: var(--accent);
}
.header-state {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 3px 2px 13px;
  font-size: 10px;
  color: #a8bbb0;
  user-select: none;
}
.version {
  margin-left: auto;
  padding: 2px 5px;
  border: 1px solid #293a30;
  border-radius: 4px;
  font:
    9px ui-monospace,
    monospace;
  color: #7f9b8a;
}
.window-controls {
  display: flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
}
.window-controls button {
  display: grid;
  place-items: center;
  width: 30px;
  height: 30px;
  min-height: 30px;
  padding: 0;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: #9bb0a3;
}
.window-controls button:hover {
  background: #243128;
  color: #e0f4e6;
}
.window-controls .window-close:hover {
  background: #793e3a;
  color: #fff;
}
.window-controls svg {
  width: 13px;
  height: 13px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.2;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.header-back {
  display: grid;
  place-items: center;
  width: 28px;
  height: 30px;
  min-height: 30px;
  padding: 0;
  border: 1px solid #344a3c;
  border-radius: 8px;
  background: #1a2920;
  color: var(--accent);
}
</style>
