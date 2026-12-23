<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowRight,
  ArrowUpRight,
  Check,
  Copy,
  Eye,
  EyeOff,
  LogOut,
  Moon,
  MoreHorizontal,
  Pencil,
  Plus,
  RefreshCw,
  Server,
  Sun,
  Users,
  X,
} from 'lucide-vue-next'
import { size } from '../i18n'
import { useTheme } from '../theme'
import { request } from './api'
import AccountControl from './AccountControl.vue'
import NodeMetaDialog from './NodeMetaDialog.vue'
import { createDemoPoolState } from './demoData'
import type { AccountItem, NodeAction, NodeMetaPayload, NodeState, PoolOverview, RelayNode } from './types'

const { t, locale } = useI18n()
const { isDark, setTheme } = useTheme()

const isDemo =
  import.meta.env.DEV && new URLSearchParams(window.location.search).get('demo') === '1'

const host = (url: string) => {
  try {
    return new URL(url).host
  } catch {
    return url
  }
}

const token = ref('')
const showKey = ref(false)
const overview = ref<PoolOverview>()
const demoAccounts = ref<AccountItem[]>()
const busy = ref(false)
const error = ref('')
const adding = ref(false)
const editingNodeId = ref('')
const openMenuId = ref('')
const activeTab = ref<'nodes' | 'accounts'>('nodes')

const inviteUrl = ref('')
const inviteRegion = ref('')
const inviteLabel = ref('')
const inviteContributor = ref('')
const inviteContributorUrl = ref('')
const invitation = ref('')
const copied = ref(false)

let timer = 0

const activeNodes = computed(() => overview.value?.nodes.filter((n) => n.healthy) || [])
const nonRevokedNodes = computed(() => overview.value?.nodes.filter((n) => n.state !== 'revoked') || [])
const totalCapacity = computed(() => activeNodes.value.reduce((sum, n) => sum + n.capacity, 0))
const totalConnections = computed(() => activeNodes.value.reduce((sum, n) => sum + n.connections, 0))
const totalUsedBytes = computed(
  () =>
    overview.value?.total_used_bytes ??
    nonRevokedNodes.value.reduce((sum, n) => sum + n.used_bytes, 0),
)

const metrics = computed(() => [
  {
    key: 'healthy',
    label: t('pool.healthy'),
    value: `${activeNodes.value.length} / ${nonRevokedNodes.value.length}`,
    sub: t('pool.nodeSummary', {
      online: activeNodes.value.length,
      total: nonRevokedNodes.value.length,
    }),
    tone: activeNodes.value.length > 0 ? 'is-success' : 'is-neutral',
  },
  {
    key: 'connections',
    label: t('pool.connections'),
    value: String(totalConnections.value),
    sub: t('pool.totalCapacity', { count: totalCapacity.value }),
    tone: 'is-neutral',
  },
  {
    key: 'accounts',
    label: t('pool.accounts'),
    value: String(overview.value?.accounts ?? 0),
    sub: t('pool.active24h', { count: overview.value?.active_accounts_24h ?? 0 }),
    tone: 'is-brand',
  },
  {
    key: 'devices',
    label: t('pool.devices'),
    value: String(overview.value?.devices ?? 0),
    sub: t('pool.defaultRate', { rate: overview.value?.account_mbps ?? 4 }),
    tone: 'is-neutral',
  },
  {
    key: 'traffic',
    label: t('pool.totalTraffic'),
    value: size(totalUsedBytes.value),
    sub: t('pool.usage'),
    tone: 'is-neutral',
  },
])

const actions: Record<NodeState, NodeAction[]> = {
  pending: ['revoke'],
  active: ['drain', 'pause', 'revoke'],
  draining: ['resume', 'pause', 'revoke'],
  paused: ['resume', 'revoke'],
  revoked: [],
}

function usagePercent(used: number, max: number): number {
  if (!max || max <= 0) return 0
  return Math.min(100, Math.round((used / max) * 100))
}

function toggleTheme() {
  setTheme(isDark.value ? 'light' : 'dark')
}

function toggleLocale() {
  locale.value = locale.value === 'zh-CN' ? 'en-US' : 'zh-CN'
}

function resetInvite() {
  invitation.value = ''
  error.value = ''
  copied.value = false
  adding.value = false
  inviteUrl.value = ''
  inviteRegion.value = ''
  inviteLabel.value = ''
  inviteContributor.value = ''
  inviteContributorUrl.value = ''
  window.clearTimeout(timer)
}

function exit() {
  resetInvite()
  editingNodeId.value = ''
  openMenuId.value = ''
  overview.value = undefined
  demoAccounts.value = undefined
  activeTab.value = 'nodes'
  token.value = ''
}

function closeMenuOnOutside() {
  openMenuId.value = ''
}

onUnmounted(() => {
  window.clearTimeout(timer)
  window.removeEventListener('click', closeMenuOnOutside)
})

function loadDemo() {
  const demo = createDemoPoolState()
  overview.value = demo.overview
  demoAccounts.value = demo.accounts
  token.value = 'demo-local-token'
}

onMounted(() => {
  window.addEventListener('click', closeMenuOnOutside)
  if (isDemo) loadDemo()
})

async function refresh(before?: () => Promise<void>) {
  if (isDemo) {
    if (before) await before()
    return
  }
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    if (before) await before()
    overview.value = await request<PoolOverview>('pool/overview/get', {}, token.value)
  } catch (status) {
    if (status === 401 || status === 403) exit()
    const reason =
      status === 409
        ? 'duplicate'
        : status === 422
          ? 'badOrigin'
          : status === 401 || status === 403
            ? 'invalidKey'
            : status === 404
              ? 'disabled'
              : 'unavailable'
    error.value = t('pool.' + reason)
  } finally {
    busy.value = false
  }
}

async function invite() {
  if (isDemo && overview.value) {
    const cleanUrl = inviteUrl.value.endsWith('/') ? inviteUrl.value : `${inviteUrl.value}/`
    overview.value.nodes.push({
      id: `demo-${Date.now()}`,
      url: cleanUrl,
      region: inviteRegion.value.trim().toLowerCase(),
      label: inviteLabel.value.trim(),
      contributor: inviteContributor.value.trim(),
      contributor_url: inviteContributorUrl.value.trim(),
      official: false,
      state: 'pending',
      healthy: false,
      accounts: 0,
      connections: 0,
      capacity: 60,
      mbps: 100,
      used_bytes: 0,
      quota_bytes: 0,
    })
    invitation.value = 'demo_invite_9f8e7d6c5b4a3210fedcba9876543210'
    inviteUrl.value = ''
    inviteRegion.value = ''
    inviteLabel.value = ''
    inviteContributor.value = ''
    inviteContributorUrl.value = ''
    return
  }

  await refresh(async () => {
    const result = await request<{ invitation: string; expires: number }>(
      'pool/invite/create',
      {
        url: inviteUrl.value,
        region: inviteRegion.value.trim().toLowerCase(),
        label: inviteLabel.value.trim(),
        contributor: inviteContributor.value.trim(),
        contributor_url: inviteContributorUrl.value.trim(),
      },
      token.value,
    )
    invitation.value = result.invitation
    inviteUrl.value = ''
    inviteRegion.value = ''
    inviteLabel.value = ''
    inviteContributor.value = ''
    inviteContributorUrl.value = ''
    timer = window.setTimeout(resetInvite, Math.max(0, result.expires * 1000 - Date.now()))
  })
}

async function copyInvitation() {
  try {
    await navigator.clipboard.writeText(invitation.value)
    copied.value = true
  } catch {
    error.value = t('pool.manualCopy')
  }
}

async function changeNode(node: RelayNode, action: NodeAction) {
  openMenuId.value = ''
  if (
    (action === 'revoke' || action === 'pause') &&
    !window.confirm(t('pool.confirm', { action: t('pool.' + action), url: node.url }))
  ) {
    return
  }

  if (isDemo && overview.value) {
    if (action === 'revoke') {
      node.state = 'revoked'
      node.healthy = false
      node.connections = 0
    } else if (action === 'pause') {
      node.state = 'paused'
      node.healthy = false
    } else if (action === 'drain') {
      node.state = 'draining'
      node.healthy = true
    } else if (action === 'resume') {
      node.state = 'active'
      node.healthy = true
    }
    return
  }

  await refresh(async () => {
    await request('pool/node/update', { id: node.id, action }, token.value)
  })
}

async function saveNodeMeta(payload: NodeMetaPayload) {
  if (isDemo && overview.value) {
    const target = overview.value.nodes.find((n) => n.id === payload.id)
    if (target) {
      target.region = payload.region
      target.label = payload.label
      target.contributor = payload.contributor
      target.contributor_url = payload.contributor_url
    }
    editingNodeId.value = ''
    return
  }

  await refresh(async () => {
    await request('pool/node/meta/update', payload, token.value)
    editingNodeId.value = ''
  })
}

function handleDemoAccountUpdate(payload: { username: string; mbps?: number | null; blocked?: boolean }) {
  if (!demoAccounts.value || !overview.value) return
  const target = demoAccounts.value.find((a) => a.username === payload.username)
  if (!target) return
  if ('mbps' in payload) target.mbps = payload.mbps ?? null
  if (typeof payload.blocked === 'boolean') target.blocked = payload.blocked
  overview.value.blocked_accounts = demoAccounts.value.filter((a) => a.blocked).length
  overview.value.custom_rate_accounts = demoAccounts.value.filter((a) => a.mbps !== null).length
}
</script>

<template>
  <main class="pool-page">
    <!-- Login View -->
    <div v-if="!overview" class="pool-login-shell">
      <div class="login-corner-tools">
        <button type="button" class="tool-pill" @click="toggleLocale">
          {{ t('other') }}
        </button>
        <button type="button" class="tool-icon" :aria-label="t('theme')" @click="toggleTheme">
          <Sun v-if="isDark" />
          <Moon v-else />
        </button>
      </div>

      <form class="pool-login-card" @submit.prevent="refresh()">
        <div class="login-brand">
          <img src="/ruxhop.png" alt="" width="40" height="40" class="login-logo" />
          <div>
            <h1>{{ t('pool.console') }}</h1>
          </div>
        </div>

        <label class="field-label">
          {{ t('pool.key') }}
          <div class="key-input-wrap">
            <input
              v-model.trim="token"
              :type="showKey ? 'text' : 'password'"
              class="text-input"
              autocomplete="off"
              required
            />
            <button
              type="button"
              class="key-eye-btn"
              :aria-label="t('pool.key')"
              @click="showKey = !showKey"
            >
              <EyeOff v-if="showKey" />
              <Eye v-else />
            </button>
          </div>
        </label>

        <p v-if="error" class="banner is-danger" role="alert">{{ error }}</p>

        <button type="submit" class="btn btn-primary btn-block" :disabled="busy">
          <span>{{ t('pool.enter') }}</span>
          <ArrowRight class="ico-sm" />
        </button>
      </form>
    </div>

    <!-- Console View -->
    <section v-else class="pool-body">
      <header class="pool-topbar">
        <div class="topbar-brand">
          <img src="/ruxhop.png" alt="" width="30" height="30" class="topbar-logo" />
          <h1>{{ t('pool.console') }}</h1>
          <span v-if="isDemo" class="demo-chip">{{ t('pool.demoBadge') }}</span>
        </div>

        <div class="topbar-actions">
          <button
            type="button"
            class="tool-icon"
            :aria-label="t('pool.refresh')"
            :disabled="busy"
            @click="refresh()"
          >
            <RefreshCw :class="{ 'is-spinning': busy }" />
          </button>
          <button type="button" class="tool-pill" @click="toggleLocale">
            {{ t('other') }}
          </button>
          <button type="button" class="tool-icon" :aria-label="t('theme')" @click="toggleTheme">
            <Sun v-if="isDark" />
            <Moon v-else />
          </button>
          <button
            type="button"
            class="tool-icon is-danger"
            :aria-label="t('pool.exit')"
            :disabled="busy"
            @click="exit"
          >
            <LogOut />
          </button>
        </div>
      </header>

      <!-- KPI Metric Strip -->
      <div class="pool-metrics">
        <div v-for="metric in metrics" :key="metric.key" class="metric-card">
          <span class="metric-label">{{ metric.label }}</span>
          <strong class="metric-value" :class="metric.tone">{{ metric.value }}</strong>
          <span class="metric-sub">{{ metric.sub }}</span>
        </div>
      </div>

      <!-- Segmented Navigation Bar -->
      <div class="pool-toolbar">
        <nav class="pool-tabs" role="tablist">
          <button
            type="button"
            class="pool-tab"
            :class="{ 'is-active': activeTab === 'nodes' }"
            :aria-pressed="activeTab === 'nodes'"
            @click="activeTab = 'nodes'"
          >
            <Server class="ico-sm" />
            <span>{{ t('pool.nodes') }}</span>
            <span class="tab-count">{{ nonRevokedNodes.length }}</span>
          </button>
          <button
            type="button"
            class="pool-tab"
            :class="{ 'is-active': activeTab === 'accounts' }"
            :aria-pressed="activeTab === 'accounts'"
            @click="activeTab = 'accounts'"
          >
            <Users class="ico-sm" />
            <span>{{ t('pool.accounts') }}</span>
            <span class="tab-count">{{ overview.accounts }}</span>
          </button>
        </nav>

        <button
          v-if="activeTab === 'nodes' && !adding"
          type="button"
          class="btn btn-primary btn-sm"
          @click="adding = true"
        >
          <Plus class="ico-sm" />
          <span>{{ t('pool.add') }}</span>
        </button>
      </div>

      <p v-if="error" class="banner is-danger" role="alert">{{ error }}</p>

      <!-- Accounts View -->
      <AccountControl
        v-if="activeTab === 'accounts'"
        :token="token"
        :rate="overview.account_mbps"
        :demo-accounts="demoAccounts"
        :custom-count="overview.custom_rate_accounts"
        :blocked-count="overview.blocked_accounts"
        @changed="refresh()"
        @demo-update="handleDemoAccountUpdate"
      />

      <!-- Nodes View -->
      <template v-else>
        <form v-if="adding" class="invite-card" @submit.prevent="invite">
          <div class="invite-head">
            <strong>{{ t('pool.add') }}</strong>
            <button type="button" class="tool-icon" :aria-label="t('cancel')" @click="resetInvite">
              <X />
            </button>
          </div>

          <template v-if="!invitation">
            <div class="invite-grid">
              <label class="field-label is-wide">
                {{ t('pool.origin') }}
                <input
                  v-model.trim="inviteUrl"
                  type="url"
                  required
                  class="text-input"
                  :placeholder="t('serverExample')"
                />
              </label>
              <label class="field-label">
                {{ t('pool.region') }}
                <input
                  v-model.trim="inviteRegion"
                  class="text-input"
                  pattern="[a-z0-9\-]{0,32}"
                  maxlength="32"
                  placeholder="jp-tokyo"
                />
              </label>
              <label class="field-label">
                {{ t('pool.nodeLabel') }}
                <input
                  v-model.trim="inviteLabel"
                  class="text-input"
                  maxlength="64"
                  :placeholder="t('pool.nodeLabelPlaceholder')"
                />
              </label>
              <label class="field-label">
                {{ t('pool.contributor') }}
                <input
                  v-model.trim="inviteContributor"
                  class="text-input"
                  maxlength="64"
                  :placeholder="t('pool.contributorPlaceholder')"
                />
              </label>
              <label class="field-label is-wide">
                {{ t('pool.contributorUrl') }}
                <input
                  v-model.trim="inviteContributorUrl"
                  type="url"
                  class="text-input"
                  maxlength="255"
                  :placeholder="t('pool.contributorUrlPlaceholder')"
                />
              </label>
            </div>
            <div class="invite-actions">
              <button type="button" class="btn btn-secondary btn-sm" :disabled="busy" @click="resetInvite">
                {{ t('cancel') }}
              </button>
              <button type="submit" class="btn btn-primary btn-sm" :disabled="busy">
                {{ t('pool.create') }}
              </button>
            </div>
          </template>

          <template v-else>
            <div class="invite-result">
              <label class="field-label">
                {{ t('pool.once') }}
                <input class="text-input mono-input" readonly :value="invitation" />
              </label>
              <div class="invite-actions">
                <button type="button" class="btn btn-primary btn-sm" @click="copyInvitation">
                  <Check v-if="copied" class="ico-xs" />
                  <Copy v-else class="ico-xs" />
                  <span>{{ t(copied ? 'pool.copied' : 'pool.copy') }}</span>
                </button>
                <button type="button" class="btn btn-secondary btn-sm" @click="resetInvite">
                  {{ t('pool.close') }}
                </button>
              </div>
            </div>
          </template>
        </form>

        <div class="pool-card-list">
          <div v-if="!overview.nodes.length" class="pool-empty">
            <Server class="empty-ico" />
            <p>{{ t('pool.empty') }}</p>
          </div>

          <template v-else>
            <div class="node-table-head" aria-hidden="true">
              <span>{{ t('pool.colNode') }}</span>
              <span>{{ t('pool.colStatus') }}</span>
              <span>{{ t('pool.colLoad') }}</span>
              <span>{{ t('pool.colTraffic') }}</span>
              <span class="is-right">{{ t('pool.colActions') }}</span>
            </div>

            <div
              v-for="node in overview.nodes"
              :key="node.id"
              class="node-entry"
              :class="{ 'is-revoked': node.state === 'revoked' }"
            >
              <div class="node-row">
                <div class="node-col-main">
                  <div class="node-title-row">
                    <strong class="node-title">{{ node.label || host(node.url) }}</strong>
                    <span v-if="node.official" class="official-tag">
                      {{ t('pool.officialShort') }}
                    </span>
                  </div>
                  <div class="node-sub-row">
                    <span v-if="node.region" class="node-region">{{ node.region }}</span>
                    <span v-if="node.region" class="meta-dot">·</span>
                    <code class="node-host">{{ host(node.url) }}</code>
                    <template v-if="node.contributor">
                      <span class="meta-dot">·</span>
                      <a
                        v-if="node.contributor_url"
                        :href="node.contributor_url"
                        target="_blank"
                        rel="noopener noreferrer"
                        class="contributor-link"
                      >
                        <span>{{ node.contributor }}</span>
                        <ArrowUpRight class="ico-xs" />
                      </a>
                      <span v-else class="contributor-text">{{ node.contributor }}</span>
                    </template>
                  </div>
                </div>

                <div class="node-col-status">
                  <span
                    class="health-inline"
                    :class="{
                      'is-healthy': node.healthy && node.state === 'active',
                      'is-warn': node.state === 'draining' || node.state === 'pending',
                    }"
                  >
                    <span class="health-dot" />
                    <span>
                      {{
                        t(
                          node.state === 'active' && !node.healthy
                            ? 'offline'
                            : 'pool.' + node.state,
                        )
                      }}
                    </span>
                  </span>
                </div>

                <div class="node-col-load">
                  <strong class="cell-primary">{{ node.connections }} / {{ node.capacity }}</strong>
                  <span class="cell-secondary">
                    {{ t('pool.rate', { rate: node.mbps, accounts: node.accounts }) }}
                  </span>
                </div>

                <div class="node-col-traffic">
                  <div class="traffic-top">
                    <strong class="cell-primary">{{ size(node.used_bytes) }}</strong>
                    <span class="cell-secondary">
                      {{ node.quota_bytes ? `/ ${size(node.quota_bytes)}` : t('pool.unlimitedQuota') }}
                    </span>
                  </div>
                  <div class="meter-track">
                    <div
                      class="meter-fill is-brand"
                      :style="{
                        width: node.quota_bytes
                          ? `${usagePercent(node.used_bytes, node.quota_bytes)}%`
                          : '0%',
                      }"
                    />
                  </div>
                </div>

                <div class="node-col-actions">
                  <template v-if="node.state !== 'revoked'">
                    <button
                      type="button"
                      class="row-ico-btn"
                      :class="{ 'is-active': editingNodeId === node.id }"
                      :title="t('pool.editMeta')"
                      :aria-label="t('pool.editMeta')"
                      :disabled="busy"
                      @click="editingNodeId = editingNodeId === node.id ? '' : node.id"
                    >
                      <Pencil class="ico-xs" />
                    </button>

                    <div v-if="actions[node.state].length" class="row-menu-wrap" @click.stop>
                      <button
                        type="button"
                        class="row-ico-btn"
                        :aria-label="t('moreActions')"
                        :aria-expanded="openMenuId === node.id"
                        :disabled="busy"
                        @click="openMenuId = openMenuId === node.id ? '' : node.id"
                      >
                        <MoreHorizontal class="ico-sm" />
                      </button>

                      <div v-if="openMenuId === node.id" class="row-dropdown" role="menu">
                        <button
                          v-for="action in actions[node.state]"
                          :key="action"
                          type="button"
                          role="menuitem"
                          class="dropdown-item"
                          :class="{ 'is-danger': action === 'revoke' }"
                          :disabled="busy"
                          @click="changeNode(node, action)"
                        >
                          {{ t('pool.' + action) }}
                        </button>
                      </div>
                    </div>
                  </template>
                </div>
              </div>

              <NodeMetaDialog
                v-if="editingNodeId === node.id"
                :node="node"
                :busy="busy"
                @save="saveNodeMeta"
                @cancel="editingNodeId = ''"
              />
            </div>
          </template>
        </div>
      </template>
    </section>
  </main>
</template>

<style src="./admin.css"></style>
