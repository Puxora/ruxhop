export interface Center {
  url: string
  account: string
  disconnected?: boolean
  expires: number
  blocked?: boolean
  temporary?: boolean
}
export interface Credentials {
  op: 'login' | 'redeem'
  username?: string
  password?: string
  name: string
  url: string
  remember: boolean
  token?: string
}
export interface Grant {
  token: string
  expires: number
}
export function encodeGrant(url: string, token: string) {
  return 'relayleaf:login:1:' + btoa(JSON.stringify([new URL(url).origin, token]))
}
export function decodeGrant(value: string) {
  if (!value.startsWith('relayleaf:login:1:')) throw 'invite'
  try {
    const [url, token] = JSON.parse(atob(value.slice('relayleaf:login:1:'.length)))
    if (new URL(url).origin !== url || !/^[0-9a-f]{64}$/.test(token)) throw 'invite'
    return { url, token }
  } catch {
    throw 'invite'
  }
}
export interface BatchItem {
  name: string
  status: 'queued' | 'sending' | 'done' | 'failed' | 'cancelled' | 'denied'
  error?: string
}
export interface Batch {
  peer: string
  running: boolean
  items: BatchItem[]
}
