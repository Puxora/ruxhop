import { invoke } from '@tauri-apps/api/core'
import { onBeforeUnmount, reactive } from 'vue'
import type { Grant, LinkProof, Provider, ProviderStatus } from '../account'
import { request } from './api'

export const providers: Provider[] = ['linuxdo', 'github']
const endpoints: Record<Provider, string> = {
  linuxdo: 'https://connect.linux.do/oauth2/authorize',
  github: 'https://github.com/login/oauth/authorize',
}
export const isKey = (value?: string | null) => !!value && /^[a-f0-9]{64}$/.test(value)
const continuationKey = 'ruxhop:oauth:continuation'
export interface BrowserIntent {
  provider: Provider
  name?: string
  remember?: boolean
  link?: string
  port?: number
  challenge?: string
}

export function readDesktopIntent(): BrowserIntent {
  const args = new URLSearchParams(location.hash.slice(1))
  const provider = args.get('provider') as Provider
  const port = Number(args.get('port'))
  const challenge = args.get('challenge') || ''
  const link = args.get('link') || undefined
  if (!providers.includes(provider) || !Number.isInteger(port) || port < 1024 || port > 65535 ||
      !isKey(challenge) || (link && !isKey(link))) throw 'invalid'
  history.replaceState(null, '', '/?login=desktop')
  return { provider, port, challenge, link }
}

export function returnToClient(intent: BrowserIntent, value: string) {
  if (!isKey(intent.challenge) || !Number.isInteger(intent.port) || !intent.port ||
      intent.port < 1024 || intent.port > 65535 ||
      !(isKey(value) || value === 'cancelled' || value === 'failed')) throw 'invalid'
  location.replace('http://127.0.0.1:' + intent.port + '/return/' + intent.challenge + '/' + value)
}

export async function loginOptions(desktop: boolean, url: string): Promise<Provider[]> {
  const options = desktop
    ? await invoke<ProviderStatus>('device', { args: { op: 'loginOptions', url } })
    : await request<ProviderStatus>('oauth/options')
  return providers.filter(id => options[id] === true)
}

export async function startLogin(intent: BrowserIntent) {
  const { provider, link, challenge, name } = intent
  const { url } = await request<{ url: string }>('oauth/start', {
    provider, link_device: link, challenge, web: !challenge && !!(name || link),
  })
  const target = new URL(url)
  if (target.origin + target.pathname !== endpoints[provider] || target.username || target.password)
    throw 'invalid'
  sessionStorage.setItem(continuationKey, JSON.stringify(intent))
  location.assign(url)
}

export function takeIntent(): BrowserIntent {
  const value = sessionStorage.getItem(continuationKey)
  sessionStorage.removeItem(continuationKey)
  const intent = JSON.parse(value || 'null')
  if (!intent || !providers.includes(intent.provider)) throw 'expired'
  return intent
}

export function finishLogin<T>() {
  const error = new URLSearchParams(location.search).get('error')
  history.replaceState(null, '', '/')
  if (error) throw error === 'cancelled' ? 'cancelled' : 'failed'
  return request<T>('oauth/finish', {})
}

function browserAction<T>(op: string, requestId: string, extra?: object) {
  return invoke<T>('device', { args: { op, requestId, ...extra } })
}

export function useBrowserLogin() {
  const state = reactive({
    waiting: false,
    ready: false,
    opening: false,
    failed: false,
    copy: 'idle' as 'idle' | 'busy' | 'copied' | 'failed',
  })
  let active = ''
  let disposed = false

  function release(requestId: string) {
    void browserAction('cancelBrowserLogin', requestId).catch(() => {})
  }

  function cancel() {
    if (!active) return
    const requestId = active
    active = ''
    state.waiting = false
    release(requestId)
  }
  onBeforeUnmount(() => {
    disposed = true
    cancel()
  })

  async function open() {
    if (!active || !state.ready || state.opening) return
    const requestId = active
    state.opening = true
    state.failed = false
    try {
      await browserAction('openBrowserLogin', requestId)
    } catch {
      if (active === requestId) state.failed = true
    } finally {
      if (active === requestId) state.opening = false
    }
  }

  async function copy() {
    if (!active || !state.ready || state.copy === 'busy') return
    const requestId = active
    state.copy = 'busy'
    try {
      await browserAction('copyBrowserLogin', requestId)
      if (active === requestId) state.copy = 'copied'
    } catch {
      if (active === requestId) state.copy = 'failed'
    }
  }

  async function authorize<T extends LinkProof | Grant>(url: string, provider: Provider, link = false) {
    if (disposed) throw 'cancelled'
    if (active) throw 'busy'
    const requestId = Array.from(crypto.getRandomValues(new Uint8Array(32)),
      byte => byte.toString(16).padStart(2, '0')).join('')
    active = requestId
    Object.assign(state, { waiting: true, ready: false, opening: false, failed: false, copy: 'idle' })
    try {
      await browserAction('beginBrowserLogin', requestId, { url, provider, link })
      if (active !== requestId) throw 'cancelled'
      state.ready = true
      void open()
      const result = await browserAction<T>('waitBrowserLogin', requestId)
      if (active !== requestId) throw 'cancelled'
      return result
    } catch (error) {
      // Cancellation can race the initial bind, before the native listener exists.
      release(requestId)
      if (active !== requestId) throw 'cancelled'
      throw error
    } finally {
      if (active === requestId) {
        active = ''
        state.waiting = false
      }
    }
  }
  return { state, open, copy, cancel, authorize }
}
