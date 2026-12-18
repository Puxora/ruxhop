import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import type { Credentials, Grant, Center, LinkProof } from '../account'
import type { Guest } from '../wasm/ruxhop_web'
import { readIdentity, saveIdentity, forgetIdentity } from './identity'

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
const errors: Record<number, string> = {
  401: 'credentials',
  403: 'removed',
  408: 'clock',
  409: 'conflict',
  429: 'rate',
  422: 'invalid',
}
const now = () => Math.floor(Date.now() / 1000)
type Signer = Pick<Guest, 'sign' | 'id'>

function relayUrl(data: Directory) {
  if (data.relay == null) return undefined
  if (data.relay === 'same-origin') return location.origin
  if (typeof data.relay !== 'string' || !data.relay.startsWith('https://')) throw 'address'
  return data.relay
}

async function post<T>(endpoint: Signer, path: string, params: object, controller = new AbortController()) {
  const nonce = Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) =>
    byte.toString(16).padStart(2, '0'),
  ).join('')
  const body = JSON.stringify({ ...params, time: now(), nonce })
  const packet = { id: endpoint.id, body, signature: endpoint.sign(path, body) }
  const timeout = window.setTimeout(() => controller.abort(), 12000)
  try {
    const res = await fetch(path, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(packet),
      cache: 'no-store',
      credentials: 'omit',
      redirect: 'error',
      signal: controller.signal,
    })
    const data = await res.json()
    if (!res.ok || data.code !== 0) throw errors[data.code] || 'centerOffline'
    return data.data as T
  } catch (e) {
    throw typeof e === 'string' ? e : 'centerOffline'
  } finally {
    clearTimeout(timeout)
  }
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
    resumedAt = ref(0)
  let seed: Uint8Array | undefined,
    key: CryptoKey | undefined,
    refreshing = false,
    reconnecting: Promise<boolean> | null = null,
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
  async function clear() {
    revision++
    const ep = endpoint.value,
      remembered = !!key
    directory.value = undefined
    endpoint.value = undefined
    seed?.fill(0)
    seed = key = undefined
    reset()
    if (ep) void ep.close()
    if (remembered) await forgetIdentity()
  }
  async function login({ op, url, ...params }: Credentials) {
    if (!window.isSecureContext) throw 'address'
    if (url !== location.origin) throw 'wrongServer'
    const value = crypto.getRandomValues(new Uint8Array(32))
    const api = await import('../wasm/ruxhop_web')
    await api.default()
    const signer = new api.LoginKey(value.slice())
    try {
      const data = await post<Directory>(signer, '/v1/auth/' + op, {
        ...params,
        kind: 'web',
      })
      try {
        await open(value, data)
      } catch (e) {
        await post(signer, '/v1/device/remove', {
          registration: data.registration,
          target: signer.id,
        }).catch(() => {})
        throw e
      }
      apply(data)
      if (params.remember) {
        try {
          key = await crypto.subtle.generateKey({ name: 'AES-GCM', length: 256 }, false, [
            'encrypt',
            'decrypt',
          ])
          await saveIdentity(seed!, data, key)
        } catch {
          await post(endpoint.value!, '/v1/device/remove', {
            registration: data.registration,
            target: endpoint.value!.id,
          }).catch(() => {})
          throw 'save'
        }
      }
    } catch (e) {
      value.fill(0)
      await clear()
      throw e
    } finally {
      signer.free()
    }
  }
  async function command(action: string, params: Record<string, string | boolean> = {}) {
    const ep = endpoint.value,
      registration = directory.value?.registration
    if (!ep || !registration) throw 'removed'
    const current = ++revision
    try {
      const path = action === 'pool' ? '/v1/pool/preference/update'
        : action === 'link' ? '/v1/oauth/link/confirm' : '/v1/device/' + action
      const next = await post<Directory>(ep, path, { registration, ...params })
      if (current !== revision || ep !== endpoint.value) return
      if (action === 'remove' && params.target === ep.id) {
        await clear()
        return
      }
      if (seed && directory.value && relayUrl(next) !== relayUrl(directory.value)) {
        if (action === 'list' && transferring()) next.relay = directory.value.relay
        else await open(seed, next, current)
      }
      apply(next)
      if (key && seed) await saveIdentity(seed, next, key)
    } catch (e) {
      if (current !== revision) return
      if (e === 'removed') await clear()
      else if (directory.value && e === 'centerOffline') directory.value.disconnected = true
      throw e
    }
  }
  async function sync() {
    if (refreshing || !directory.value) return
    refreshing = true
    refreshAt = now() + 15
    try {
      await command('list', directory.value.pool && transferring() ? { transferring: true } : {})
    } catch (e) {
      if (e !== 'centerOffline') notify(e)
    } finally {
      refreshing = false
    }
  }
  // Notifications are hints only. Membership always comes from an authenticated list.
  let announced: Guest | undefined
  let lastResume = -1
  watch([endpoint, () => directory.value?.presence, resumedAt], ([ep, cursor, wake], _, cleanup) => {
    const registration = directory.value?.registration
    if (!ep || !registration || !cursor) return
    const controller = new AbortController()
    let timer: number | undefined
    let backoff = 1000
    cleanup(() => {
      controller.abort()
      clearTimeout(timer)
    })
    async function poll() {
      if (!ep || controller.signal.aborted) return
      let delay = 0
      try {
        const announce = announced !== ep || lastResume !== wake
        const response = await post<{ changed: boolean }>(ep, '/v1/device/watch',
          { registration, cursor, announce }, controller)
        if (controller.signal.aborted) return
        announced = ep
        lastResume = wake
        backoff = 1000
        if (response.changed) {
          await sync()
          delay = 1000
        }
      } catch (error) {
        if (controller.signal.aborted) return
        if (error === 'removed') await sync()
        delay = backoff
        backoff = Math.min(15000, backoff * 2)
      }
      if (!controller.signal.aborted) timer = window.setTimeout(poll, delay)
    }
    void poll()
  })

  async function reconnect(): Promise<boolean> {
    if (reconnecting) return reconnecting
    if (!seed || !directory.value) return false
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
  const grant = () =>
    post<Grant>(endpoint.value!, '/v1/grant/create', {
      registration: directory.value?.registration,
    })
  const rename = (name: string, target = me.value!.id) => command('rename', { name, target })
  const remove = (target: string) => command('remove', { target })
  async function updatePool(community: boolean) {
    if (transferring()) throw 'busy'
    await command('pool', { community, region: directory.value?.pool?.region || '' })
  }
  const logout = () => remove(me.value!.id)
  const handleResumeEvent = () => {
    if (document.visibilityState !== 'hidden') {
      void sync()
      resumedAt.value = Date.now()
    }
  }
  onMounted(async () => {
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
      if (cached) {
        await open(cached.seed, cached.directory)
        key = cached.key
        apply({ ...cached.directory, disconnected: false })
        await sync()
      }
    } catch {
      notify('save')
    } finally {
      restoring.value = false
    }
  })
  onUnmounted(() => {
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
    sync,
    reconnect,
    remove,
    rename,
    logout,
    grant,
    updatePool,
    linkIdentity: ({ proof, provider }: LinkProof) => command('link', { proof, provider }),
  }
}
