import { test } from 'node:test'
import assert from 'node:assert/strict'
import { setImmediate as tick } from 'node:timers/promises'
import { ref } from 'vue'
import { useBatch } from '../src/web/batch.ts'
import { summarizeBatch } from '../src/utils/transfers.ts'

function harness(t) {
  const selected = ref('A')
  const records = []
  const active = new Map()
  const uploads = []
  const scheduler = useBatch(() => selected.value, result => records.push(result))
  const endpoint = {
    async send_file_to(peer, name, size, read, raw) {
      const info = JSON.parse(raw)
      const key = info.id + ':' + info.index
      assert.equal(active.has(key), false)
      const done = new Promise((resolve, reject) => {
        const job = { peer, name, size, key, info, read, resolve, reject }
        uploads.push(job)
        active.set(key, job)
      })
      try { await done } finally { active.delete(key) }
    },
    cancel_file(key) { active.get(key)?.reject('cancelled') },
  }
  const files = (n) => Array.from({ length: n }, (_, i) => new File(['abcdefghij'], i + '.txt'))
  globalThis.window = { setTimeout }
  t.after(() => {
    scheduler.resetBatches()
    delete globalThis.window
  })
  return { endpoint, selected, scheduler, files, uploads, active, records }
}

test('progress, individual cancellation and retry stay with the original device and index', async t => {
  const { endpoint, selected, scheduler, files, uploads, active, records } = harness(t)
  const first = scheduler.send(endpoint, 'A', files(4))
  await tick()
  assert.equal(active.size, 2)
  await assert.rejects(scheduler.send(endpoint, 'A', files(1)), e => e === 'busy')
  const group = scheduler.batch.value
  selected.value = 'B'
  const second = scheduler.send(endpoint, 'B', files(1))
  await tick()
  assert.equal(active.size, 3)
  const [one, two, other] = uploads
  assert.deepEqual([...await one.read(3, 2)], [100, 101])
  scheduler.touchProgress(one.key, 8, 'hashing')
  scheduler.touchProgress(two.key, 5, 'sending')
  scheduler.touchProgress(other.key, 9, 'sending')
  assert.equal(scheduler.progress.value, 9)
  assert.equal(summarizeBatch(group, []).doneBytes, 5)
  scheduler.cancelItem(group.id, 3)
  scheduler.cancelItem(group.id, 0)
  await tick()
  assert.equal(uploads.at(-1).info.index, 3)
  uploads.at(-1).resolve()
  two.resolve()
  await first
  assert.equal(scheduler.batch.value.running, true)
  assert.deepEqual(group.items.map(item => item.status), ['cancelled', 'done', 'done', 'cancelled'])
  assert.equal(summarizeBatch(group, []).doneBytes, 20)
  const retry = scheduler.send(endpoint, 'A')
  await tick()
  assert.deepEqual(uploads.slice(-2).map(item => item.info.index), [1,4])
  assert.equal(uploads.at(-1).info.offsetBytes, 20)
  for (const upload of active.values()) upload.resolve()
  await Promise.all([retry, second])
  assert.equal(records.filter(r => r.peer === 'B').length, 1)
  assert.equal(summarizeBatch(group, []).percent, 100)
  assert.equal(scheduler.busy.value, false)
})

test('total concurrent streams stay bounded and a cancelled batch cannot block other peers', async t => {
  const { endpoint, scheduler, files, active } = harness(t)
  const pending = ['A','B','C','D'].map(id => scheduler.send(endpoint, id, files(4)))
  await tick()
  assert.equal(active.size, 6)
  scheduler.stop(scheduler.batch.value.id)
  await tick()
  assert.equal(active.size, 6)
  assert.equal([...active.values()].filter(f => f.peer === 'D').length, 2)
  scheduler.resetBatches()
  await Promise.all(pending)
  assert.equal(active.size, 0)
  assert.equal(scheduler.batches.value.length, 0)
})

test('a serial browser sink and a same-name pair are never overlapped', async t => {
  const { endpoint, scheduler, files, active, uploads } = harness(t)
  const [file] = files(1)
  const sends = [
    scheduler.send(endpoint, 'A', files(2), 1),
    scheduler.send(endpoint, 'B', [file, file]),
  ]
  await tick()
  assert.equal(active.size, 2)
  for (const entry of active.values()) entry.reject('denied')
  await tick()
  assert.equal(active.size, 2)
  assert.equal(uploads[2].info.offsetBytes, 0)
  for (const entry of active.values()) entry.resolve()
  await Promise.all(sends)
  assert.deepEqual(scheduler.batch.value.items.map(item => item.status), ['denied','done'])
})
