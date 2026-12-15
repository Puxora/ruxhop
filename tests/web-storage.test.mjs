import assert from 'node:assert/strict'
import test from 'node:test'
import { openReceiveSink, MEMORY_FALLBACK_LIMIT } from '../src/web/storage.ts'

test('memory fallback sink streams chunks, supports slice reads, and commits a blob URL', async () => {
  let completed
  const sink = await openReceiveSink('test-key', 10, (res) => {
    completed = res
  })
  assert.equal(sink.offset, 0)
  await sink.write(new Uint8Array([1, 2, 3, 4]))
  await sink.write(new Uint8Array([5, 6, 7, 8, 9, 10]))
  await sink.closeWriter()

  const head = await sink.read(0, 4)
  const tail = await sink.read(4, 6)
  assert.deepEqual([...head], [1, 2, 3, 4])
  assert.deepEqual([...tail], [5, 6, 7, 8, 9, 10])

  await sink.commit()
  assert.ok(completed)
  assert.equal(completed.opfs, false)
  assert.ok(completed.url.startsWith('blob:'))
  await completed.cleanup()
})

test('memory fallback sink rejects files above the safe RAM limit', async () => {
  await assert.rejects(
    () => openReceiveSink('too-big', MEMORY_FALLBACK_LIMIT + 1, () => {}),
    (err) => err === 'limit',
  )
})
