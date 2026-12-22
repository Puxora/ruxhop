import assert from 'node:assert/strict'
import test from 'node:test'
import { effectScope, nextTick, ref } from 'vue'
import { useDeviceOrder } from '../src/composables/useDeviceOrder.ts'

const account = ['center', 'https://app.example', 'account-a']
const ids = (devices) => devices.value.map((device) => device.id)

function storage(t, stored = new Map()) {
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'localStorage')
  let writes = 0
  Object.defineProperty(globalThis, 'localStorage', {
    configurable: true,
    value: {
      getItem: (key) => stored.get(key) ?? null,
      setItem: (key, value) => { stored.set(key, value); writes++ },
    },
  })
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, 'localStorage', previous)
    else delete globalThis.localStorage
  })
  return () => writes
}

function deviceList(t, getDevices, getAccount) {
  const scope = effectScope()
  t.after(() => scope.stop())
  return scope.run(() => useDeviceOrder(getDevices, getAccount))
}

test('device status changes update the cards without changing their positions', async (t) => {
  const writes = storage(t)
  const roster = ref([
    { id: 'b', name: 'Before', online: false },
    { id: 'a', name: 'Other', online: true },
  ])
  const display = deviceList(t, () => roster.value, () => account)
  assert.deepEqual(ids(display), ['b', 'a'])

  roster.value = [
    { id: 'a', name: 'Other', online: false },
    { id: 'b', name: 'Renamed', online: true },
  ]
  await nextTick()
  assert.deepEqual(ids(display), ['b', 'a'])
  assert.equal(display.value[0].name, 'Renamed')
  assert.equal(display.value[0].online, true)
  assert.deepEqual(roster.value.map((device) => device.id), ['a', 'b'])
  assert.equal(writes(), 1)

  roster.value = [{ id: 'c' }, { id: 'a' }, { id: 'b' }]
  await nextTick()
  assert.deepEqual(ids(display), ['b', 'a', 'c'])
  roster.value = [{ id: 'c' }, { id: 'a' }]
  await nextTick()
  assert.deepEqual(ids(display), ['a', 'c'])
  roster.value = [{ id: 'b' }, { id: 'a' }, { id: 'c' }]
  await nextTick()
  assert.deepEqual(ids(display), ['a', 'c', 'b'])
})

test('the order is restored on reload and kept separately for each account', async (t) => {
  storage(t)
  const roster = ref([{ id: 'a' }, { id: 'b' }])
  const selected = ref(account)
  const display = deviceList(t, () => roster.value, () => selected.value)
  assert.deepEqual(ids(display), ['a', 'b'])

  selected.value = ['center', 'https://app.example', 'account-b']
  roster.value = [{ id: 'b' }, { id: 'a' }]
  await nextTick()
  assert.deepEqual(ids(display), ['b', 'a'])

  selected.value = undefined
  roster.value = []
  await nextTick()
  assert.deepEqual(ids(display), [])

  const firstReload = deviceList(t, () => [{ id: 'b' }, { id: 'a' }], () => account)
  const secondReload = deviceList(t, () => [{ id: 'a' }, { id: 'b' }], () => ['center', 'https://app.example', 'account-b'])
  assert.deepEqual(ids(firstReload), ['a', 'b'])
  assert.deepEqual(ids(secondReload), ['b', 'a'])
})

test('temporary lists keep their order in memory', async (t) => {
  const writes = storage(t)
  const roster = ref([{ id: 'b' }, { id: 'a' }])
  const display = deviceList(t, () => roster.value, () => undefined)
  roster.value = [{ id: 'a' }, { id: 'c' }, { id: 'b' }]
  await nextTick()
  assert.deepEqual(ids(display), ['b', 'a', 'c'])
  assert.equal(writes(), 0)
})

test('manual drag reorder persists across roster updates and reloads', async (t) => {
  storage(t)
  const roster = ref([
    { id: 'a', online: true },
    { id: 'b', online: false },
    { id: 'c', online: true },
  ])
  const display = deviceList(t, () => roster.value, () => account)
  assert.deepEqual(ids(display), ['a', 'b', 'c'])

  display.move('c', 'a')
  assert.deepEqual(ids(display), ['c', 'a', 'b'])

  // Subsequent status changes preserve the manually dragged order.
  roster.value = [
    { id: 'b', online: true },
    { id: 'a', online: false },
    { id: 'c', online: false },
  ]
  await nextTick()
  assert.deepEqual(ids(display), ['c', 'a', 'b'])

  const reloaded = deviceList(t, () => [{ id: 'a' }, { id: 'b' }, { id: 'c' }], () => account)
  assert.deepEqual(ids(reloaded), ['c', 'a', 'b'])
})
