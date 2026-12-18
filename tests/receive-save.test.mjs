import { test } from 'node:test'
import assert from 'node:assert/strict'
import { setTimeout as sleep } from 'node:timers/promises'
import { useIncomingBatch, incomingReceipts } from '../src/composables/useIncomingBatch.ts'
import { sendOutcome } from '../src/utils/sendOutcome.ts'
import { saveFiles } from '../src/web/saveFiles.ts'

function mockValue(t, key, value) {
  const existing = Object.getOwnPropertyDescriptor(globalThis, key)
  Object.defineProperty(globalThis, key, { configurable: true, value })
  t.after(() => {
    if (existing) Object.defineProperty(globalThis, key, existing)
    else delete globalThis[key]
  })
}

function photo(peer, id, count, index) {
  return {
    id: [peer,id,index].join('/'), peer, incoming: true, status: 'done',
    name: index + '.jpg', size: 10,
    batch: { id, count, index, kind: 'image', totalBytes: count * 10, offsetBytes: (index - 1) * 10 },
  }
}
function group(peer,id,count) {
  return Array.from({length: count}, (_,i) => photo(peer,id,count,i+1))
}
const received = job => ({
  jobId: job.id, peerId: job.peer, size: job.size, fileName: job.name, batch: job.batch,
})

test('3 then 9 photos completed between desktop polls, no stale replay or duplicate events', t => {
  mockValue(t,'window',{setTimeout,clearTimeout})
  const ledger = useIncomingBatch(30)
  const outcomes = []
  const receipts = incomingReceipts(job => {
    const done = ledger.finishItem(received(job), () => assert.fail('stale timeout'))
    if (done) outcomes.push([done.outcomeCount,done.totalBytes])
  })
  const prior = group('a','old',4)
  receipts.sync(prior.toReversed())
  const first = group('a','first',3)
  receipts.sync(first.toReversed())
  const next = group('a','next',9)
  next.slice(0,4).forEach(job => receipts.accept(job))
  const recent = [...next.toReversed(), ...first.toReversed()]
  receipts.sync(recent)
  receipts.sync(recent)
  receipts.accept(next.at(-1))
  assert.deepEqual(outcomes, [[3,30],[9,90]])
  assert.equal(ledger.state.value, undefined)
})

test('the highest index can arrive first without ending a parallel batch', t => {
  mockValue(t, 'window', { setTimeout, clearTimeout })
  const ledger = useIncomingBatch()
  const [a,b,c] = group('a','parallel',3)
  const finish = job => ledger.finishItem(received(job), () => assert.fail('stale timeout'))
  assert.equal(finish(c), null)
  assert.equal(finish(b), null)
  assert.equal(finish(b), null)
  assert.equal(finish(a).outcomeCount, 3)
  assert.equal(ledger.state.value, undefined)
})

test('slow pauses, retries and interleaved peers count only distinct saved indices', async t => {
  mockValue(t,'window',{setTimeout,clearTimeout})
  const ledger = useIncomingBatch(12)
  const outcomes = []
  const finish = (job, success = true) =>
    ledger.finishItem(received(job), value => outcomes.push(value.outcomeCount), success)
  const [one,two,three] = group('a','common',3)
  finish(one)
  await sleep(28)
  assert.deepEqual(outcomes,[1])
  finish(one)
  const other = group('b','common',2)
  finish(other[0])
  ledger.start('a',two.name,two.batch)
  finish(two)
  assert.equal(finish(other[1]).outcomeCount,2)
  assert.equal(finish(three).outcomeCount,3)
  const items = group('a','partial',9)
  const results = items.map((item,i) => finish(item, i !== 1 && i !== 8))
  assert.equal(results.at(-1).outcomeCount,7)
  assert.equal(results.at(-1).expectedCount,9)
  assert.equal(results.at(-1).totalBytes,70)
  assert.equal(finish(items[1]).outcomeCount,8)
  assert.equal(finish(items[8]).outcomeCount,9)
  assert.equal(finish(items[8]).outcomeCount,9)
  ledger.reset()
  await sleep(26)
  assert.deepEqual(outcomes,[1])
})

test('sender partial result never counts denied, cancelled or failed items as saved', () => {
  const items = ['done','denied','cancelled','failed','done'].map(status => ({name: 'a',size:7,status}))
  const result = sendOutcome({items})
  assert.equal(result.mode,'failed')
  assert.equal(result.expectedCount,5)
  assert.equal(result.outcomeCount,2)
  assert.equal(result.totalBytes,14)
  assert.equal(result.canRetry,true)
})

test('iPhone shares files in the original user gesture, with MIME types and unique names', async t => {
  const calls = []
  mockValue(t,'navigator', {userAgent:'iPhone',canShare: () => true, share: data => calls.push(data)})
  const blob = new Blob(['body'])
  const image = { name: '测试.png', blob, url:'blob:test' }
  const sharing = saveFiles([image, image, { ...image, name:'3.HEIC' }])
  assert.equal(calls.length,1)
  assert.deepEqual(Object.keys(calls[0]),['files'])
  assert.deepEqual(calls[0].files.map(f => [f.name,f.type]), [
    ['测试.png','image/png'],['测试 (1).png','image/png'],['3.HEIC','image/heic'],
  ])
  await sharing
  await saveFiles([{ ...image, name:'report.pdf'}])
  assert.equal(calls[1].files[0].type,'application/pdf')
  assert.equal(await calls[1].files[0].text(),'body')
})

test('dismissed shares do not download again, unsupported groups preserve individual downloads', async t => {
  const links = []
  mockValue(t,'document',{
    body: {append() {}},
    createElement: () => ({ click(){ links.push(this.download) }, remove(){} }),
  })
  const nav = { userAgent:'iPhone', canShare: () => true,
    share: async () => { throw new DOMException('Cancelled','AbortError') } }
  mockValue(t,'navigator',nav)
  const file = { name: 'sample.zip', url:'blob:zip', blob: new Blob(['sample']) }
  await saveFiles([file])
  assert.deepEqual(links,[])
  nav.canShare = () => false
  assert.equal(await saveFiles([file,file]),'individual')
  assert.deepEqual(links,[])
  await saveFiles([file])
  assert.deepEqual(links,['sample.zip'])
})
