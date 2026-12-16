import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { decodeGrant, encodeGrant, INVITATION_PREFIX } from '../src/account.ts'

import { sendOutcome } from '../src/utils/sendOutcome.ts'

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
