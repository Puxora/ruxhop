import test from 'node:test'
import assert from 'node:assert/strict'
import { formatReleaseDate, parseReleaseNotes } from '../src/utils/releaseNotes.ts'

test('filters bilingual paragraphs by locale and strips Full Changelog URL', () => {
  const notes = [
    'Apple 芯片和 Intel 均提供 DMG。macOS 预览包使用 ad hoc 签名，Android ARM64 预览 APK 使用调试签名。',
    '',
    'DMG downloads are available for Apple Silicon and Intel. macOS previews are ad hoc signed, and the Android ARM64 preview APK is debug signed.',
    '',
    '**Full Changelog**: https://github.com/Puxora/ruxhop/compare/v0.5.5...v0.5.6',
  ].join('\n')

  const zh = parseReleaseNotes(notes, 'zh-CN')
  assert.equal(zh.length, 1)
  assert.equal(zh[0].type, 'paragraph')
  assert.match(zh[0].tokens.map((t) => t.value).join(''), /Apple 芯片/)

  const en = parseReleaseNotes(notes, 'en-US')
  assert.equal(en.length, 1)
  assert.equal(en[0].type, 'paragraph')
  assert.match(en[0].tokens.map((t) => t.value).join(''), /DMG downloads are available/)
})

test('extracts section by ## English heading and parses lists, bold, and code', () => {
  const notes = [
    '[English](#english) · [下载与安装](#下载与安装)',
    '',
    '## 主要功能',
    '- **9 位连接码**：支持 `ruxhop group invite` 快速配对。',
    '- **剪贴板互传**：支持文字和图片。',
    '',
    '## English',
    '### What is new',
    '- **9-digit codes**: Pair with `ruxhop group invite` in seconds.',
    '',
    '## 下载与安装',
    '| 平台 | 链接 |',
  ].join('\n')

  const zh = parseReleaseNotes(notes, 'zh-CN')
  assert.equal(zh[0].type, 'heading')
  assert.equal(zh[0].text, '主要功能')
  assert.equal(zh[1].type, 'list')
  assert.equal(zh[1].items.length, 2)
  assert.deepEqual(zh[1].items[0][0], { type: 'strong', value: '9 位连接码' })
  assert.ok(zh[1].items[0].some((t) => t.type === 'code' && t.value === 'ruxhop group invite'))

  const en = parseReleaseNotes(notes, 'en-US')
  assert.equal(en[0].type, 'heading')
  assert.equal(en[0].text, 'What is new')
  assert.equal(en[1].type, 'list')
  assert.equal(en[1].items.length, 1)
})

test('handles empty notes and formats release dates safely', () => {
  assert.deepEqual(parseReleaseNotes('', 'zh-CN'), [])
  assert.equal(formatReleaseDate('not-a-date', 'zh-CN'), '')
  assert.ok(formatReleaseDate('2026-12-22T15:39:11Z', 'zh-CN').includes('2026'))
})
