<script setup lang="ts">
import type { Extenda } from '~/composables/useExtenda'
const props = defineProps<{ app: Extenda }>()
const s = props.app.s
const characteristics = computed(
  () =>
    s.services.find((service) => service.uuid === s.service)?.characteristics ||
    [],
)
</script>
<template>
  <section v-if="s.selected" aria-labelledby="device-title">
    <button class="back-button" @click="app.navigate('devices')">
      <AppIcon name="back" :size="17" />All devices
    </button>
    <div class="page-heading">
      <div>
        <p class="eyebrow">
          {{ s.source === 'remote' ? 'REMOTE PERIPHERAL' : 'LOCAL PERIPHERAL' }}
        </p>
        <h1 id="device-title">{{ s.selected.name || 'Unnamed peripheral' }}</h1>
        <p class="mono muted">{{ s.selected.id }}</p>
      </div>
      <span class="signal large"
        >{{ s.selected.rssi ?? '—' }} <small>dBm</small></span
      >
    </div>
    <template v-if="s.source === 'remote'">
      <div class="bridge-panel">
        <span class="large-icon"><AppIcon name="radio" :size="30" /></span>
        <div>
          <h2>Stream out through this PC</h2>
          <p>
            Nearby phones connect to this PC’s BLE radio. Reads, writes and
            notifications travel to the remote peripheral.
          </p>
          <p class="footnote">
            Advertises this PC’s identity and supported GATT services. Original
            MAC address, manufacturer identity, reserved services and pairing
            are not cloned.
          </p>
        </div>
        <button
          v-if="s.bridgeDevice === s.selected.id"
          class="secondary"
          @click="app.stopBridge"
        >
          Stop bridge</button
        ><button
          v-else
          class="primary"
          :disabled="!s.bridgeSupported || s.operating || s.status !== 'Live'"
          @click="app.bridge"
        >
          {{ s.operating ? 'Working…' : 'Start BLE bridge'
          }}<AppIcon name="radio" :size="18" />
        </button>
      </div>
      <p v-if="!s.bridgeSupported" class="callout">
        This platform or adapter does not support local BLE advertising. Windows
        with peripheral role support is required.
      </p>
      <div class="section-title">
        <h2>Inspect GATT services</h2>
        <button
          class="secondary"
          :disabled="!app.canOperate"
          @click="app.operate('connect')"
        >
          {{ s.operating ? 'Working…' : 'Discover services' }}
        </button>
      </div>
      <p v-if="s.bridgeDevice" class="muted">
        The bridge owns the remote connection. Stop it before using the manual
        inspector.
      </p>
      <p v-else class="muted">
        Manual actions each connect, execute once, and disconnect. Use the
        bridge for a continuous session.
      </p>
      <div v-if="s.services.length" class="panel inspector">
        <label
          >Service<select v-model="s.service" @change="s.characteristic = ''">
            <option disabled value="">Choose a service</option>
            <option
              v-for="service in s.services"
              :key="service.uuid"
              :value="service.uuid"
            >
              {{ service.uuid }}
            </option>
          </select></label
        >
        <label
          >Characteristic<select v-model="s.characteristic">
            <option disabled value="">Choose a characteristic</option>
            <option
              v-for="characteristic in characteristics"
              :key="characteristic.uuid"
              :value="characteristic.uuid"
            >
              {{ characteristic.uuid }} · {{ characteristic.properties }}
            </option>
          </select></label
        >
        <label
          >Write value · hexadecimal<input
            v-model="s.hex"
            placeholder="01 02 → enter as 0102"
            autocomplete="off"
            spellcheck="false"
        /></label>
        <div class="actions">
          <button
            :disabled="!app.canOperate || !s.characteristic"
            @click="app.operate('read')"
          >
            Read</button
          ><button
            :disabled="!app.canOperate || !s.characteristic"
            @click="app.operate('observe')"
          >
            Observe 10 seconds</button
          ><button
            :disabled="!app.canOperate || !s.characteristic"
            @click="s.confirmWrite = true"
          >
            Write…
          </button>
        </div>
        <div
          v-if="s.confirmWrite"
          class="callout"
          role="alertdialog"
          aria-label="Confirm GATT write"
        >
          <p>
            Send <code>{{ s.hex || '(empty)' }}</code> once? If interrupted, the
            outcome may be unknown.
          </p>
          <div class="actions">
            <button class="primary" @click="app.operate('write')">
              Send once</button
            ><button @click="s.confirmWrite = false">Cancel</button>
          </div>
        </div>
      </div>
      <pre v-if="s.output" aria-label="GATT result">{{ s.output }}</pre>
    </template>
    <details class="panel advertisement">
      <summary>Advertisement details</summary>
      <pre>{{ JSON.stringify(s.selected, null, 2) }}</pre>
    </details>
  </section>
</template>
