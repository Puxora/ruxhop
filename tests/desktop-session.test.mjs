import assert from 'node:assert/strict'
import test from 'node:test'
import { effectScope, ref } from 'vue'
import { activeCenter, grantRetryDelay, useDesktopGrants } from '../src/composables/useDesktopGrants.ts'
import { accountLabelFor, accountProviderFor, linkedProviders, providers } from '../src/pool/providers.ts'
import { createDesktopLoginOptions } from '../src/pool/desktopLoginOptions.ts'

function loginStorage(t) {
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'localStorage')
  const saved = new Map()
  Object.defineProperty(globalThis, 'localStorage', {
    configurable: true,
    value: {
      getItem: key => saved.get(key) ?? null,
      setItem: (key, value) => saved.set(key, value),
    },
  })
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, 'localStorage', previous)
    else delete globalThis.localStorage
  })
  return saved
}

test('official first paint includes Google before discovery and never leaks into a custom center', async t => {
  const saved = loginStorage(t)
  const official = 'https://official.example'
  const custom = 'https://custom.example'
  let resolve
  const options = createDesktopLoginOptions(providers, () => new Promise(done => { resolve = done }))
  const pending = options.refresh(official)
  assert.equal(options.refresh(official), pending)
  assert.deepEqual(options.initial(official, true), ['linuxdo', 'github', 'google'])
  assert.deepEqual(options.initial(custom, false), [])
  assert.equal(saved.size, 0)
  resolve(['github', 'linuxdo'])
  assert.deepEqual(await pending, ['linuxdo', 'github'])
  const restart = createDesktopLoginOptions(providers, async () => ['google'])
  assert.deepEqual(restart.initial(official, true), ['linuxdo', 'github'])
  assert.deepEqual(await restart.refresh(custom), ['google'])
  assert.deepEqual(restart.initial(official, true), ['linuxdo', 'github'])
  assert.deepEqual([...saved.values()].map(value => JSON.parse(value)), [['linuxdo', 'github'], ['google']])
})

test('desktop discovery keeps confirmed empty and disabled lists through failures and restarts', async t => {
  const saved = loginStorage(t)
  const origin = 'https://official.example'
  const first = createDesktopLoginOptions(providers, async () => [])
  await first.refresh(origin)
  let fail = true
  const restart = createDesktopLoginOptions(providers, async () => {
    if (fail) throw 'centerTimeout'
    return ['google']
  })
  assert.deepEqual(restart.initial(origin, true), [])
  await assert.rejects(restart.refresh(origin), e => e === 'centerTimeout')
  assert.deepEqual(restart.initial(origin, true), [])
  fail = false
  await restart.refresh(origin)
  assert.deepEqual(restart.initial(origin, true), ['google'])
  const [key] = saved.keys()
  saved.set(key, '["unknown"]')
  const reset = createDesktopLoginOptions(providers, async () => [])
  assert.deepEqual(reset.initial(origin, true), ['linuxdo', 'github', 'google'])
})

function fixture(t, request) {
  const view = ref({ center: { url: 'https://example.invalid', account: 'A' }, devices: [] })
  const scope = effectScope()
  t.after(() => scope.stop())
  let calls = 0
  const grants = scope.run(() => useDesktopGrants(() => view.value, () => {
    calls++
    return request ? request(calls) : Promise.resolve(code(calls))
  }))
  return { view, ...grants, calls: () => calls }
}

const code = n => ({ code: String(n).padStart(9, '0'), expires: Date.now() / 1000 + 120 })
const isRemoved = e => e === 'removed'

test('desktop shares in-flight and active grants across views, renews only on request or near expiry', async t => {
  const { issue, view, calls } = fixture(t)
  const first = issue()
  assert.equal(issue(), first)
  const original = await first
  view.value = structuredClone({ center: { ...view.value.center, expires: 123 }, devices: [] })
  assert.equal(await issue(), original)
  const renewed = await issue(true)
  assert.notEqual(renewed, original)
  renewed.expires = Date.now() / 1000 + 10
  assert.notEqual(await issue(), renewed)
  assert.equal(calls(), 3)
})

test('a new device can have consumed the grant, but a route update does not invalidate it', async t => {
  const { issue, view } = fixture(t)
  const original = await issue()
  view.value.devices = [{ id: 'peer', online: false }]
  const next = await issue()
  assert.notEqual(next, original)
  view.value.devices = [{ id: 'peer', online: true }]
  assert.equal(await issue(), next)
})

test('switching the desktop network engine invalidates the code watched by the old engine', async t => {
  const { issue, view } = fixture(t)
  view.value.internet = true
  const original = await issue()
  view.value.internet = false
  assert.notEqual(await issue(), original)
})

test('late grants cannot return after logout, re-login, revocation or account switch', async t => {
  const { issue, clear, view } = fixture(t)
  const original = issue()
  clear()
  const later = issue()
  await assert.rejects(original, isRemoved)
  assert.equal(await issue(), await later)
  const stale = issue(true)
  view.value.center.account = 'B'
  await assert.rejects(stale, isRemoved)
  const fresh = await issue()
  view.value.center.blocked = true
  await assert.rejects(issue(), isRemoved)
  view.value.center.blocked = false
  assert.notEqual(await issue(), fresh)
  view.value.center.temporary = true
  await assert.rejects(issue(), isRemoved)
  view.value.center = undefined
  await assert.rejects(issue(), isRemoved)
})

test('a lost refresh response cannot restore a potentially replaced single-use grant', async t => {
  const { issue } = fixture(t, async attempt => {
    if (attempt === 2) throw 'centerConnect'
    if (attempt === 3) throw 'centerTimeout'
    return code(attempt)
  })
  const original = await issue()
  await assert.rejects(issue(true), e => e === 'centerConnect')
  assert.equal(await issue(), original)
  await assert.rejects(issue(true), e => e === 'centerTimeout')
  assert.notEqual(await issue(), original)
})

test('grant retries are fast initially and bounded, with no loop on permanent errors', () => {
  assert.deepEqual([0, 1, 2, 3, 4, 99].map(n => grantRetryDelay('centerTimeout', n)),
    [750, 1500, 3000, 6000, 12000, 12000])
  assert.equal(grantRetryDelay('rate', 0), 30000)
  for (const error of ['removed', 'credentials', 'clock', 'invalid', 'expired']) {
    assert.equal(grantRetryDelay(error, 0), undefined)
  }
})

test('an unresponsive desktop bridge releases the next code request and ignores a late reply', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] })
  let finish
  const { issue, calls } = fixture(t, attempt => attempt === 1
    ? new Promise(resolve => { finish = resolve })
    : Promise.resolve(code(attempt)))
  const overdue = assert.rejects(issue(), error => error === 'centerTimeout')
  t.mock.timers.tick(24_000)
  await overdue
  const fresh = await issue()
  finish(code(1))
  assert.equal(await issue(), fresh)
  assert.equal(fresh.code, '000000002')
  assert.equal(calls(), 2)
})

test('only the active SSO is shown in settings and the sidebar clears on revocation', () => {
  for (const provider of ['github', 'linuxdo', 'google']) {
    const center = { account: 'fixture', identities: { [provider]: 'name' },
      providers: { google: false, linuxdo: false, github: false, [provider]: true } }
    assert.deepEqual(linkedProviders(center.providers), [provider])
    assert.equal(accountProviderFor(activeCenter(center)), provider)
    assert.equal(accountLabelFor(activeCenter(center), () => ''), 'name')
    center.blocked = true
    assert.equal(accountProviderFor(activeCenter(center)), undefined)
    assert.equal(accountLabelFor(activeCenter(center), () => ''), '')
  }
})
