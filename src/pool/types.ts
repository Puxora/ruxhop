export type NodeState = 'pending' | 'active' | 'draining' | 'paused' | 'revoked'
export type NodeAction = 'resume' | 'drain' | 'pause' | 'revoke'
export type AccountFilter = 'all' | 'custom_rate' | 'blocked'

export interface RelayNode {
  id: string
  url: string
  region: string
  label: string
  contributor: string
  contributor_url: string
  official: boolean
  state: NodeState
  healthy: boolean
  last?: number
  accounts: number
  connections: number
  capacity: number
  mbps: number
  used_bytes: number
  quota_bytes: number
}

export interface PoolOverview {
  nodes: RelayNode[]
  accounts: number
  devices: number
  active_accounts_24h?: number
  blocked_accounts?: number
  custom_rate_accounts?: number
  total_used_bytes?: number
  account_mbps: number
}

export interface LinkedProvider {
  provider: string
  handle: string
}

export interface AccountItem {
  username: string
  devices: number
  last_active: number
  community: boolean
  mbps: number | null
  blocked: boolean
  providers: LinkedProvider[]
}

export interface NodeMetaPayload {
  id: string
  region: string
  label: string
  contributor: string
  contributor_url: string
}
