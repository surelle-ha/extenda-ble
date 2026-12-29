import { computed, reactive } from 'vue'
import type { DownloadEvent, Update } from '@tauri-apps/plugin-updater'

type PendingUpdate = Pick<Update, 'version' | 'body' | 'download' | 'install' | 'close'>
type Status = 'idle' | 'checking' | 'available' | 'up-to-date' | 'downloading' | 'installing' | 'ready'

export type UpdateEnvironment = {
  version: string
  supported: boolean
  reason: string
}

type Runtime = {
  environment: () => Promise<UpdateEnvironment>
  check: () => Promise<PendingUpdate | null>
  beforeInstall: () => Promise<void>
  restart: () => Promise<void>
}

export function createAppUpdater(runtime: Runtime) {
  const s = reactive({
    version: '',
    supported: false,
    reason: 'Open the desktop application to check for updates.',
    status: 'idle' as Status,
    availableVersion: '',
    notes: '',
    error: '',
    lastChecked: 0,
    downloaded: 0,
    contentLength: 0,
  })
  let pending: PendingUpdate | null = null
  let disposed = false
  const installing = computed(() => ['installing', 'ready'].includes(s.status))
  const busy = computed(() => ['checking', 'downloading', 'installing'].includes(s.status))
  const progress = computed(() => s.contentLength
    ? Math.min(100, Math.round(s.downloaded / s.contentLength * 100))
    : undefined)

  async function initialize() {
    try {
      Object.assign(s, await runtime.environment())
      if (!disposed && s.supported) await checkForUpdates()
    } catch (error) {
      s.error = `Cannot initialize updates: ${error}`
    }
  }

  async function checkForUpdates() {
    if (disposed || !s.supported || busy.value || s.status === 'ready') return
    s.status = 'checking'
    s.error = ''
    try {
      const update = await runtime.check()
      if (disposed) {
        await update?.close().catch(() => {})
        return
      }
      await pending?.close().catch(() => {})
      pending = update
      s.availableVersion = update?.version ?? ''
      s.notes = update?.body ?? ''
      s.lastChecked = Date.now()
      s.status = update ? 'available' : 'up-to-date'
    } catch (error) {
      s.error = `Cannot check for updates: ${error}`
      s.status = pending ? 'available' : 'idle'
    }
  }

  function downloadProgress(event: DownloadEvent) {
    if (event.event === 'Started') {
      s.contentLength = event.data.contentLength ?? 0
      s.downloaded = 0
    } else if (event.event === 'Progress') {
      s.downloaded += event.data.chunkLength
    }
  }

  async function restart() {
    if (s.status !== 'ready') return
    s.error = ''
    try {
      await runtime.restart()
    } catch (error) {
      s.error = `Update installed. Close and reopen the app if restarting fails: ${error}`
    }
  }

  async function install() {
    if (disposed || !pending || busy.value || s.status === 'ready') return
    const update = pending
    s.status = 'downloading'
    s.error = ''
    s.downloaded = 0
    s.contentLength = 0
    try {
      // The plugin verifies the signature before download() resolves. Keep BLE
      // sessions running until the entire download has passed verification.
      await update.download(downloadProgress, { timeout: 15 * 60 * 1000 })
      if (disposed) return
      s.status = 'installing'
      await runtime.beforeInstall()
      await update.install()
      // On Windows the installer exits/relaunches the process. AppImage installs
      // return here and need an explicit restart.
      pending = null
      await update.close().catch(() => {})
      s.status = 'ready'
      await restart()
    } catch (error) {
      s.error = `Cannot install update: ${error}`
      s.status = 'available'
    }
  }

  function dispose() {
    disposed = true
    void pending?.close().catch(() => {})
    pending = null
  }

  return reactive({ s, busy, installing, progress, initialize, checkForUpdates, install, restart, dispose })
}

export type AppUpdater = ReturnType<typeof createAppUpdater>
