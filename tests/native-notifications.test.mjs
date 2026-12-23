import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { createI18n } from 'vue-i18n'
import { notificationLabels } from '../src/utils/notificationLabels.ts'

for (const locale of ['zh-CN', 'en-US']) {
  test('native notifications retain their placeholders after Vue translation in ' + locale, () => {
    const tray = JSON.parse(readFileSync(new URL('../src/i18n/' + locale + '/tray.json', import.meta.url), 'utf8'))
    const i18n = createI18n({ legacy: false, locale, messages: { [locale]: { tray } } })

    assert.deepEqual(notificationLabels(i18n.global.t), {
      notifyIncomingRequest: tray.notifyIncomingRequest,
      notifyJoinRequest: tray.notifyJoinRequest,
      notifyFileReceived: tray.notifyFileReceived,
      notifyFilesReceived: tray.notifyFilesReceived,
    })
  })
}
