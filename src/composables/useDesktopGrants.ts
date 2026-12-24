import { watch } from 'vue'
import type { Center, ConnectionInvite } from '../account'

export const GRANT_REFRESH_LEAD = 20
const RETRY_DELAYS = [750, 1500, 3000, 6000, 12000]

// Bound the IPC round trip, including dispatch before the native HTTP deadline.
async function requestCode(request: () => Promise<ConnectionInvite>) {
  let timer!: ReturnType<typeof setTimeout>
  const timeout = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject('centerTimeout'), 24_000)
  })
  try {
    return await Promise.race([request(), timeout])
  } finally {
    clearTimeout(timer)
  }
}

export function grantRetryDelay(error: unknown, attempt: number) {
  if (error === 'rate') return 30_000
  if (error === 'busy' || error === 'centerConnect' || error === 'centerTimeout' || error === 'centerOffline') {
    return RETRY_DELAYS[Math.min(attempt, RETRY_DELAYS.length - 1)]
  }
  return undefined
}

export function activeCenter(center?: Center) {
  return center?.blocked ? undefined : center
}

interface GrantView {
  center?: Center
  internet?: boolean
  devices: { id: string; guest?: boolean }[]
}

// Owned by the desktop session, not a page. The center replaces the issuer's
// previous single-use code on each successful creation, including lost replies.
export function useDesktopGrants(view: () => GrantView | undefined, request: () => Promise<ConnectionInvite>) {
  let cached: ConnectionInvite | undefined
  let pending: Promise<ConnectionInvite> | undefined
  let generation = 0

  function clear() {
    generation++
    cached = undefined
    pending = undefined
  }

  const center = () => activeCenter(view()?.center)
  watch([() => center()?.url, () => center()?.account, () => center()?.temporary, () => view()?.internet], clear, { flush: 'sync' })
  watch(() => view()?.devices, (devices, previous) => {
    if (!cached || !previous || !devices) return
    // A newly registered device may have redeemed the code.
    const known = new Set(previous.filter(d => !d.guest).map(d => d.id))
    if (devices.some(d => !d.guest && !known.has(d.id))) clear()
  }, { flush: 'sync' })

  function issue(fresh = false): Promise<ConnectionInvite> {
    const current = center()
    if (!current || current.temporary) return Promise.reject('removed')
    if (pending) return pending
    if (!fresh && cached && cached.expires > Date.now() / 1000 + GRANT_REFRESH_LEAD) {
      return Promise.resolve(cached)
    }
    const previous = cached
    cached = undefined
    const version = generation
    pending = requestCode(request).then(next => {
      if (version !== generation) throw 'removed'
      if (!/^[0-9]{9}$/.test(next?.code) || !Number.isFinite(next.expires)) throw 'invalid'
      if (next.expires <= Date.now() / 1000) throw 'expired'
      cached = next
      return next
    }).catch(error => {
      // A connect failure precedes transmission. On timeout the old code may
      // already have been replaced, so it cannot be presented again.
      if (version === generation && error === 'centerConnect') cached = previous
      throw error
    }).finally(() => {
      if (version === generation) pending = undefined
    })
    return pending
  }

  return { issue, clear }
}
