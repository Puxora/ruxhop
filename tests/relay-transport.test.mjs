import assert from 'node:assert/strict'
import test from 'node:test'
import { readFileSync } from 'node:fs'
import { browserRelayUrl, relayRequest, relaySocket } from '../src/web/relayTransport.ts'

const host = 'aps1-1.relay.n0.iroh.link'

test('normalize only the final DNS dot and leave the URL suffix unchanged', () => {
  for (const scheme of ['wss', 'https']) {
    for (const suffix of ['/ping', ':8443/relay?auth=a%2Bb%3D#frag', '/relay', '']) {
      const clean = scheme + '://' + host + suffix
      assert.equal(browserRelayUrl(scheme + '://' + host + '.' + suffix), clean)
      assert.equal(browserRelayUrl(clean), clean)
    }
  }
})

test('leave unrelated DNS, custom relays, credentials and request data alone', () => {
  for (const url of [
    'https://dns.iroh.link/pkarr/key',
    'https://relay.example.org./ping',
    'https://127.0.0.1:8443/relay',
    'wss://' + host + '.example.org/relay',
    'wss://' + host + '.@example.org/relay',
    'wss://other.' + host + './relay',
    'https://example.org/?url=https://' + host + './',
    'http://' + host + './ping',
    'ws://' + host + './relay',
  ]) assert.equal(browserRelayUrl(url), url)
})

test('keep fetch options and WebSocket protocol order', (t) => {
  const req = relayRequest('https://' + host + './ping', { cache: 'no-store' })
  assert.equal(req.url, 'https://' + host + '/ping')
  assert.equal(req.cache, 'no-store')
  const protocols = ['iroh-relay-v3', 'iroh-relay-v2']
  const capture = t.mock.method(globalThis, 'WebSocket', class FakeSocket {})
  relaySocket('wss://' + host + './relay', protocols)
  assert.deepEqual(capture.mock.calls[0].arguments, ['wss://' + host + '/relay', protocols])
})

test('both locales preserve desktop join and have guest stage and error labels', () => {
  for (const locale of ['zh-CN', 'en-US']) {
    const path = new URL('../src/i18n/' + locale + '/messages.json', import.meta.url)
    const messages = JSON.parse(readFileSync(path, 'utf8'))
    assert.equal(typeof messages.join, 'string')
    for (const step of ['guestModule', 'guestInit', 'guestLookup', 'guestConnect', 'guestApproval']) {
      assert.ok(messages.joinStep[step])
      assert.ok(messages.error[step])
    }
  }
})
