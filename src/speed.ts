import { size as formatSize } from './i18n'

interface Sample {
  at: number
  bytes: number
}

export interface SpeedStats {
  bytesPerSec: number
  speedText: string
  etaSeconds: number | null
}

export function createSpeedTracker(windowMs = 2600) {
  let samples: Sample[] = []
  let key = ''

  function reset(nextKey = '') {
    samples = []
    key = nextKey
  }

  function update(transferKey: string, done: number, total: number): SpeedStats {
    const now = performance.now()
    if (transferKey !== key || (samples.length && done < samples[samples.length - 1]!.bytes)) {
      reset(transferKey)
    }
    if (!samples.length || done > samples[samples.length - 1]!.bytes) {
      samples.push({ at: now, bytes: done })
    }
    const cutoff = now - windowMs
    while (samples.length > 2 && samples[0]!.at < cutoff) {
      samples.shift()
    }
    if (samples.length < 2) {
      return { bytesPerSec: 0, speedText: '', etaSeconds: null }
    }
    const first = samples[0]!
    const last = samples[samples.length - 1]!
    const dt = (last.at - first.at) / 1000
    const db = last.bytes - first.bytes
    if (dt < 0.25 || db <= 0) {
      return { bytesPerSec: 0, speedText: '', etaSeconds: null }
    }
    const bps = db / dt
    const remaining = Math.max(0, total - done)
    const eta = bps > 0 ? Math.ceil(remaining / bps) : null
    return {
      bytesPerSec: bps,
      speedText: `${formatSize(bps)}/s`,
      etaSeconds: eta,
    }
  }

  return { reset, update }
}
