<script setup lang="ts">
import type { Extenda } from '~/composables/useExtenda'
const props = defineProps<{ app: Extenda }>()
const s = props.app.s
</script>
<template>
  <section aria-labelledby="devices-title">
    <AnimatedContent :distance="8" :duration="0.35" trigger="mount"
      ><div class="page-heading">
        <div>
          <p class="eyebrow">YOUR BLUETOOTH NETWORK</p>
          <h1 id="devices-title">
            Devices<span class="title-count">{{ app.visible.length }}</span>
          </h1>
          <p class="muted">
            Select a remote peripheral to stream it through this PC’s Bluetooth
            radio.
          </p>
        </div>
        <span class="mode-tag">{{
          s.mode === 'both'
            ? 'Two way'
            : s.mode === 'share'
              ? 'Sharing'
              : 'Receiving'
        }}</span>
      </div>
    </AnimatedContent>
    <div class="connection-line">
      <AppIcon name="link" />
      <div>
        <strong>{{
          s.source === 'remote'
            ? s.receiving
              ? s.endpoint
              : 'No remote PC connected'
            : s.hosting
              ? `Sharing on ${s.bind}`
              : 'Local sharing is stopped'
        }}</strong><span>{{
          s.source === 'remote' ? s.status : s.localStatus
        }}</span>
      </div>
      <button class="text-button" @click="app.navigate('settings')">
        Configure <AppIcon name="arrow" :size="16" />
      </button>
    </div>
    <div class="list-toolbar">
      <div class="segments" aria-label="Device source">
        <button
          :class="{ selected: s.source === 'remote' }"
          :aria-pressed="s.source === 'remote'"
          @click="s.source = 'remote'"
        >
          Remote</button
        ><button
          :class="{ selected: s.source === 'local' }"
          :aria-pressed="s.source === 'local'"
          @click="s.source = 'local'"
        >
          This PC
        </button>
      </div>
      <label class="search-field"
        ><AppIcon name="search" :size="18" /><input
          v-model="s.search"
          aria-label="Search peripherals"
          placeholder="Search devices"
      /></label>
    </div>
    <div class="device-list">
      <div class="list-labels"><span>PERIPHERAL</span><span>SIGNAL</span></div>
      <button
        v-for="device in app.visible"
        :key="device.id"
        class="device-row"
        @click="app.select(device)"
      >
        <span class="device-symbol"><AppIcon name="bluetooth" /></span
        ><span class="device-name"
          ><strong>{{ device.name || 'Unnamed peripheral' }}</strong
          ><small>{{ device.id }}</small
          ><span v-if="s.bridgeDevice === device.id" class="bridge-tag">{{
            s.bridgeStatus.startsWith('Advertising')
              ? 'Advertising locally'
              : 'Bridge reconnecting'
          }}</span></span
        ><span class="signal"
          ><span>{{ device.rssi ?? '—' }}</span
          ><small>dBm</small></span
        ><AppIcon name="arrow" :size="18" />
      </button>
      <div v-if="!app.visible.length" class="empty-state">
        <span class="empty-radio"><AppIcon name="radio" :size="44" /></span>
        <h2>
          {{
            s.search
              ? 'No matching peripherals'
              : s.source === 'remote'
                ? s.receiving
                  ? 'Listening to the remote radio'
                  : 'Connect a remote radio'
                : s.hosting
                  ? 'Listening nearby'
                  : 'Share this PC’s radio'
          }}
        </h2>
        <p>
          {{
            s.search
              ? 'Try another name or device identifier.'
              : s.source === 'remote'
                ? 'Connect to another Extenda PC, then choose the device you want to advertise locally.'
                : 'Enable sharing in Settings to stream BLE advertisements to another PC.'
          }}
        </p>
        <button
          v-if="!s.search && !(s.source === 'remote' ? s.receiving : s.hosting)"
          class="secondary"
          @click="app.navigate('settings')"
        >
          Set up connection <AppIcon name="arrow" :size="16" />
        </button>
      </div>
    </div>
    <p class="footnote">
      Only current advertisements are listed. A device expires after 30 seconds
      without a signal.
    </p>
  </section>
</template>
