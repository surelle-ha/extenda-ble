<script setup lang="ts">
import type { Extenda } from '~/composables/useExtenda'
import type { AppUpdater } from '~/utils/appUpdater'
const props = defineProps<{ app: Extenda; updater: AppUpdater }>()
const s = props.app.s
const modes = [
  {
    id: 'receive' as const,
    title: 'Receive',
    detail: 'Remote BLE → this radio',
  },
  { id: 'share' as const, title: 'Share', detail: 'This radio → another PC' },
  {
    id: 'both' as const,
    title: 'Both directions',
    detail: 'Share and receive together',
  },
]
const files = [
  { id: 'ca' as const, label: 'Trusted CA', hint: 'ca.pem' },
  {
    id: 'certificate' as const,
    label: 'Client certificate',
    hint: 'client.pem',
  },
  { id: 'key' as const, label: 'Client private key', hint: 'client.key' },
]
</script>
<template>
  <section aria-labelledby="settings-title">
    <div class="page-heading">
      <div>
        <p class="eyebrow">ONE APP. BOTH ENDS.</p>
        <h1 id="settings-title">Connection settings</h1>
        <p class="muted">
          Choose what this PC shares and where its remote devices come from.
        </p>
      </div>
    </div>
    <div class="settings-section" :inert="updater.installing || undefined">
      <h2>Stream direction</h2>
      <div class="mode-options">
        <button
          v-for="mode in modes"
          :key="mode.id"
          :class="{ chosen: s.mode === mode.id }"
          :disabled="app.active"
          :aria-pressed="s.mode === mode.id"
          @click="s.mode = mode.id"
        >
          <AppIcon
            :name="
              mode.id === 'share'
                ? 'upload'
                : mode.id === 'both'
                  ? 'link'
                  : 'radio'
            "
          /><strong>{{ mode.title }}</strong
          ><span>{{ mode.detail }}</span>
        </button>
      </div>
    </div>
    <div class="settings-section" :inert="updater.installing || undefined">
      <div class="section-title">
        <div>
          <h2>Connection security</h2>
          <p class="muted">
            Mutual TLS verifies both PCs and encrypts network traffic.
          </p>
        </div>
        <AppIcon :name="s.insecure ? 'warning' : 'shield'" :size="26" />
      </div>
      <label class="switch-row"
        ><input
          type="checkbox"
          :checked="s.insecure"
          :disabled="app.active"
          @change="app.setInsecure(($event.target as HTMLInputElement).checked)"
        /><span
          ><strong>Use without keys · insecure HTTP</strong
          ><small>Both PCs must explicitly enable this mode.</small></span
        ></label
      >
      <div v-if="s.insecure" class="warning" role="alert">
        <AppIcon name="warning" />
        <p>
          No application encryption or Client authentication. Anyone who can
          reach the listener can control shared BLE devices. Restrict network
          access to your other PC.
        </p>
      </div>
    </div>
    <div
      class="settings-columns"
      :class="{ 'single-column': s.mode !== 'both' }"
    >
      <section v-if="app.receiving" class="panel setup-panel">
        <div class="section-title">
          <h2><AppIcon name="radio" /> Receive from a PC</h2>
          <span class="small-status" :class="{ live: s.status === 'Live' }">{{
            s.receiving
              ? s.status === 'Live'
                ? 'Live'
                : 'Connecting'
              : 'Stopped'
          }}</span>
        </div>
        <label
          >Remote PC address<input
            v-model="s.endpoint"
            :disabled="s.receiving"
            type="url"
            :placeholder="
              s.insecure
                ? 'http://192.168.1.10:7443'
                : 'https://192.168.1.10:7443'
            "
            autocomplete="off"
            spellcheck="false"
        /></label>
        <p class="footnote">
          Use its LAN address, or an optional Tailscale address for another
          network.
        </p>
        <template v-if="!s.insecure"
          ><details class="provision-details">
            <summary>Import all three files from a directory</summary>
            <label
              >Client identity directory<input
                v-model="s.clientIdentity"
                :disabled="s.receiving"
                placeholder="C:/Users/you/Extenda/client-identity" /></label
            ><button
              :disabled="s.receiving || s.busy || !s.clientIdentity"
              @click="app.importDirectory"
            >
              Import identity
            </button>
          </details>
          <label v-for="file in files" :key="file.id" class="file-field"
            ><span>{{ file.label }}</span
            ><span class="file-choice"
              ><AppIcon name="upload" :size="17" /><span>{{
                s[`${file.id}Name`] || `Choose ${file.hint}`
              }}</span
              ><input
                type="file"
                :aria-label="file.label"
                :disabled="s.receiving"
                accept=".pem,.crt,.key"
                @change="app.importFile($event, file.id)" /></span
          ></label>
          <p class="footnote">
            Credentials stay in memory. Re-import after closing the app.
          </p></template
        >
        <p class="adapter-note">
          <span class="status-dot" :class="{ live: s.bridgeSupported }" />{{
            s.bridgeSupported
              ? 'Adapter reports BLE peripheral support'
              : 'BLE peripheral role unavailable'
          }}
        </p>
        <button v-if="s.receiving" class="secondary" @click="app.stopReceiving">
          Stop receiving only
        </button>
      </section>
      <section v-if="app.sharing" class="panel setup-panel">
        <div class="section-title">
          <h2><AppIcon name="upload" /> Share this PC</h2>
          <span class="small-status" :class="{ live: s.hosting }">{{
            s.hosting ? s.localStatus : 'Stopped'
          }}</span>
        </div>
        <label
          >Listen address<input
            v-model="s.bind"
            :disabled="s.hosting"
            placeholder="192.168.1.20:7443"
            autocomplete="off"
            spellcheck="false"
        /></label>
        <p class="footnote">
          Bind to a reachable interface. Allow only the intended remote PC
          through the host firewall.
        </p>
        <template v-if="!s.insecure"
          ><label
            >Private identity directory<input
              v-model="s.identity"
              :disabled="s.hosting"
              placeholder="C:/Users/you/Extenda/identity"
              autocomplete="off"
              spellcheck="false"
          /></label>
          <details class="provision-details">
            <summary>Create a new identity bundle</summary>
            <p class="footnote">
              Use a new directory. The certificate must match the address the
              receiving PC will use.
            </p>
            <label
              >Certificate hostname or IP<input
                v-model="s.hostname"
                :disabled="s.hosting"
                placeholder="192.168.1.20" /></label
            ><button
              :disabled="s.hosting || s.busy || !s.identity || !s.hostname"
              @click="app.provision"
            >
              Create identities
            </button>
          </details></template
        ><label class="switch-row"
          ><input v-model="s.demo" type="checkbox" :disabled="s.hosting" /><span
            ><strong>Diagnostic device</strong
            ><small
              >Simulated echo characteristic for bridge testing.</small
            ></span
          ></label
        ><button v-if="s.hosting" class="secondary" @click="app.stopSharing">
          Stop sharing only
        </button>
      </section>
    </div>
    <div class="settings-section" :inert="updater.installing || undefined">
      <label class="switch-row"
        ><input
          v-model="s.autoStart"
          type="checkbox"
          :disabled="app.active"
        /><span
          ><strong>Start configured directions when extenda-ble opens</strong
          ><small
            >Secure receiving requires a private Client identity directory.
            Imported file contents are never saved in preferences.</small
          ></span
        ></label
      >
    </div>
    <AppUpdates :updater="updater" :blocked="s.busy || s.operating" />
    <div class="settings-section final-hint">
      <AppIcon name="power" />
      <p>
        Use the circular button below to start or stop your configured
        direction. In both-directions mode, either side can also be stopped
        independently.
      </p>
    </div>
  </section>
</template>
