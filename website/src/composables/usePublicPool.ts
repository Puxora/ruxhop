import { onMounted, ref } from 'vue'
import { SITE } from '@/data/site'

export type PublicPoolLevel = 'operational' | 'degraded' | 'offline'
export type PublicNodeState = 'online' | 'draining' | 'quota_full' | 'maintenance' | 'offline'
export type PublicLoadLevel = 'low' | 'medium' | 'high'

export interface PublicPoolNode {
  key: string
  label: string
  region: string
  official: boolean
  contributor: string
  contributor_url: string
  state: PublicNodeState
  healthy: boolean
  load: PublicLoadLevel
  load_percent: number
  mbps: number
  used_bytes: number
  quota_bytes: number
}

export interface PublicPoolSummary {
  status: PublicPoolLevel
  healthy_nodes: number
  total_nodes: number
  official_nodes: number
  community_nodes: number
  regions: string[]
  total_mbps: number
  total_used_bytes: number
  total_quota_bytes: number
}

export interface PublicPoolData {
  updated_at: number
  summary: PublicPoolSummary
  nodes: PublicPoolNode[]
}

const GIB = 1024 ** 3

function buildDemoPoolData(): PublicPoolData {
  return {
    updated_at: Math.floor(Date.now() / 1000),
    summary: {
      status: 'operational',
      healthy_nodes: 4,
      total_nodes: 4,
      official_nodes: 1,
      community_nodes: 3,
      regions: ['hk', 'jp-tokyo', 'sg', 'us-west'],
      total_mbps: 450,
      total_used_bytes: Math.round(418.6 * GIB),
      total_quota_bytes: Math.round(1924 * GIB),
    },
    nodes: [
      {
        key: 'offi01a2',
        label: 'US-West Official',
        region: 'us-west',
        official: true,
        contributor: 'RuxHop',
        contributor_url: SITE.repoUrl,
        state: 'online',
        healthy: true,
        load: 'low',
        load_percent: 30,
        mbps: 200,
        used_bytes: Math.round(164.2 * GIB),
        quota_bytes: Math.round(1024 * GIB),
      },
      {
        key: 'comm98f1',
        label: 'Tokyo #1',
        region: 'jp-tokyo',
        official: false,
        contributor: '@kurokawa',
        contributor_url: SITE.repoUrl,
        state: 'online',
        healthy: true,
        load: 'medium',
        load_percent: 50,
        mbps: 100,
        used_bytes: Math.round(142.8 * GIB),
        quota_bytes: Math.round(500 * GIB),
      },
      {
        key: 'comm74c3',
        label: 'Singapore #1',
        region: 'sg',
        official: false,
        contributor: '@lin_dev',
        contributor_url: 'https://linux.do',
        state: 'online',
        healthy: true,
        load: 'low',
        load_percent: 35,
        mbps: 100,
        used_bytes: Math.round(88.4 * GIB),
        quota_bytes: Math.round(300 * GIB),
      },
      {
        key: 'comm52b9',
        label: 'Hong Kong #1',
        region: 'hk',
        official: false,
        contributor: '@chen_ops',
        contributor_url: '',
        state: 'draining',
        healthy: true,
        load: 'low',
        load_percent: 20,
        mbps: 50,
        used_bytes: Math.round(23.2 * GIB),
        quota_bytes: Math.round(100 * GIB),
      },
    ],
  }
}

export function formatPoolBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let value = bytes
  let idx = 0
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024
    idx += 1
  }
  return `${value >= 100 || idx === 0 ? Math.round(value) : value.toFixed(1)} ${units[idx]}`
}

export function usePublicPool() {
  const data = ref<PublicPoolData | null>(null)
  const loading = ref(false)
  const failed = ref(false)
  const isDemo = ref(false)

  const endpoint = `${SITE.webAppUrl}/v1/pool/public/get`

  async function refresh(forceLive = false) {
    const wantDemo =
      !forceLive &&
      typeof window !== 'undefined' &&
      new URLSearchParams(window.location.search).get('demo') === '1'

    if (wantDemo) {
      data.value = buildDemoPoolData()
      isDemo.value = true
      failed.value = false
      return
    }

    loading.value = true
    failed.value = false
    try {
      const res = await fetch(endpoint, {
        cache: 'no-store',
        signal: AbortSignal.timeout(6000),
      })
      if (!res.ok) throw new Error(String(res.status))
      const payload = await res.json()
      if (payload?.code !== 0 || !payload?.data?.summary) {
        throw new Error('invalid')
      }
      data.value = payload.data as PublicPoolData
      isDemo.value = false
    } catch {
      if (import.meta.env.DEV && !forceLive) {
        data.value = buildDemoPoolData()
        isDemo.value = true
        failed.value = false
      } else {
        failed.value = true
      }
    } finally {
      loading.value = false
    }
  }

  onMounted(() => {
    void refresh()
  })

  return {
    data,
    loading,
    failed,
    isDemo,
    refresh,
  }
}
