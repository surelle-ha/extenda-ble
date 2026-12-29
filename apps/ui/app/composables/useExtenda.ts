import { invoke, isTauri } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

export type Device = {
  id: string
  name?: string
  rssi?: number
  services: string[]
  manufacturer_data: Record<string, string>
  service_data: Record<string, string>
  last_seen_ms: number
}
type Snapshot = {
  sequence: number
  devices: Device[]
  status: string
  error?: string
}
export type GattService = {
  uuid: string
  primary: boolean
  characteristics: { uuid: string; properties: string }[]
}
export function useExtenda() {
  const s = reactive({
    page: 'devices' as 'devices' | 'settings' | 'device',
    source: 'remote' as 'remote' | 'local',
    mode: 'receive' as 'receive' | 'share' | 'both',
    endpoint: 'https://192.168.1.10:7443',
    bind: '0.0.0.0:7443',
    identity: '',
    hostname: '',
    insecure: false,
    demo: false,
    autoStart: false,
    ca: '',
    certificate: '',
    key: '',
    caName: '',
    certificateName: '',
    keyName: '',
    clientIdentity: '',
    receiving: false,
    remoteIsDemo: false,
    hosting: false,
    busy: false,
    operating: false,
    status: 'Disconnected',
    localStatus: 'Stopped',
    error: '',
    streamError: '',
    hostError: '',
    notice: '',
    bridgeStatus: '',
    bridgeDevice: '',
    bridgeSupported: false,
    devices: [] as Device[],
    localDevices: [] as Device[],
    sequence: 0,
    search: '',
    selected: null as Device | null,
    services: [] as GattService[],
    service: '',
    characteristic: '',
    hex: '',
    output: '',
    confirmWrite: false,
  })
  const unlisten: UnlistenFn[] = []
  let lastUpdate = 0,
    timer: ReturnType<typeof setInterval> | undefined
  const sharing = computed(() => s.mode !== 'receive')
  const receiving = computed(() => s.mode !== 'share')
  const active = computed(() => s.receiving || s.hosting)
  const ready = computed(
    () =>
      (!receiving.value ||
        (!!s.endpoint && (s.insecure || !!(s.ca && s.certificate && s.key)))) &&
      (!sharing.value || (!!s.bind && (s.insecure || !!s.identity))),
  )
  const visible = computed(() =>
    (s.source === 'remote' ? s.devices : s.localDevices).filter((d) =>
      `${d.name || ''} ${d.id}`.toLowerCase().includes(s.search.toLowerCase()),
    ),
  )
  const canOperate = computed(
    () =>
      s.receiving &&
      s.status === 'Live' &&
      !!s.selected &&
      !s.operating &&
      !s.bridgeDevice,
  )
  onMounted(async () => {
    if (!isTauri()) {
      s.notice =
        'Design preview. Open the desktop application to use a Bluetooth radio.'
      return
    }
    try {
      const prefs = await invoke<Record<string, unknown> | null>(
        'load_preferences',
      )
      if (prefs) {
        for (const field of [
          'endpoint',
          'bind',
          'identity',
          'hostname',
        ] as const)
          if (typeof prefs[field] === 'string' && prefs[field])
            s[field] = prefs[field] as string
        if (['receive', 'share', 'both'].includes(String(prefs.mode)))
          s.mode = prefs.mode as typeof s.mode
        s.insecure = prefs.insecure === true
        s.demo = prefs.demo === true
        s.autoStart = prefs.auto_start === true
        s.clientIdentity =
          typeof prefs.client_identity === 'string' ? prefs.client_identity : ''
      }
    } catch (e) {
      s.error = `Cannot load settings: ${e}`
    }
    try {
      const adapter = await invoke<{ supported: boolean }>('capabilities')
      s.bridgeSupported = adapter.supported
    } catch (e) {
      s.hostError = `Bluetooth adapter: ${e}`
    }
    unlisten.push(
      await listen<Snapshot>('snapshot', ({ payload }) => {
        if (!s.receiving) return
        lastUpdate = Date.now()
        s.remoteIsDemo = payload.status === 'demo'
        s.devices = payload.devices
        s.sequence = payload.sequence
        s.status =
          payload.status === 'scanning' || payload.status === 'demo'
            ? 'Live'
            : payload.status
        s.streamError = payload.error || ''
      }),
    )
    unlisten.push(
      await listen<Snapshot>('local_snapshot', ({ payload }) => {
        if (!s.hosting) return
        s.localDevices = payload.devices
        s.localStatus = payload.status
        s.hostError = payload.error || ''
      }),
    )
    unlisten.push(
      await listen<string>('connection', ({ payload }) => {
        if (s.receiving) {
          s.status = payload
          s.devices = []
        }
      }),
    )
    unlisten.push(
      await listen<string>('host_stopped', ({ payload }) => {
        s.hosting = false
        s.localDevices = []
        s.localStatus = 'Stopped'
        s.hostError = payload
      }),
    )
    unlisten.push(
      await listen<string>('host_recovery', ({ payload }) => {
        s.localStatus = 'Recovering'
        s.hostError = payload
      }),
    )
    unlisten.push(
      await listen<string>('bridge', ({ payload }) => {
        s.bridgeStatus = payload
        if (payload.startsWith('Bridge unavailable')) s.bridgeDevice = ''
      }),
    )
    timer = setInterval(() => {
      if (s.receiving && lastUpdate && Date.now() - lastUpdate > 16000) {
        s.devices = []
        s.status = 'Waiting for remote PC'
      }
    }, 2000)
    if (s.autoStart) {
      if (receiving.value && !s.insecure && s.clientIdentity)
        await importDirectory()
      if (!s.error) await toggle()
    }
  })
  onUnmounted(() => {
    unlisten.forEach((fn) => fn())
    if (timer) clearInterval(timer)
  })
  function navigate(page: typeof s.page) {
    s.page = page
    s.confirmWrite = false
    window.scrollTo({ top: 0 })
  }
  function setInsecure(value: boolean) {
    if (active.value) return
    s.insecure = value
    s.endpoint = s.endpoint.replace(
      value ? /^https:/ : /^http:/,
      value ? 'http:' : 'https:',
    )
  }
  async function importFile(
    event: Event,
    target: 'ca' | 'certificate' | 'key',
  ) {
    const file = (event.target as HTMLInputElement).files?.[0]
    if (!file) return
    if (file.size > 65536) {
      s.error = 'Identity files must be smaller than 64 KiB.'
      return
    }
    const content = await file.text()
    if (!content.includes(target === 'key' ? 'PRIVATE KEY' : 'CERTIFICATE')) {
      s.error = 'This file does not contain the expected PEM identity.'
      return
    }
    s[target] = content
    s[`${target}Name`] = file.name
    s.error = ''
  }
  async function provision() {
    s.busy = true
    s.error = ''
    try {
      await invoke('provision', { directory: s.identity, hostname: s.hostname })
      s.notice =
        'Identity bundle created. Transfer ca.pem, client.pem and client.key to the receiving PC.'
    } catch (e) {
      s.error = String(e)
    } finally {
      s.busy = false
    }
  }
  async function importDirectory() {
    s.busy = true
    s.error = ''
    try {
      const files = await invoke<{
        ca: string
        certificate: string
        key: string
      }>('import_identity', { directory: s.clientIdentity })
      Object.assign(s, files, {
        caName: 'ca.pem',
        certificateName: 'client.pem',
        keyName: 'client.key',
      })
    } catch (e) {
      s.error = String(e)
    } finally {
      s.busy = false
    }
  }
  async function stopBridge() {
    await invoke('stop_bridge')
    s.bridgeDevice = ''
    s.bridgeStatus = ''
  }
  async function stopReceiving() {
    await invoke('disconnect')
    s.receiving = false
    s.remoteIsDemo = false
    s.devices = []
    s.status = 'Disconnected'
    s.bridgeDevice = ''
    s.bridgeStatus = ''
    s.streamError = ''
  }
  async function stopSharing() {
    await invoke('stop_host')
    s.hosting = false
    s.localDevices = []
    s.localStatus = 'Stopped'
  }
  async function toggle() {
    if (!isTauri()) {
      s.notice = 'Open the desktop build to connect.'
      return
    }
    if (!active.value && !ready.value) {
      s.notice =
        'Set up the selected direction, then press the central connect button.'
      navigate('settings')
      return
    }
    s.busy = true
    s.error = ''
    s.notice = ''
    try {
      if (active.value) {
        await stopReceiving()
        await stopSharing()
        return
      }
      await invoke('save_preferences', {
        preferences: {
          mode: s.mode,
          endpoint: s.endpoint,
          bind: s.bind,
          identity: s.identity,
          hostname: s.hostname,
          client_identity: s.clientIdentity,
          insecure: s.insecure,
          demo: s.demo,
          auto_start: s.autoStart,
        },
      })
      if (sharing.value) {
        s.hosting = true
        s.localStatus = 'Starting'
        try {
          await invoke('start_host', {
            bind: s.bind,
            identity: s.identity,
            allowInsecure: s.insecure,
            demo: s.demo,
          })
        } catch (e) {
          s.hosting = false
          throw e
        }
      }
      if (receiving.value) {
        s.receiving = true
        s.status = 'Connecting'
        lastUpdate = Date.now()
        try {
          await invoke('connect', {
            config: {
              endpoint: s.endpoint,
              ca_pem: s.ca,
              certificate_pem: s.certificate,
              private_key_pem: s.key,
              allow_insecure: s.insecure,
            },
          })
        } catch (e) {
          s.receiving = false
          s.status = 'Disconnected'
          throw e
        }
      }
      s.source = receiving.value ? 'remote' : 'local'
      navigate('devices')
    } catch (e) {
      s.error = String(e)
    } finally {
      s.busy = false
    }
  }
  function select(device: Device) {
    s.selected = device
    s.services = []
    s.service = ''
    s.characteristic = ''
    s.output = ''
    s.error = ''
    navigate('device')
  }
  async function bridge() {
    if (!s.selected) return
    s.operating = true
    s.error = ''
    try {
      await invoke('start_bridge', { device: s.selected.id })
      s.bridgeDevice = s.selected.id
      s.bridgeStatus = 'Opening remote device'
    } catch (e) {
      s.error = String(e)
    } finally {
      s.operating = false
    }
  }
  async function operate(operation: string) {
    s.operating = true
    s.error = ''
    s.confirmWrite = false
    try {
      const request: Record<string, unknown> = {
        operation,
        device: s.selected?.id,
      }
      if (operation !== 'connect')
        Object.assign(request, {
          service: s.service,
          characteristic: s.characteristic,
        })
      if (operation === 'write') request.value = s.hex
      if (operation === 'observe') request.seconds = 10
      const result = await invoke<{ services?: GattService[] }>('execute', {
        operation: request,
      })
      s.output = JSON.stringify(result, null, 2)
      if (result.services) s.services = result.services
    } catch (e) {
      s.error = String(e)
    } finally {
      s.operating = false
    }
  }
  return reactive({
    s,
    sharing,
    receiving,
    active,
    ready,
    visible,
    canOperate,
    navigate,
    setInsecure,
    importFile,
    importDirectory,
    provision,
    toggle,
    select,
    bridge,
    stopBridge,
    stopReceiving,
    stopSharing,
    operate,
  })
}
export type Extenda = ReturnType<typeof useExtenda>
