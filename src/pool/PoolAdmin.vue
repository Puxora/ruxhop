<script setup lang="ts">
import { computed, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Activity, ArrowRight, Copy, LogOut, Plus, RefreshCw, Server, ShieldCheck } from 'lucide-vue-next'
import { size } from '../i18n'
import { request } from './api'
import AccountControl from './AccountControl.vue'

type State = 'pending' | 'active' | 'draining' | 'paused' | 'revoked'
type Action = 'resume' | 'drain' | 'pause' | 'revoke'
interface RelayNode {
  id: string
  url: string
  region: string
  official: boolean
  state: State
  healthy: boolean
  accounts: number
  connections: number
  capacity: number
  mbps: number
  quota_bytes: number
  used_bytes: number
}
interface Overview {
  nodes: RelayNode[]
  accounts: number
  devices: number
  account_mbps: number
}
const { t } = useI18n()
const host = (url: string) => new URL(url).host
const token = ref('')
const overview = ref<Overview>()
const busy = ref(false)
const error = ref('')
const adding = ref(false)
const url = ref('')
const region = ref('')
const invitation = ref('')
const copied = ref(false)
const accounts = ref(false)
let timer: number
const active = computed(() => overview.value?.nodes.filter(n => n.healthy) || [])
const metrics = computed(() => [
  { key: 'healthy', value: active.value.length },
  { key: 'connections', value: active.value.reduce((sum, n) => sum + n.connections, 0) },
  { key: 'accounts', value: overview.value?.accounts },
  { key: 'devices', value: overview.value?.devices },
])
const actions: Record<State, Action[]> = {
  pending: ['revoke'], active: ['drain', 'pause', 'revoke'],
  draining: ['resume', 'pause', 'revoke'], paused: ['resume', 'revoke'], revoked: [],
}

function reset() {
  invitation.value = error.value = ''
  copied.value = adding.value = false
  clearTimeout(timer)
}
function exit() {
  reset()
  overview.value = undefined
  accounts.value = false
  token.value = ''
}
onUnmounted(exit)

async function refresh(before?: () => Promise<void>) {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    if (before) await before()
    overview.value = await request<Overview>('pool/overview/get', {}, token.value)
  } catch (status) {
    if (status === 401 || status === 403) exit()
    const reason = status === 409 ? 'duplicate' : status === 422 ? 'badOrigin'
      : status === 401 || status === 403 ? 'invalidKey' : status === 404 ? 'disabled' : 'unavailable'
    error.value = t('pool.' + reason)
  } finally {
    busy.value = false
  }
}

function invite() {
  return refresh(async () => {
    const result = await request<{ invitation: string, expires: number }>(
      'pool/invite/create', { url: url.value, region: region.value }, token.value,
    )
    invitation.value = result.invitation
    url.value = region.value = ''
    timer = window.setTimeout(reset, Math.max(0, result.expires * 1000 - Date.now()))
  })
}

async function copy() {
  try {
    await navigator.clipboard.writeText(invitation.value)
    copied.value = true
  } catch {
    error.value = t('pool.manualCopy')
  }
}

function change(node: RelayNode, action: Action) {
  if ((action === 'revoke' || action === 'pause') &&
      !window.confirm(t('pool.confirm', { action: t('pool.' + action), url: node.url }))) return
  return refresh(async () => {
    await request('pool/node/update', { id: node.id, action }, token.value)
  })
}
</script>

<template>
  <main class="pool-page">
    <form v-if="!overview" class="pool-login" @submit.prevent="refresh()">
      <ShieldCheck class="login-mark" />
      <h1>{{ t('pool.console') }}</h1>
      <label class="field-label">{{ t('pool.key') }}
        <input v-model.trim="token" type="password" class="text-input" autocomplete="off" required />
      </label>
      <p v-if="error" class="banner is-danger" role="alert">{{ error }}</p>
      <button class="btn btn-primary" :disabled="busy">{{ t('pool.enter') }}<ArrowRight /></button>
    </form>

    <section v-else class="pool-body">
      <header>
        <div class="brand"><img src="/ruxhop.png" alt="" width="32" /><h1>{{ t('pool.console') }}</h1></div>
        <nav>
          <button type="button" class="icon-btn" :aria-label="t('pool.refresh')" :disabled="busy" @click="refresh()"><RefreshCw /></button>
          <button type="button" class="icon-btn" :aria-label="t('pool.exit')" :disabled="busy" @click="exit"><LogOut /></button>
        </nav>
      </header>
      <div class="pool-metrics">
        <div v-for="metric in metrics" :key="metric.key">
          <span>{{ t('pool.' + metric.key) }}</span>
          <strong>{{ metric.value }}</strong>
        </div>
      </div>
      <div class="pool-bar">
        <nav>
          <button v-for="view in ['nodes', 'accounts']" :key="view" type="button"
            :aria-pressed="accounts === (view === 'accounts')" @click="accounts = view === 'accounts'">
            {{ t('pool.' + view) }}
          </button>
        </nav>
        <button v-if="!accounts && !adding" type="button" class="btn btn-primary" @click="adding = true">
          <Plus />{{ t('pool.add') }}
        </button>
      </div>
      <p v-if="error" class="banner is-danger" role="alert">{{ error }}</p>
      <AccountControl v-if="accounts" :token="token" :rate="overview.account_mbps" @changed="refresh()" />
      <template v-else>
        <form v-if="adding" class="pool-form" @submit.prevent="invite">
          <template v-if="!invitation">
            <label class="field-label">{{ t('pool.origin') }}
              <input v-model.trim="url" type="url" required class="text-input" :placeholder="t('serverExample')" />
            </label>
            <label class="field-label region">{{ t('pool.region') }}
              <input v-model.trim="region" class="text-input" pattern="[a-z0-9\-]{0,32}" maxlength="32" />
            </label>
            <button class="btn btn-primary" :disabled="busy">{{ t('pool.create') }}</button>
          </template>
          <template v-else>
            <label class="field-label">{{ t('pool.once') }}
              <input class="text-input" readonly :value="invitation" />
            </label>
            <button class="btn btn-primary" type="button" @click="copy">
              <Copy />{{ t(copied ? 'pool.copied' : 'pool.copy') }}
            </button>
          </template>
          <button class="btn btn-ghost" type="button" :disabled="busy" @click="reset">
            {{ t(invitation ? 'pool.close' : 'cancel') }}
          </button>
        </form>
        <div class="pool-list">
          <div v-if="!overview.nodes.length" class="pool-empty">
            <Server />{{ t('pool.empty') }}
          </div>
          <article v-for="node in overview.nodes" :key="node.id">
            <div class="node-info">
              <strong>{{ host(node.url) }}</strong>
              <span>{{ t(node.official ? 'pool.official' : 'pool.community') }} {{ node.region }}</span>
            </div>
            <span class="node-state" :class="{ healthy: node.healthy }">
              <Activity />{{ t(node.state === 'active' && !node.healthy ? 'offline' : 'pool.' + node.state) }}
            </span>
            <div class="node-info">
              <strong>{{ t('pool.capacity', { used: node.connections, max: node.capacity }) }}</strong>
              <span>{{ t('pool.rate', { rate: node.mbps, accounts: node.accounts }) }}</span>
            </div>
            <div class="node-info">
              <strong>{{ size(node.used_bytes) }}</strong>
              <span>{{ node.quota_bytes ? t('pool.quota', { size: size(node.quota_bytes) }) : t('pool.usage') }}</span>
            </div>
            <nav>
              <button v-for="action in actions[node.state]" :key="action" type="button" :disabled="busy"
                :class="{ danger: action === 'revoke' }" @click="change(node, action)">
                {{ t('pool.' + action) }}
              </button>
            </nav>
          </article>
        </div>
      </template>
    </section>
  </main>
</template>

<style src="./admin.css"></style>
