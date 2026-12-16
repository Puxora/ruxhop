import type { Batch } from '../account'

export function sendOutcome(batch: Batch) {
  const failed = batch.items.find(item => item.status === 'failed')
  const denied = batch.items.find(item => item.status === 'denied')
  const cancelled = batch.items.find(item => item.status === 'cancelled')
  const issue = failed || denied || cancelled
  const saved = batch.items.filter(item => item.status === 'done')
  const last = saved.at(-1)
  if (!issue && !last) return undefined
  return {
    mode: failed ? 'failed' as const : denied ? 'denied' as const : cancelled ? 'cancelled' as const : 'done' as const,
    fileName: (issue || last)?.name,
    errorCode: issue?.error || issue?.status,
    canRetry: Boolean(failed || cancelled),
    totalBytes: saved.reduce((size, item) => size + (item.size || 0), 0),
    outcomeCount: saved.length,
    expectedCount: batch.items.length,
    outcomeKind: batch.kind,
  }
}
