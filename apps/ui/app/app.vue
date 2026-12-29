<script setup lang="ts">
import { invoke, isTauri } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
type Device = { id: string; name?: string; rssi?: number; services: string[]; manufacturer_data: Record<string,string>; service_data: Record<string,string>; last_seen_ms: number }
type Snapshot = { sequence: number; devices: Device[]; status: string; error?: string }
const role = ref('client'), endpoint = ref('https://192.168.1.10:7443'), bind = ref('0.0.0.0:7443'), identity = ref(''), demo = ref(false)
const ca = ref(''), certificate = ref(''), key = ref(''), status = ref('Disconnected'), error = ref(''), running = ref(false), busy = ref(false)
const hostname = ref('192.168.1.10')
const streamError = ref('')
const devices = ref<Device[]>([]), selectedId = ref(''), sequence = ref(0), search = ref(''), service = ref(''), characteristic = ref(''), hex = ref(''), output = ref(''), services = ref<any[]>([]), confirmWrite = ref(false)
const selected = computed(() => devices.value.find(d => d.id === selectedId.value))
const filtered = computed(() => devices.value.filter(d => `${d.name} ${d.id}`.toLowerCase().includes(search.value.toLowerCase())))
const canOperate = computed(() => running.value && !busy.value && !!selected.value && status.value === 'Live')
const unlisten: UnlistenFn[] = []
let lastUpdate = 0, timer: ReturnType<typeof setInterval>
onMounted(async () => {
  if (!isTauri()) { error.value = 'Browser preview. Open the Server or Client application to access Bluetooth.'; return }
  role.value = await invoke<string>('role')
  unlisten.push(await listen<Snapshot>('snapshot', ({ payload }) => {
    if (!running.value) return
    lastUpdate = Date.now(); devices.value = payload.devices; sequence.value = payload.sequence
    status.value = payload.status === 'scanning' || payload.status === 'demo' ? 'Live' : payload.status
    streamError.value = payload.error || ''
  }))
  unlisten.push(await listen<string>('connection', ({ payload }) => { if (!running.value) return; status.value = payload; devices.value = []; if (payload.startsWith('Server stopped')) running.value = false }))
  timer = setInterval(() => { if (running.value && lastUpdate && Date.now() - lastUpdate > 16000) { devices.value = []; status.value = 'Waiting for stream…' } }, 2000)
})
onUnmounted(() => { unlisten.forEach(fn => fn()); clearInterval(timer) })
async function pem(event: Event, target: 'ca'|'certificate'|'key') {
  const file = (event.target as HTMLInputElement).files?.[0]; if (!file) return
  if (file.size > 65536) { error.value = 'Certificate files must be under 64 KiB'; return }
  const content = await file.text(); if (target === 'ca') ca.value = content; else if (target === 'certificate') certificate.value = content; else key.value = content
}
async function start() {
  error.value = ''; streamError.value = ''; busy.value = true; running.value = true; status.value = 'Starting…'; lastUpdate = Date.now()
  try {
    if (role.value === 'server') await invoke('start_server', { bind: bind.value, identity: identity.value, demo: demo.value })
    else await invoke('connect', { config: { endpoint: endpoint.value, ca_pem: ca.value, certificate_pem: certificate.value, private_key_pem: key.value } })
  } catch (e) { running.value = false; status.value = 'Disconnected'; error.value = String(e) } finally { busy.value = false }
}
async function provision() {
  busy.value = true; error.value = ''
  try { await invoke('provision', { directory: identity.value, hostname: hostname.value }); status.value = 'Identities created. Transfer client.pem, client.key and ca.pem securely to the Client.' }
  catch(e) { error.value = String(e) } finally { busy.value = false }
}
async function stop() {
  busy.value = true; running.value = false
  try { await invoke('disconnect'); running.value = false; devices.value = []; selectedId.value = ''; services.value = []; status.value = 'Disconnected'; streamError.value = ''; error.value = '' }
  catch(e) { error.value = String(e) } finally { busy.value = false }
}
function select(device: Device) { selectedId.value = device.id; service.value = ''; characteristic.value = ''; services.value = []; output.value = '' }
async function operate(operation: string) {
  confirmWrite.value = false; busy.value = true; error.value = ''
  try {
    const request: Record<string, unknown> = { operation, device: selectedId.value }
    if (operation !== 'connect') Object.assign(request, { service: service.value, characteristic: characteristic.value })
    if (operation === 'write') request.value = hex.value
    if (operation === 'observe') request.seconds = 10
    const result = await invoke<any>('execute', { operation: request }); output.value = JSON.stringify(result, null, 2)
    if (result.services) services.value = result.services
  } catch(e) { error.value = String(e) } finally { busy.value = false }
}
</script>

<template>
  <div class="shell">
    <aside>
      <div class="brand"><span class="mark">↗</span> extenda<span class="brand-dot">.</span></div>
      <span class="eyebrow">BLE OVER IP</span>
      <div class="role-label"><span class="dot" /> {{ role === 'server' ? 'SERVER' : 'CLIENT' }} <span class="ml-auto text-xs text-slate-500">mTLS</span></div>
      <h2>{{ role === 'server' ? 'Share this radio' : 'Connect to a radio' }}</h2>
      <p class="muted">{{ role === 'server' ? 'Stream nearby advertisements to authenticated Clients.' : 'Use remote BLE devices from this application.' }}</p>
      <form @submit.prevent="start" class="space-y-5 mt-7">
        <template v-if="role === 'server'">
          <label>LISTEN ADDRESS<input v-model="bind" :disabled="running" required placeholder="192.168.1.10:7443" /></label>
          <label>IDENTITY DIRECTORY<input v-model="identity" :disabled="running" required placeholder="C:/Extenda/identity" /></label>
          <label>CERTIFICATE HOSTNAME / IP<input v-model="hostname" :disabled="running" placeholder="192.168.1.10" /></label>
          <button type="button" :disabled="busy || running || !identity" @click="provision">Create new identities</button>
          <label class="check"><input v-model="demo" type="checkbox" :disabled="running" /> Simulate a sensor (demo)</label>
          <p class="micro">Provision identities with the Server CLI before starting. The directory needs ca.pem, server.pem and server.key.</p>
        </template>
        <template v-else>
          <label>SERVER ADDRESS<input v-model="endpoint" :disabled="running" type="url" required placeholder="https://192.168.1.10:7443" /></label>
          <label>TRUSTED CA<input type="file" accept=".pem,.crt" :disabled="running" required @change="pem($event, 'ca')" /></label>
          <label>CLIENT CERTIFICATE<input type="file" accept=".pem,.crt" :disabled="running" required @change="pem($event, 'certificate')" /></label>
          <label>CLIENT PRIVATE KEY<input type="file" accept=".key,.pem" :disabled="running" required @change="pem($event, 'key')" /></label>
          <p class="micro">Import credentials from a trusted source. Private keys stay in memory and are never saved by this app.</p>
        </template>
        <button v-if="!running" type="submit" class="primary w-full" :disabled="busy">{{ busy ? 'Starting…' : role === 'server' ? 'Start Server →' : 'Connect to Server →' }}</button>
        <button v-else type="button" class="secondary w-full" :disabled="busy" @click="stop">{{ busy ? 'Working…' : 'Disconnect' }}</button>
      </form>
      <div class="trust"><span>◈</span><div>Mutually authenticated TLS<p class="micro">Direct LAN connection. No cloud relay required.</p></div></div>
    </aside>
    <main>
      <header><div class="eyebrow">WORKSPACE / {{ role.toUpperCase() }}</div><span class="version">v0.2.0</span></header>
      <AnimatedContent :distance="12" :duration="0.4" trigger="mount">
        <section class="headline"><div><h1>{{ role === 'server' ? 'Your radio. Extended.' : 'Bluetooth, beyond reach.' }}</h1><p class="muted">{{ role === 'server' ? 'Advertisements are streamed live as your adapter discovers nearby devices.' : 'Discover and control peripherals near your Server, wherever it is.' }}</p></div><span class="live-pill"><i :class="['dot', { active: status === 'Live' }]" />{{ status === 'Live' ? 'LIVE STREAM' : running ? 'CONNECTING' : 'OFFLINE' }}</span></section>
      </AnimatedContent>
      <div class="metrics"><div><strong>{{ devices.length.toString().padStart(2,'0') }}</strong><span>VISIBLE DEVICES</span></div><div><strong>{{ sequence }}</strong><span>SNAPSHOT SEQUENCE</span></div><div><strong class="text-lg!">{{ role === 'server' ? 'Scanning' : 'GATT access' }}</strong><span>{{ role === 'server' ? 'BLE CENTRAL' : 'IN THIS APPLICATION' }}</span></div></div>
      <div v-if="error" class="error" role="alert">{{ error }}</div>
      <div v-if="streamError" class="error" role="alert">{{ streamError }}</div>
      <div v-if="running || status !== 'Disconnected'" class="stream-status" aria-live="polite">{{ status }}</div>
      <div class="work-grid" :class="{ 'server-grid': role === 'server' }">
        <section class="panel devices"><div class="panel-heading"><h2>Nearby peripherals</h2><span class="muted text-xs">30s expiry</span></div>
          <input v-model="search" aria-label="Filter devices" placeholder="Filter by name or identifier…" />
          <div v-if="!filtered.length" class="empty"><div class="radio-symbol">◎</div><h3>{{ running ? 'Listening for advertisements' : 'A radio is waiting to connect.' }}</h3><p>{{ running ? 'Make sure a BLE device is advertising near the Server.' : 'Configure the connection to see real devices here. Nothing is simulated unless demo mode is enabled.' }}</p></div>
          <button v-for="device in filtered" :key="device.id" class="device" :class="{ selected: selectedId === device.id }" @click="select(device)"><span class="device-symbol">↟</span><span class="device-info"><b>{{ device.name || 'Unnamed device' }}</b><small>{{ device.id }}</small></span><span class="rssi">{{ device.rssi ?? '—' }}<small>dBm</small></span></button>
        </section>
        <section v-if="role === 'client'" class="panel inspector"><div class="panel-heading"><h2>Device workspace</h2><span class="eyebrow">GATT</span></div>
          <div v-if="!selected" class="empty"><div class="radio-symbol">⌁</div><h3>Select a peripheral</h3><p>Inspect its advertisements, discover services, then read or write a characteristic.</p></div>
          <template v-else><h3>{{ selected.name || selected.id }}</h3><details><summary>Advertisement payload</summary><pre>{{ JSON.stringify(selected, null, 2) }}</pre></details>
            <button class="secondary w-full mt-4" :disabled="!canOperate" @click="operate('connect')">Discover services</button>
            <div v-for="s in services" :key="s.uuid" class="service"><small>{{ s.uuid }}</small><button v-for="c in s.characteristics" :key="c.uuid" class="characteristic" @click="service = s.uuid; characteristic = c.uuid">{{ c.uuid }}<small>{{ c.properties }}</small></button></div>
            <label class="mt-4">SERVICE UUID<input v-model="service" placeholder="Full service UUID" /></label><label>CHARACTERISTIC UUID<input v-model="characteristic" placeholder="Full characteristic UUID" /></label><label>HEX VALUE<input v-model="hex" placeholder="010203" /></label>
            <div class="actions"><button :disabled="!canOperate" @click="operate('read')">Read</button><button :disabled="!canOperate" @click="operate('observe')">Observe 10s</button><button :disabled="!canOperate" @click="confirmWrite = true">Write…</button></div>
            <div v-if="confirmWrite" class="confirm" role="alertdialog" aria-label="Confirm write"><p>Send {{ hex || '(empty)' }} once to this device? Interrupted writes have an unknown outcome.</p><button :disabled="busy" @click="operate('write')">Send once</button><button @click="confirmWrite = false">Cancel</button></div>
            <pre v-if="output">{{ output }}</pre>
          </template>
        </section>
      </div>
      <footer><span>LOCAL FIRST / ENCRYPTED IN TRANSIT</span><span>System-wide adapter forwarding is a separate desktop integration.</span></footer>
    </main>
  </div>
</template>
