import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import type { Credentials, Center, LinkProof } from '../account'
import type { Guest } from '../wasm/ruxhop_web'
import { readIdentity, saveIdentity, forgetIdentity } from './identity'
import { centerUnavailable, now, post, redeemRegistration, removeRegistration } from './sessionRequests'
import { joinConnection, useConnectionInvites } from './connections'

export interface Member {
  id: string
  name: string
  kind: string
  until: number
  last: number
  online: boolean
}
interface Directory extends Center {
  presence?: string
  registration: string
  members: Member[]
}
const REGISTRATION_RECOVERY_MS = 120_000

function relayUrl(data: Directory) {
  if (data.relay == null) return undefined
  if (data.relay === 'same-origin') return location.origin
  if (typeof data.relay !== 'string' || !data.relay.startsWith('https://')) throw 'address'
  return data.relay
}

export function useDirectory(
  handle: (raw: string, bytes: Uint8Array<ArrayBuffer>) => unknown,
  reset: () => void,
  notify: (e: unknown) => void,
  transferring: () => boolean,
) {
  const directory = ref<Directory>(),
    endpoint = shallowRef<Guest>(),
    restoring = ref(true),
    time = ref(now()),
    resumedAt = ref(0),
    registrationPending = ref(false)
  let seed: Uint8Array | undefined,
    key: CryptoKey | undefined,
    refreshing = false,
    refreshQueued = false,
    reconnecting: Promise<boolean> | null = null,
    signingOut: Promise<void> | undefined,
    signingIn = false,
    pendingGrant: { credentials: Credentials; value: Uint8Array; expires: number; timer: number } | undefined,
    identityWrite = Promise.resolve(),
    timer = 0,
    refreshAt = 0,
    revision = 0
  const me = computed(() => directory.value?.members.find((d) => d.id === endpoint.value?.id))
  const peers = computed(
    () =>
      directory.value?.members.filter(
        (d) => d.id !== endpoint.value?.id && (!d.until || d.until > time.value),
      ) || [],
  )
  const expired = computed(() => !!directory.value && directory.value.expires <= time.value)
  async function open(value: Uint8Array, data: Directory, generation = revision) {
    const api = await import('../wasm/ruxhop_web')
    await api.default()
    const instance = await api.account(
      value.slice(),
      (msg: string, bytes: Uint8Array<ArrayBuffer>) =>
        endpoint.value === instance ? handle(msg, bytes) : false,
      relayUrl(data),
    )
    if (generation !== revision) {
      void instance.close()
      throw 'removed'
    }
    const previous = endpoint.value
    endpoint.value = instance
    if (seed !== value) seed?.fill(0)
    seed = value
    if (previous) void previous.close().catch(() => {})
  }
  function apply(data: Directory) {
    const ep = endpoint.value
    if (
      !ep ||
      !data.members.some((d) => d.id === ep.id) ||
      data.members.length > 48 ||
      data.expires > now() + 86520
    )
      throw 'invalid'
    const entries = data.members.map((m) => [m.id, Math.min(m.until || data.expires, data.expires)])
    ep.authorize(JSON.stringify(Object.fromEntries(entries)))
    directory.value = { ...data, url: location.origin }
    refreshAt = now() + 15
  }
  function writeIdentity(write: () => Promise<unknown>) {
    const operation = identityWrite.then(write)
    identityWrite = operation.then(() => {}, () => {})
    return operation
  }
  function persist(value: Uint8Array, data: Directory, wrappingKey: CryptoKey) {
    const copy = value.slice()
    return writeIdentity(() => saveIdentity(copy, data, wrappingKey)).finally(() => copy.fill(0))
  }
  async function clear() {
    revision++
    refreshQueued = false
    connections.clear()
    const ep = endpoint.value,
      remembered = !!key
    directory.value = undefined
    endpoint.value = undefined
    seed?.fill(0)
    seed = key = undefined
    reset()
    if (ep) void ep.close().catch(() => {})
    if (remembered) await writeIdentity(forgetIdentity)
  }
  function discardGrant() {
    if (pendingGrant) {
      clearTimeout(pendingGrant.timer)
      pendingGrant.value.fill(0)
      pendingGrant = undefined
    }
    registrationPending.value = false
  }
  async function login(credentials: Credentials, onVerify?: (code: string) => void) {
    const { op, url, ...params } = credentials
    if (!window.isSecureContext) throw 'address'
    if (url !== location.origin) throw 'wrongServer'
    if (signingIn || signingOut || directory.value) throw 'busy'
    signingIn = true
    const current = ++revision
    const previous = pendingGrant
    const recovering = op === 'redeem' && previous !== undefined &&
      previous.credentials.token === params.token && previous.expires > Date.now()
    if (recovering) {
      clearTimeout(previous.timer)
      pendingGrant = undefined
      registrationPending.value = false
    } else discardGrant()
    const value = recovering ? previous.value : crypto.getRandomValues(new Uint8Array(32))
    const expires = recovering ? previous.expires : Date.now() + REGISTRATION_RECOVERY_MS
    try {
      const api = await import('../wasm/ruxhop_web')
      await api.default()
      const signer = new api.LoginKey(value.slice())
      try {
        const payload = { ...params, kind: 'web' }
        let data: Directory | string
        if (op === 'connect') {
          data = await joinConnection<Directory>(signer, payload, onVerify, () => revision === current)
          if (typeof data === 'string') {
            value.fill(0)
            return data
          }
        } else if (op === 'redeem') {
          data = await redeemRegistration<Directory>(signer, { ...payload, token: params.token ?? '' }, recovering)
        } else {
          data = await post<Directory>(signer, '/v1/auth/login', payload)
        }
        try {
          await open(value, data, current)
          apply(data)
          if (params.remember) {
            try {
              key = await crypto.subtle.generateKey({ name: 'AES-GCM', length: 256 }, false, [
                'encrypt',
                'decrypt',
              ])
              await persist(value, data, key)
            } catch {
              throw 'save'
            }
          }
        } catch (error) {
          await post(signer, '/v1/device/remove', {
            registration: data.registration,
            target: signer.id,
          }, undefined, 2_000).catch(() => {})
          throw error
        }
      } finally {
        signer.free()
      }
    } catch (error) {
      if (error === 'registrationPending' && revision === current && expires > Date.now()) {
        const timer = window.setTimeout(discardGrant, expires - Date.now())
        pendingGrant = { credentials, value, expires, timer }
        registrationPending.value = true
      } else {
        value.fill(0)
        if (revision === current) await clear()
      }
      throw error
    } finally {
      signingIn = false
    }
  }
  const retryRegistration = () => pendingGrant ? login(pendingGrant.credentials) : Promise.reject('expired')
  async function command(action: string, params: Record<string, string | boolean> = {}) {
    if (signingIn || signingOut) throw 'busy'
    const ep = endpoint.value,
      registration = directory.value?.registration
    if (!ep || !registration) throw 'removed'
    const current = ++revision
    try {
      const path = action === 'pool' ? '/v1/pool/preference/update'
        : action === 'link' ? '/v1/oauth/link/confirm' : '/v1/device/' + action
      const next = await post<Directory>(ep, path, { registration, ...params })
      if (current !== revision || ep !== endpoint.value) return
      if (seed && directory.value && relayUrl(next) !== relayUrl(directory.value)) {
        if (action === 'list' && transferring()) next.relay = directory.value.relay
        else await open(seed, next, current)
      }
      apply(next)
      if (key && seed) await persist(seed, next, key)
    } catch (e) {
      if (current !== revision) return
      if (e === 'removed') await clear()
      else if (directory.value && centerUnavailable(e)) directory.value.disconnected = true
      throw e
    }
  }
  async function sync() {
    if (refreshing || signingIn || signingOut || !directory.value) return
    refreshing = true
    refreshAt = now() + 15
    try {
      await command('list', directory.value.pool && transferring() ? { transferring: true } : {})
    } catch (e) {
      if (centerUnavailable(e)) refreshAt = now() + 3
      else notify(e)
    } finally {
      refreshing = false
      if (refreshQueued) {
        refreshQueued = false
        void sync()
      }
    }
  }
  // Notifications are hints only. Membership always comes from an authenticated list.
  let announced: Guest | undefined
  let lastResume = -1
  // Using the shallowRef directly forces the watch to restart on every roster
  // assignment, even when its cursor is unchanged. Preserve the poll backoff.
  watch([() => endpoint.value, () => directory.value?.presence, resumedAt], ([ep, cursor, wake], _, cleanup) => {
    const registration = directory.value?.registration
    if (!ep || !registration || !cursor) return
    let stopped = false
    let controller: AbortController | undefined
    let timer: number | undefined
    let backoff = 1000
    cleanup(() => {
      stopped = true
      controller?.abort()
      clearTimeout(timer)
    })
    async function poll() {
      if (!ep || stopped) return
      // A request timeout aborts that request only. Keep the subscription alive.
      controller = new AbortController()
      let delay = 0
      try {
        const announce = announced !== ep || lastResume !== wake
        const response = await post<{ changed: boolean }>(ep, '/v1/device/watch',
          { registration, cursor, announce }, controller)
        if (stopped) return
        announced = ep
        lastResume = wake
        backoff = 1000
        if (response.changed) {
          await sync()
          delay = 1000
        }
      } catch (error) {
        if (stopped) return
        if (error === 'removed') await sync()
        delay = backoff
        backoff = Math.min(15000, backoff * 2)
      }
      if (!stopped) timer = window.setTimeout(poll, delay)
    }
    void poll()
  })

  async function reconnect(): Promise<boolean> {
    if (reconnecting) return reconnecting
    if (signingIn || signingOut || !seed || !directory.value) return false
    const savedSeed = seed.slice()
    const snapshot = directory.value
    const generation = revision
    reconnecting = (async () => {
      try {
        await open(savedSeed, snapshot, generation)
        apply(snapshot)
        return true
      } catch {
        return false
      } finally {
        reconnecting = null
      }
    })()
    return reconnecting
  }
  const connections = useConnectionInvites(() => {
    const signer = endpoint.value
    const registration = directory.value?.registration
    if (signer && registration && !signingOut && !directory.value?.temporary) {
      return { signer, registration }
    }
  }, sync)
  const rename = (name: string, target = me.value!.id) => command('rename', { name, target })
  const remove = (target: string) => target === endpoint.value?.id ? logout() : command('remove', { target })
  async function updatePool(community: boolean) {
    if (transferring()) throw 'busy'
    await command('pool', { community, region: directory.value?.pool?.region || '' })
  }
  function logout() {
    if (signingOut) return signingOut
    if (signingIn) return Promise.reject('busy')
    const ep = endpoint.value
    const registration = directory.value?.registration
    if (!ep || !registration) return Promise.resolve()

    // Invalidate older roster replies and pause new updates until removal is known.
    revision++
    signingOut = removeRegistration(ep, registration).then(async () => {
      if (endpoint.value === ep && directory.value?.registration === registration) await clear()
    }).finally(() => {
      signingOut = undefined
      if (directory.value?.registration === registration) refreshAt = now()
    })
    return signingOut
  }
  const handleResumeEvent = () => {
    if (document.visibilityState !== 'hidden') {
      if (refreshing) refreshQueued = true
      else void sync()
      resumedAt.value = Date.now()
    }
  }
  onMounted(async () => {
    const current = revision
    timer = window.setInterval(() => {
      time.value = now()
      if (directory.value?.temporary && expired.value) {
        void clear()
        notify('removed')
      }
      if (time.value >= refreshAt) void sync()
    }, 1000)
    document.addEventListener('visibilitychange', handleResumeEvent)
    window.addEventListener('online', handleResumeEvent)
    window.addEventListener('pageshow', handleResumeEvent)
    try {
      if (!('indexedDB' in window)) return
      const cached = await readIdentity<Directory>()
      if (cached && current === revision) {
        await open(cached.seed, cached.directory, current)
        key = cached.key
        apply({ ...cached.directory, disconnected: false })
        await sync()
      }
    } catch {
      if (current === revision) notify('save')
    } finally {
      restoring.value = false
    }
  })
  onUnmounted(() => {
    revision++
    connections.clear()
    discardGrant()
    clearInterval(timer)
    document.removeEventListener('visibilitychange', handleResumeEvent)
    window.removeEventListener('online', handleResumeEvent)
    window.removeEventListener('pageshow', handleResumeEvent)
    seed?.fill(0)
    void endpoint.value?.close()
  })
  return {
    directory,
    endpoint,
    me,
    peers,
    restoring,
    expired,
    resumedAt,
    login,
    registrationPending,
    retryRegistration,
    sync,
    reconnect,
    remove,
    rename,
    logout,
    grant: connections.issue,
    connectionRequest: connections.pending,
    answerConnection: connections.answer,
    updatePool,
    linkIdentity: ({ proof, provider }: LinkProof) => command('link', { proof, provider }),
  }
}
