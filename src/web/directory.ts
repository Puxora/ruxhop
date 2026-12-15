import { computed, onMounted, onUnmounted, ref, shallowRef } from 'vue'
import type { Credentials, Grant, Center } from '../account'
import type { Guest } from '../wasm/relayleaf_web'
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
async function post<T>(endpoint: Guest, path: string, params: object) {
  const nonce = Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) =>
    byte.toString(16).padStart(2, '0'),
  ).join('')
  const body = JSON.stringify({ ...params, time: now(), nonce })
  const packet = { id: endpoint.id, body, signature: endpoint.sign(path, body) }
  const controller = new AbortController()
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
) {
  const directory = ref<Directory>(),
    endpoint = shallowRef<Guest>(),
    restoring = ref(true),
    time = ref(now())
  let seed: Uint8Array | undefined,
    key: CryptoKey | undefined,
    refreshing = false,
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
  async function open(value: Uint8Array) {
    const api = await import('../wasm/relayleaf_web')
    await api.default()
    seed = value
    const instance = await api.account(
      value.slice(),
      (msg: string, bytes: Uint8Array<ArrayBuffer>) =>
        endpoint.value === instance ? handle(msg, bytes) : false,
    )
    endpoint.value = instance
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
    await open(crypto.getRandomValues(new Uint8Array(32)))
    try {
      const data = await post<Directory>(endpoint.value!, '/v1/auth/' + op, {
        ...params,
        kind: 'web',
      })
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
      await clear()
      throw e
    }
  }
  async function command(action: string, params: Record<string, string> = {}) {
    const ep = endpoint.value,
      registration = directory.value?.registration
    if (!ep || !registration) throw 'removed'
    const current = ++revision
    try {
      const next = await post<Directory>(ep, '/v1/device/' + action, { registration, ...params })
      if (current !== revision || ep !== endpoint.value) return
      if (action === 'remove' && params.target === ep.id) {
        await clear()
        return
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
      await command('list')
    } catch (e) {
      if (e !== 'centerOffline') notify(e)
    } finally {
      refreshing = false
    }
  }
  const grant = () =>
    post<Grant>(endpoint.value!, '/v1/grant/create', {
      registration: directory.value?.registration,
    })
  const rename = (name: string, target = me.value!.id) => command('rename', { name, target })
  const remove = (target: string) => command('remove', { target })
  const logout = () => remove(me.value!.id)
  const resume = () => {
    if (document.visibilityState === 'visible') void sync()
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
    document.addEventListener('visibilitychange', resume)
    window.addEventListener('online', resume)
    try {
      if (!('indexedDB' in window)) return
      const cached = await readIdentity<Directory>()
      if (cached) {
        await open(cached.seed)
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
    document.removeEventListener('visibilitychange', resume)
    window.removeEventListener('online', resume)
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
    login,
    sync,
    remove,
    rename,
    logout,
    grant,
  }
}
