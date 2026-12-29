import { invoke, isTauri } from '@tauri-apps/api/core'
import { check } from '@tauri-apps/plugin-updater'
import { createAppUpdater, type UpdateEnvironment } from '~/utils/appUpdater'
import type { Extenda } from './useExtenda'

export function useAppUpdater(app: Extenda) {
  const updater = createAppUpdater({
    environment: () => invoke<UpdateEnvironment>('update_environment'),
    check: () => check({ timeout: 30_000 }),
    beforeInstall: async () => {
      if (app.s.busy || app.s.operating) {
        throw new Error('Wait for the current Bluetooth operation to finish, then try again.')
      }
      await app.stopReceiving()
      await app.stopSharing()
    },
    restart: () => invoke('restart_after_update'),
  })
  let timer: ReturnType<typeof setInterval> | undefined
  let stopped = false
  const onOnline = () => { void updater.checkForUpdates() }

  onMounted(async () => {
    if (!isTauri()) return
    await updater.initialize()
    if (stopped) return
    timer = setInterval(() => { void updater.checkForUpdates() }, 6 * 60 * 60 * 1000)
    window.addEventListener('online', onOnline)
  })
  onUnmounted(() => {
    stopped = true
    clearInterval(timer)
    window.removeEventListener('online', onOnline)
    updater.dispose()
  })
  return updater
}
