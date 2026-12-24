import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import test from 'node:test'
import { createRenderer } from 'vue'

const origin = 'https://session.test'
const directoryUrl = new URL('../src/web/directory.ts', import.meta.url).href
const connectionsUrl = new URL('../src/web/connections.ts', import.meta.url).href
const wasm = `data:text/javascript,${encodeURIComponent(`
  export default async function init() {}
  export class LoginKey {
    constructor(seed) { this.id = Array.from(seed).join(',') }
    sign() { return 'signature' }
    free() {}
  }
  export async function account(seed) {
    return {
      id: new LoginKey(seed).id,
      sign() { return 'signature' },
      authorize() {},
      async close() {},
    }
  }
`)}`
const hooks = registerHooks({
  resolve(specifier, context, next) {
    if (context.parentURL === directoryUrl || context.parentURL === connectionsUrl) {
      if (specifier === '../wasm/ruxhop_web') return { url: wasm, shortCircuit: true }
      if (specifier === './identity' || specifier === './sessionRequests' || specifier === './connections') {
        return next(specifier + '.ts', context)
      }
    }
    return next(specifier, context)
  },
})
const { useDirectory } = await import(directoryUrl)
const { joinConnection, useConnectionInvites } = await import(connectionsUrl)
test.after(() => hooks.deregister())

function reply(code, data = {}) {
  return Response.json({ code, data }, { status: code || 200 })
}

function roster(id) {
  return {
    account: 'fixture',
    registration: 'registration',
    expires: Math.floor(Date.now() / 1000) + 60,
    members: [{ id, name: 'Browser' }],
  }
}

function fixture(t, request) {
  const calls = []
  const globals = {
    location: { origin },
    document: { addEventListener() {}, removeEventListener() {} },
    window: {
      isSecureContext: true,
      setTimeout,
      setInterval,
      addEventListener() {},
      removeEventListener() {},
    },
  }
  const previous = Object.fromEntries(Object.keys(globals).map(key => [key, Object.getOwnPropertyDescriptor(globalThis, key)]))
  for (const [key, value] of Object.entries(globals)) {
    Object.defineProperty(globalThis, key, { configurable: true, value })
  }
  t.mock.method(globalThis, 'fetch', (path, init) => {
    const { id, body } = JSON.parse(init.body)
    const entry = { path, id, ...JSON.parse(body) }
    calls.push(entry)
    return request(entry, init.signal)
  })
  const renderer = createRenderer({
    createComment: () => ({}),
    insert() {},
    remove() {},
  })
  let session
  const app = renderer.createApp({
    setup() {
      session = useDirectory(() => {}, () => {}, () => {}, () => false)
      return () => null
    },
  })
  app.mount({})
  t.after(() => {
    app.unmount()
    for (const [key, property] of Object.entries(previous)) {
      if (property) Object.defineProperty(globalThis, key, property)
      else delete globalThis[key]
    }
  })
  return { session, calls }
}

const credentials = { op: 'login', url: origin, name: 'Browser', username: 'fixture', password: 'fixture-password' }
const grant = { op: 'redeem', url: origin, name: 'Browser', token: 'f'.repeat(64) }
const signer = { id: 'fixture', sign: () => 'signature' }

test('an expired device watch retries with its own controller and a change fetches the roster', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] })
  const cursor = 'x'.repeat(32)
  const signals = []
  const { session, calls } = fixture(t, ({ path, id }, signal) => {
    if (path === '/v1/device/watch') {
      signals.push(signal)
      if (signals.length === 1) {
        return new Promise((_, reject) => signal.addEventListener('abort', () => reject(signal.reason)))
      }
      return reply(0, { changed: signals.length === 2 })
    }
    return reply(0, { ...roster(id), presence: cursor })
  })
  await session.login(credentials)
  await new Promise(setImmediate)
  assert.equal(signals.length, 1)
  t.mock.timers.tick(12_000)
  await new Promise(setImmediate)
  assert.equal(signals[0].aborted, true)
  t.mock.timers.tick(1_000)
  await new Promise(setImmediate)
  assert.equal(signals.length, 2)
  assert.equal(signals[1].aborted, false)
  assert.equal(calls.at(-1).path, '/v1/device/list')
})

test('clearing a web session aborts issuance without clearing a later in-flight code', async t => {
  let firstSignal
  let finish
  const { calls } = fixture(t, (_, signal) => new Promise((resolve, reject) => {
    if (!firstSignal) {
      firstSignal = signal
      signal.addEventListener('abort', () => reject(signal.reason))
    } else finish = resolve
  }))
  const codes = useConnectionInvites(() => ({ signer, registration: 'r' }), async () => {})
  t.after(codes.clear)
  const stale = assert.rejects(codes.issue(), error => error === 'centerOffline')
  codes.clear()
  assert.equal(firstSignal.aborted, true)
  const next = codes.issue()
  await stale
  assert.equal(codes.issue(), next)
  finish(reply(0, { code: '123456789', expires: Math.floor(Date.now() / 1000) + 60 }))
  assert.equal((await next).code, '123456789')
  assert.equal(calls.length, 2)
  codes.clear()
})

test('a browser authorization can receive its first response after twelve seconds', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] })
  let signal
  const { calls } = fixture(t, (entry, requestSignal) => {
    assert.equal(entry.path, '/v1/connection/request')
    signal = requestSignal
    return new Promise((resolve, reject) => {
      signal.addEventListener('abort', () => reject(signal.reason), { once: true })
      setTimeout(() => resolve(reply(0, { ticket: 'fixture-ticket' })), 12_000)
    })
  })
  const joined = joinConnection(signer, { code: '123456789' })
  t.mock.timers.tick(12_000)
  assert.equal(signal.aborted, false)
  assert.equal(await joined, 'fixture-ticket')
  assert.equal(calls.length, 1)
})

test('a browser authorization poll ends at the authorization deadline', async t => {
  t.mock.timers.enable({ apis: ['setTimeout', 'Date'], now: new Date('2026-01-01T00:00:00.750Z') })
  let resolvePoll
  const pollStarted = new Promise(resolve => { resolvePoll = resolve })
  const { calls } = fixture(t, ({ path }, signal) => {
    if (path === '/v1/connection/request') {
      return reply(0, { request: 'fixture-request', verify: '123456', expires: Math.floor(Date.now() / 1000) + 1 })
    }
    assert.equal(path, '/v1/connection/get')
    return new Promise((_, reject) => {
      signal.addEventListener('abort', () => reject(signal.reason), { once: true })
      resolvePoll(signal)
    })
  })
  const expired = assert.rejects(joinConnection(signer, { code: '123456789' }), error => error === 'expired')
  const signal = await pollStarted
  t.mock.timers.tick(3_250)
  assert.equal(signal.aborted, true)
  await expired
  assert.deepEqual(calls.map(call => call.path), ['/v1/connection/request', '/v1/connection/get'])
})

test('a successful logout cannot be overwritten by an overlapping roster refresh', async t => {
  let completeList
  const { session, calls } = fixture(t, ({ path, id }) => {
    if (path === '/v1/auth/login') return reply(0, roster(id))
    if (path === '/v1/device/list') return new Promise(resolve => { completeList = () => resolve(reply(0, roster(id))) })
    return reply(0)
  })
  await session.login(credentials)
  const refresh = session.sync()
  const removal = session.logout()
  assert.equal(session.logout(), removal)
  await session.sync()
  await removal
  completeList()
  await refresh
  assert.equal(session.directory.value, undefined)
  assert.equal(session.endpoint.value, undefined)
  assert.deepEqual(calls.map(call => call.path), ['/v1/auth/login', '/v1/device/list', '/v1/device/remove'])
})

test('a lost removal reply is confirmed by the center before clearing the session', async t => {
  const { session, calls } = fixture(t, ({ path, id }) => {
    if (path === '/v1/auth/login') return reply(0, roster(id))
    if (path === '/v1/device/remove') throw new TypeError('connection closed')
    return reply(403)
  })
  await session.login(credentials)
  await session.logout()
  assert.equal(session.directory.value, undefined)
  assert.equal(calls[1].registration, calls[2].registration)
  assert.equal(calls[2].path, '/v1/device/list')
})

test('a stalled removal is confirmed by a roster check while the original request is open', async t => {
  const { session, calls } = fixture(t, ({ path, id }, signal) => {
    if (path === '/v1/auth/login') return reply(0, roster(id))
    if (path === '/v1/device/remove') {
      return new Promise((_, reject) => {
        signal.addEventListener('abort', () => reject(signal.reason), { once: true })
      })
    }
    return reply(403)
  })
  await session.login(credentials)
  await session.logout()
  assert.equal(session.directory.value, undefined)
  assert.deepEqual(calls.map(call => call.path), ['/v1/auth/login', '/v1/device/remove', '/v1/device/list'])
})

test('an already removed registration signs out, while a network outage preserves the session', async t => {
  let offline = true
  const { session } = fixture(t, ({ path, id }) => {
    if (path === '/v1/auth/login') return reply(0, roster(id))
    if (offline) throw new TypeError('connection closed')
    return reply(403)
  })
  await session.login(credentials)
  await assert.rejects(session.logout(), error => error === 'centerTimeout')
  assert.equal(session.directory.value.registration, 'registration')
  offline = false
  await session.logout()
  assert.equal(session.directory.value, undefined)
})

test('a lost grant response recovers the registration with the original signing device', async t => {
  const { session, calls } = fixture(t, ({ path, id }) => {
    if (path === '/v1/auth/redeem') throw new TypeError('connection closed')
    return reply(0, roster(id))
  })
  await session.login(grant)
  assert.equal(session.registrationPending.value, false)
  assert.equal(calls.length, 2)
  assert.equal(calls[1].path, '/v1/auth/registration/get')
  assert.equal(calls[1].id, calls[0].id)
  assert.equal(calls[1].token, calls[0].token)
  assert.equal(session.endpoint.value.id, calls[0].id)
})

test('retrying an unconfirmed grant checks the original receipt before any new redemption', async t => {
  let online = false
  const { session, calls } = fixture(t, ({ path, id }) => {
    if (!online || path === '/v1/auth/redeem') throw new TypeError('connection closed')
    return reply(0, roster(id))
  })
  await assert.rejects(session.login(grant), error => error === 'registrationPending')
  assert.equal(session.registrationPending.value, true)
  assert.equal(session.directory.value, undefined)
  online = true
  await session.retryRegistration()
  assert.equal(session.registrationPending.value, false)
  assert.deepEqual(calls.map(call => call.path), [
    '/v1/auth/redeem', '/v1/auth/registration/get', '/v1/auth/registration/get',
  ])
  assert.ok(calls.every(call => call.id === session.endpoint.value.id))
})

test('a center without receipt support never triggers a second grant redemption', async t => {
  const { session, calls } = fixture(t, ({ path }) => {
    if (path === '/v1/auth/redeem') throw new TypeError('connection closed')
    return reply(404)
  })
  await assert.rejects(session.login(grant), error => error === 'centerOffline')
  assert.equal(session.registrationPending.value, false)
  assert.deepEqual(calls.map(call => call.path), ['/v1/auth/redeem', '/v1/auth/registration/get'])
})
