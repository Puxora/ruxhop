export interface PoolInfo {
  community: boolean
  source: 'official' | 'community'
  region: string
  account_mbps: number
}
export type Provider = 'linuxdo' | 'github' | 'google'
export type ProviderStatus = Partial<Record<Provider, boolean>>
export type ProviderIdentities = Partial<Record<Provider, string>>
export interface LinkProof {
  proof: string
  provider: Provider
  identity: string
  handle?: string
  expires: number
}
export interface Center {
  providers?: ProviderStatus
  identities?: ProviderIdentities
  pool?: PoolInfo | null
  relay?: string | null
  url: string
  account: string
  watchEnabled?: boolean
  disconnected?: boolean
  expires: number
  blocked?: boolean
  temporary?: boolean
}
export interface Credentials {
  op: 'login' | 'redeem' | 'connect'
  username?: string
  password?: string
  name: string
  url: string
  remember: boolean
  token?: string
  code?: string
}
export interface Grant {
  token: string
  expires: number
}
export interface ConnectionInvite {
  code: string
  expires: number
}
export const GRANT_PREFIX = 'ruxhop:login:1:'
export const INVITATION_PREFIX = 'ruxhop:1:'

export function encodeGrant(url: string, token: string) {
  return GRANT_PREFIX + btoa(JSON.stringify([new URL(url).origin, token]))
}
export function decodeGrant(value: string) {
  if (!value.startsWith(GRANT_PREFIX)) throw 'invite'
  try {
    const [url, token] = JSON.parse(atob(value.slice(GRANT_PREFIX.length)))
    if (new URL(url).origin !== url || !/^[0-9a-f]{64}$/.test(token)) throw 'invite'
    return { url, token }
  } catch {
    throw 'invite'
  }
}
export interface BatchInfo {
  id: string
  index: number
  count: number
  totalBytes: number
  offsetBytes: number
  kind?: 'image' | 'file'
}
export interface BatchItem {
  name: string
  size?: number
  status: 'queued' | 'sending' | 'done' | 'failed' | 'cancelled' | 'denied'
  error?: string
  phase?: string
  progress?: number
}
export interface Batch {
  id?: string
  peer: string
  kind?: 'image' | 'file'
  totalBytes?: number
  doneBytes?: number
  running: boolean
  items: BatchItem[]
}
