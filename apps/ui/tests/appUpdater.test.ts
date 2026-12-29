import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { DownloadEvent } from '@tauri-apps/plugin-updater'
import { createAppUpdater } from '../app/utils/appUpdater.ts'

function fixture() {
  const events: string[] = []
  const update = {
    version: '0.5.0',
    body: 'New release',
    async download(onEvent?: (event: DownloadEvent) => void) {
      events.push('download')
      onEvent?.({ event: 'Started', data: { contentLength: 100 } })
      onEvent?.({ event: 'Progress', data: { chunkLength: 25 } })
    },
    async install() { events.push('install') },
    async close() { events.push('close') },
  }
  const runtime = {
    async environment() { return { version: '0.4.0', supported: true, reason: '' } },
    async check(): Promise<typeof update | null> { events.push('check'); return update },
    async beforeInstall() { events.push('stop BLE') },
    async restart() { events.push('restart') },
  }
  return { runtime, update, events }
}

test('startup checks without installing; explicit install verifies download before stopping BLE', async () => {
  const { runtime, events } = fixture()
  const updater = createAppUpdater(runtime)
  await updater.initialize()
  assert.equal(updater.s.version, '0.4.0')
  assert.equal(updater.s.availableVersion, '0.5.0')
  assert.deepEqual(events, ['check'])
  await updater.install()
  assert.deepEqual(events, ['check', 'download', 'stop BLE', 'install', 'close', 'restart'])
  assert.equal(updater.progress, 25)
  assert.equal(updater.s.status, 'ready')
})

test('failed download or signature verification leaves BLE running and permits retry', async () => {
  const { runtime, update, events } = fixture()
  const download = update.download
  update.download = async () => { throw new Error('Invalid signature') }
  const updater = createAppUpdater(runtime)
  await updater.initialize()
  await updater.install()
  assert.match(updater.s.error, /Invalid signature/)
  assert.equal(updater.s.status, 'available')
  assert.deepEqual(events, ['check'])
  update.download = download
  await updater.install()
  assert.equal(updater.s.status, 'ready')
})

test('unsupported installation skips checks and exposes package instructions', async () => {
  const { runtime, events } = fixture()
  runtime.environment = async () => ({ version: '0.4.0', supported: false, reason: 'Use the package manager.' })
  const updater = createAppUpdater(runtime)
  await updater.initialize()
  await updater.checkForUpdates()
  await updater.install()
  assert.equal(updater.s.reason, 'Use the package manager.')
  assert.deepEqual(events, [])
})

test('no newer version reports up to date and releases the old update resource', async () => {
  const { runtime, events } = fixture()
  const updater = createAppUpdater(runtime)
  await updater.initialize()
  runtime.check = async () => null
  await updater.checkForUpdates()
  assert.equal(updater.s.status, 'up-to-date')
  assert.equal(updater.s.availableVersion, '')
  assert.equal(updater.s.notes, '')
  assert.ok(updater.s.lastChecked > 0)
  assert.ok(events.includes('close'))
})

test('an offline check keeps an already discovered update available', async () => {
  const { runtime } = fixture()
  const updater = createAppUpdater(runtime)
  await updater.initialize()
  runtime.check = async () => { throw new Error('Offline') }
  await updater.checkForUpdates()
  assert.equal(updater.s.status, 'available')
  assert.equal(updater.s.availableVersion, '0.5.0')
  assert.match(updater.s.error, /Offline/)
})

test('overlapping checks and installs cannot download or install twice', async () => {
  const { runtime, update, events } = fixture()
  let finishCheck!: (value: typeof update) => void
  runtime.check = () => new Promise((resolve) => { finishCheck = resolve })
  const updater = createAppUpdater(runtime)
  const initialization = updater.initialize()
  await Promise.resolve()
  await updater.checkForUpdates()
  await updater.install()
  finishCheck(update)
  await initialization
  await Promise.all([updater.install(), updater.install(), updater.checkForUpdates()])
  assert.equal(events.filter((event) => event === 'download').length, 1)
  assert.equal(events.filter((event) => event === 'install').length, 1)
})

test('restart failure offers restart again without reinstalling the update', async () => {
  const { runtime, events } = fixture()
  runtime.restart = async () => { throw new Error('Cannot restart') }
  const updater = createAppUpdater(runtime)
  await updater.initialize()
  await updater.install()
  assert.equal(updater.s.status, 'ready')
  assert.match(updater.s.error, /Update installed/)
  runtime.restart = async () => { events.push('restart') }
  await updater.install()
  await updater.restart()
  assert.equal(events.filter((event) => event === 'install').length, 1)
  assert.equal(events.at(-1), 'restart')
})

test('a check that finishes after disposal releases its resource', async () => {
  const { runtime, update, events } = fixture()
  let finishCheck!: (value: typeof update) => void
  runtime.check = () => new Promise((resolve) => { finishCheck = resolve })
  const updater = createAppUpdater(runtime)
  const initialization = updater.initialize()
  await Promise.resolve()
  updater.dispose()
  finishCheck(update)
  await initialization
  assert.deepEqual(events, ['close'])
})

test('unknown download size remains indeterminate', async () => {
  const { runtime, update } = fixture()
  update.download = async (onEvent) => {
    onEvent?.({ event: 'Started', data: {} })
    onEvent?.({ event: 'Progress', data: { chunkLength: 100 } })
  }
  const updater = createAppUpdater(runtime)
  await updater.initialize()
  await updater.install()
  assert.equal(updater.progress, undefined)
  assert.equal(updater.s.downloaded, 100)
})

test('install failure remains retryable without restarting', async () => {
  const { runtime, update, events } = fixture()
  update.install = async () => { throw new Error('Disk full') }
  const updater = createAppUpdater(runtime)
  await updater.initialize()
  await updater.install()
  assert.equal(updater.s.status, 'available')
  assert.match(updater.s.error, /Disk full/)
  assert.ok(!events.includes('restart'))
  update.install = async () => { events.push('install') }
  await updater.install()
  assert.equal(updater.s.status, 'ready')
})
