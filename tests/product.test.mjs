import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { decodeGrant, encodeGrant, INVITATION_PREFIX } from '../src/account.ts'

function readJson(file) {
  return JSON.parse(readFileSync(new URL('../' + file, import.meta.url), 'utf8'))
}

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
