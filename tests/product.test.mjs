import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { decodeGrant, encodeGrant, INVITATION_PREFIX } from '../src/account.ts'

import { sendOutcome } from '../src/utils/sendOutcome.ts'
import {
  accountLabelFor, accountProviderFor, accountProviders, enabledProviders, isAuthorizationTarget, legacyProviders,
  linkedProviders,
} from '../src/pool/providers.ts'

test('Google is opt-in and authorization stays on the selected provider', () => {
  assert.deepEqual(enabledProviders({}), [])
  assert.deepEqual(enabledProviders({ github: true, google: false }), ['github'])
  assert.deepEqual(enabledProviders({ google: true, future: true }), ['google'])
  assert.deepEqual(enabledProviders({ google: true, github: true, linuxdo: true }), ['linuxdo', 'github', 'google'])
  assert.equal(legacyProviders.includes('google'), false)
  const google = new URL('https://accounts.google.com/o/oauth2/v2/auth?response_type=code')
  assert.ok(isAuthorizationTarget('google', google))
  assert.equal(isAuthorizationTarget('github', google), false)
  assert.equal(isAuthorizationTarget('google', new URL('https://github.com/login/oauth/authorize')), false)
  assert.equal(isAuthorizationTarget('google', new URL('https://accounts.google.com/other')), false)
  assert.equal(isAuthorizationTarget('google', new URL('https://accounts.google.com.example.org/o/oauth2/v2/auth')), false)
})

test('Google account name and icon follow the current login on linked accounts', () => {
  assert.deepEqual(accountProviders({ github: true, google: false }), ['github', 'google'])
  assert.deepEqual(accountProviders({ google: false }), ['google'])
  assert.deepEqual(accountProviders(undefined), [])
  assert.deepEqual(linkedProviders({ linuxdo: false, github: false, google: true }), ['google'])
  assert.deepEqual(linkedProviders({ linuxdo: false, github: false, google: false }), [])
  assert.deepEqual(linkedProviders(undefined), [])
  const center = {
    account: 'user-0123456789abcdef0123',
    identities: { google: '  Alex  ' },
    providers: { linuxdo: true, github: true, google: true },
  }
  assert.equal(accountProviderFor(center), 'google')
  assert.equal(accountLabelFor(center, id => id), 'Alex')
  const noName = { ...center, identities: {}, providers: { google: true } }
  for (const locale of ['zh-CN', 'en-US']) {
    const auth = readJson(`src/i18n/${locale}/messages.json`).auth
    assert.equal(auth.linuxdo, 'LINUX DO')
    assert.equal(accountLabelFor(noName, id => auth[id]), 'Google')
  }
  assert.equal(accountLabelFor({ ...noName, account: 'local' }, id => id), 'local')
})

test('distinguish peer refusal, old peers and user cancellation', () => {
  const denied = { name: 'file', status: 'denied', size: 4 }
  for (const code of ['notAllowed', 'declined', 'manualOnly', 'receiveOff', 'noResponse', 'noSpace', 'tooLarge', undefined]) {
    const result = sendOutcome({ items: [{ ...denied, error: code }] })
    assert.equal(result.mode, 'denied')
    assert.equal(result.errorCode, code || 'denied')
    assert.equal(result.canRetry, false)
    if (code) for (const locale of ['zh-CN', 'en-US']) assert.ok(readJson(`src/i18n/${locale}/messages.json`)[code])
  }
  assert.equal(sendOutcome({ items: [{ ...denied, status: 'cancelled' }] }).mode, 'cancelled')
})

function readJson(file) {
  return JSON.parse(readFileSync(new URL('../' + file, import.meta.url), 'utf8'))
}

test('the release version agrees across the CLI, desktop, web, iOS and device center', () => {
  const read = (file) => readFileSync(new URL('../' + file, import.meta.url), 'utf8')
  const version = readJson('package.json').version
  const lock = readJson('package-lock.json')
  assert.equal(lock.version, version)
  assert.equal(lock.packages[''].version, version)
  assert.equal(readJson('src-tauri/tauri.conf.json').version, version)
  assert.equal(read('Cargo.toml').match(/\[workspace\.package\]\s+version\s*=\s*"([^"]+)"/)?.[1], version)
  for (const name of ['cli', 'client', 'core', 'web', 'wire']) {
    assert.match(read(`crates/${name}/Cargo.toml`), /^version\.workspace\s*=\s*true/m)
  }
  assert.match(read('src-tauri/Cargo.toml'), /^version\.workspace\s*=\s*true/m)
  assert.equal(read('ios/project.yml').match(/MARKETING_VERSION:\s*"([^"]+)"/)?.[1], version)
  assert.equal(read('center/pyproject.toml').match(/^version\s*=\s*"([^"]+)"/m)?.[1], version)
  for (const locale of ['zh-CN', 'en-US']) {
    assert.equal(readJson(`src/i18n/${locale}/messages.json`).buildVersion, 'v' + version)
  }
})

test('desktop, installable web app and localized system menus use the same name', () => {
  const app = readJson('src-tauri/tauri.conf.json')
  const web = readJson('public/manifest.webmanifest')
  const name = app.productName
  assert.equal(name, 'RuxHop')
  assert.equal(app.app.windows[0].title, name)
  assert.equal(web.name, name)
  assert.equal(web.short_name, name)
  for (const locale of ['zh-CN', 'en-US']) {
    const messages = readJson('src/i18n/' + locale + '/messages.json')
    const tray = readJson('src/i18n/' + locale + '/tray.json')
    assert.equal(messages.title, name)
    for (const label of [tray.show, tray.quit, messages.contextMenuLabel]) {
      assert.ok(label.includes(name), label)
    }
  }
})

test('one-time login grants cannot be confused with device invitations or another app', () => {
  const token = 'ab'.repeat(32)
  const url = 'https://example.org'
  const grant = encodeGrant(url + '/invite', token)
  assert.ok(grant.startsWith('ruxhop:login:1:'))
  assert.deepEqual(decodeGrant(grant), { url, token })
  for (const prefix of [INVITATION_PREFIX, 'other:login:1:']) {
    assert.throws(() => decodeGrant(grant.replace('ruxhop:login:1:', prefix)))
  }
})
