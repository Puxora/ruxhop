import type { Batch } from '../account'
import type { Job } from '../desktop'

export function batchJobs(batch: Batch, jobs: Job[]) {
  return jobs.filter(job => !job.incoming && job.peer === batch.peer && job.batch?.id === batch.id)
}

export function summarizeBatch(batch: Batch, jobs: Job[]) {
  const active = batchJobs(batch, jobs)
  const files = batch.items
  const saved = files.filter(item => item.status === 'done')
  const completed = saved.reduce((sum, item) => sum + (item.size ?? 0), 0)
  const pending = active.filter(job => files[(job.batch?.index ?? 0) - 1]?.status === 'sending')
  const sent = pending.reduce((sum, job) => sum + (job.status === 'hashing' ? 0 : job.done), 0)
    + files.reduce((sum, item) => sum + (item.status === 'sending' && item.phase !== 'hashing' ? item.progress || 0 : 0), 0)
  const total = files.reduce((sum, item) => sum + (item.size ?? 0), 0)
  const totalBytes = Math.max(total, batch.totalBytes ?? 0, completed + sent)
  const doneBytes = Math.min(totalBytes, completed + sent)
  return {
    id: batch.id, kind: batch.kind, count: files.length,
    index: Math.min(saved.length + 1, files.length),
    active: files.filter(item => item.status === 'sending').length, saved: saved.length, doneBytes, totalBytes,
    percent: totalBytes ? Math.floor(doneBytes * 100 / totalBytes) : 0,
  }
}

export function incomingBytes(job: Job, jobs: Job[], recent: Job[]) {
  const batch = job.batch
  if (!batch) return job.done
  const match = (other: Job) => other.incoming && other.peer === job.peer && other.batch?.id === batch.id
  const completed = new Map<number, number>()
  for (const file of recent.filter(match)) {
    if (file.status === 'done' && file.batch) completed.set(file.batch.index, file.size)
  }
  const known = [...completed.values()].reduce((sum, n) => sum + n, 0)
  const active = jobs.filter(match)
  const offset = Math.max(known, ...active.map(item => item.batch?.offsetBytes || 0))
  return offset + active.reduce((sum, item) => sum + item.done, 0)
}
