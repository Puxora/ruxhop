// Optional smoke test for a disposable local Docker project with a pre-created account.
// Run after "npm run build". It never reads desktop identities or the OS clipboard.
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { setTimeout as delay } from 'node:timers/promises'
import { randomBytes } from 'node:crypto'
import test from 'node:test'

const password = process.env.RUXHOP_QA_PASSWORD
const origin = 'http://127.0.0.1:' + Number(process.env.RUXHOP_PORT || 8096)
const assets = new URL('../dist/assets/', import.meta.url)

async function post(key, action, args) {
  const path = '/v1/' + action
  const body = JSON.stringify({ nonce: randomBytes(16).toString('hex'), time: Math.floor(Date.now() / 1000), ...args })
  const packet = { id: key.id, signature: key.sign(path, body), body }
  const res = await fetch(origin + path, {
    method: 'POST', redirect: 'error', headers: { 'content-type': 'application/json' },
    body: JSON.stringify(packet), signal: AbortSignal.timeout(5000),
  })
  const result = await res.json()
  assert.equal(result.code, 0, result.message)
  return result.data
}

async function loadWeb() {
  globalThis.self = globalThis
  const files = readdirSync(assets)
  const js = files.find(name => /^ruxhop_web-.*\.js$/.test(name))
  const wasm = files.find(name => /^ruxhop_web_bg-.*\.wasm$/.test(name))
  const api = await import(new URL(js, assets))
  await api.default({ module_or_path: readFileSync(new URL(wasm, assets)) })
  return api
}

test('only account endpoints can sign a relay preference change', async (t) => {
  const api = await loadWeb()
  const seed = randomBytes(32)
  const login = new api.LoginKey(new Uint8Array(seed))
  t.after(() => login.free())
  const endpoint = await api.account(seed, () => {}, origin)
  t.after(() => endpoint.close())
  const path = '/v1/pool/preference/update'
  const body = JSON.stringify({ community: true })
  assert.throws(() => login.sign(path, body), e => e === 'denied')
  assert.throws(() => endpoint.sign('/v1/pool/node/update', body), e => e === 'denied')
  assert.match(endpoint.sign(path, body), /^[a-f0-9]{128}$/)
  const link = '/v1/oauth/link/confirm'
  assert.throws(() => login.sign(link, body), e => e === 'denied')
  assert.match(endpoint.sign(link, body), /^[a-f0-9]{128}$/)
})

test('private relay admission, delivery, cancellation and connection reuse', {
  skip: !password, timeout: 45000,
}, async (t) => {
  const api = await loadWeb()
  const sockets = []
  const Native = globalThis.WebSocket
  t.mock.method(globalThis, 'WebSocket', class extends Native {
    constructor(url, protocols) {
      assert.equal(new URL(url).host, new URL(origin).host)
      super(url, protocols)
      sockets.push(this)
    }
  })
  const endpoints = []
  const signers = []
  const events = []
  let output, received, cancelAt, receivedCancel, busyClipboardAt, busyClipboardReceived
  let cancelOnChunk = false
  let sender
  const handle = (raw) => {
    const msg = JSON.parse(raw)
    events.push(msg)
    if (msg.type === 'clipboard' && msg.text === 'busy') busyClipboardReceived = performance.now()
    if (msg.type === 'recvEnded') receivedCancel = performance.now()
    if (msg.type !== 'offer') return
    output = new Uint8Array(msg.file.size)
    received = 0
    return {
      offset: 0,
      async write(buf) {
        output.set(buf, received)
        received += buf.length
        if (cancelOnChunk && !cancelAt) {
          busyClipboardAt = performance.now()
          void sender.send_clipboard(endpoints[1].id, 'text/plain', new TextEncoder().encode('busy'))
          cancelAt = performance.now()
          sender.cancel()
          await delay(5)
        }
      },
      read: (p,n) => output.slice(p, p+n),
      closeWriter() {}, pause() {}, commit() {}, discard() {},
    }
  }
  t.after(async () => {
    await Promise.allSettled(endpoints.map(e => e.close()))
    for (const { key, registration } of signers) {
      try { await post(key, 'device/remove', { registration, target: key.id }) }
      finally { key.free() }
    }
  })
  for (const name of ['qa-source','qa-sink']) {
    const seed = randomBytes(32)
    const key = new api.LoginKey(new Uint8Array(seed))
    const data = await post(key, 'auth/login', {
      username: process.env.RUXHOP_QA_USER || 'timing', password, name, kind:'web', remember: false,
    })
    signers.push({ key, registration: data.registration })
    assert.equal(data.relay, 'same-origin')
    const ep = await api.account(seed, handle, origin)
    endpoints.push(ep)
    assert.equal(ep.id, key.id)
  }
  sender = endpoints[0]
  const receiver = endpoints[1]
  const until = Math.floor(Date.now()/1000)+90
  for (const e of endpoints) e.authorize(JSON.stringify({[sender.id]:until,[receiver.id]:until}))
  await delay(500)
  const sendText = (text) => sender.send_clipboard(receiver.id,'text/plain', new TextEncoder().encode(text))
  await sendText('ready')
  assert.ok(events.some(m => m.text === 'ready'))
  const count = sockets.length
  const started = performance.now()
  const bytes = randomBytes(1572864)
  await sender.send_file_to(receiver.id, 'sample.bin', bytes.length, (p,n)=>new Uint8Array(bytes.subarray(p,p+n)))
  const elapsed = performance.now() - started
  assert.deepEqual(output, new Uint8Array(bytes))
  assert.ok(events.some(m => m.type === 'recvDone'))
  const firstReceipt = events.findIndex(m => m.type === 'recvProgress' && m.done > 0)
  const firstSenderUpdate = events.findIndex(m => m.type === 'progress' && m.phase === 'sending' && m.done > 0)
  assert.ok(firstReceipt >= 0 && firstSenderUpdate > firstReceipt)
  await delay(150)
  cancelOnChunk = true
  await assert.rejects(sender.send_file_to(receiver.id, 'cancel.bin', 4194304, (_,n)=>new Uint8Array(n)), e=>e==='cancelled')
  for (let i=0; i<300 && (!receivedCancel || !busyClipboardReceived); i++) await delay(20)
  assert.ok(events.some(m=>m.type==='recvEnded' && m.status==='cancelled'))
  assert.ok(busyClipboardReceived)
  await sendText('after-cancel')
  assert.ok(events.some(m=>m.text==='after-cancel'))
  assert.equal(sockets.length, count)
  assert.ok(sockets.every(s=>s.readyState===Native.OPEN))
  t.diagnostic(JSON.stringify({fileMs:Math.round(elapsed), clipboardMs: Math.round(busyClipboardReceived-busyClipboardAt), cancelMs:Math.round(receivedCancel-cancelAt), sockets:count}))
})
