import type { Batch } from '../account'

export function sendOutcome(batch: Batch) {
  const failed = batch.items.find(item => item.status === 'failed')
  const stopped = batch.items.find(item => ['cancelled', 'denied'].includes(item.status))
  const saved = batch.items.filter(item => item.status === 'done')
  const last = saved.at(-1)
  if (!failed && !stopped && !last) return undefined
  return {
    mode: failed ? 'failed' as const : stopped ? 'cancelled' as const : 'done' as const,
    fileName: (failed || stopped || last)?.name,
    errorCode: failed?.error || stopped?.status,
    canRetry: Boolean(failed || batch.items.some(item => item.status === 'cancelled')),
    totalBytes: saved.reduce((size, item) => size + (item.size || 0), 0),
    outcomeCount: saved.length,
    expectedCount: batch.items.length,
    outcomeKind: batch.kind,
  }
}
