<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Ban, Check, Gauge, RotateCcw, Search, ShieldCheck, X } from 'lucide-vue-next'
import ProviderIcon from '../components/ProviderIcon.vue'
import { request } from './api'
import type { AccountFilter, AccountItem } from './types'

const props = defineProps<{
  token: string
  rate: number
  demoAccounts?: AccountItem[]
  customCount?: number
  blockedCount?: number
}>()

const emit = defineEmits<{
  changed: []
  demoUpdate: [payload: { username: string; mbps?: number | null; blocked?: boolean }]
}>()

const { t } = useI18n()
const rows = ref<AccountItem[]>([])
const more = ref(false)
const busy = ref(false)
const failed = ref(false)
const search = ref('')
const activeFilter = ref<AccountFilter>('all')
const editing = ref('')
const override = ref<number | ''>('')

let searchTimer = 0

const filterTabs = computed<Array<{ key: AccountFilter; label: string; count?: number }>>(() => [
  { key: 'all', label: t('pool.filterAll') },
  { key: 'custom_rate', label: t('pool.filterCustomRate'), count: props.customCount },
  { key: 'blocked', label: t('pool.filterBlocked'), count: props.blockedCount },
])

function formatRelative(ts: number): string {
  if (!ts) return t('pool.neverActive')
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - ts)
  if (diff < 60) return t('pool.lastActive', { time: t('pool.justNow') })
  if (diff < 3600) return t('pool.lastActive', { time: t('pool.minsAgo', { n: Math.floor(diff / 60) }) })
  if (diff < 86400) return t('pool.lastActive', { time: t('pool.hoursAgo', { n: Math.floor(diff / 3600) }) })
  return t('pool.lastActive', { time: t('pool.daysAgo', { n: Math.floor(diff / 86400) }) })
}

function knownProvider(value: string): 'github' | 'google' | 'linuxdo' | null {
  if (value === 'github' || value === 'google' || value === 'linuxdo') return value
  return null
}

function filterDemoRows(): AccountItem[] {
  const source = props.demoAccounts || []
  const q = search.value.trim().toLowerCase()
  return source.filter((item) => {
    if (activeFilter.value === 'custom_rate' && item.mbps === null) return false
    if (activeFilter.value === 'blocked' && !item.blocked) return false
    if (!q) return true
    return (
      item.username.toLowerCase().includes(q) ||
      item.providers.some((p) => p.handle.toLowerCase().includes(q))
    )
  })
}

async function load(append = false) {
  if (props.demoAccounts) {
    rows.value = filterDemoRows()
    more.value = false
    return
  }
  busy.value = true
  failed.value = false
  try {
    const result = await request<{ items: AccountItem[]; more: boolean }>(
      'pool/account/list',
      {
        after: append ? rows.value.at(-1)?.username : undefined,
        query: search.value.trim(),
        filter: activeFilter.value,
      },
      props.token,
    )
    rows.value = append ? [...rows.value, ...result.items] : result.items
    more.value = result.more
  } catch {
    failed.value = true
  } finally {
    busy.value = false
  }
}

function startEdit(row: AccountItem) {
  editing.value = row.username
  override.value = row.mbps ?? ''
}

async function saveRate(row: AccountItem, resetDefault = false) {
  if (!window.confirm(t('pool.rateWarning'))) return
  const mbps = resetDefault ? null : override.value ? Number(override.value) : null
  if (props.demoAccounts) {
    emit('demoUpdate', { username: row.username, mbps })
    editing.value = ''
    rows.value = filterDemoRows()
    return
  }
  busy.value = true
  failed.value = false
  try {
    await request('pool/account/update', { username: row.username, mbps }, props.token)
    row.mbps = mbps
    editing.value = ''
    emit('changed')
    if (activeFilter.value === 'custom_rate' && mbps === null) {
      await load(false)
    }
  } catch {
    failed.value = true
  } finally {
    busy.value = false
  }
}

async function toggleBlock(row: AccountItem) {
  const nextBlocked = !row.blocked
  const msg = t(nextBlocked ? 'pool.blockConfirm' : 'pool.unblockConfirm', { name: row.username })
  if (!window.confirm(msg)) return

  if (props.demoAccounts) {
    emit('demoUpdate', { username: row.username, blocked: nextBlocked })
    rows.value = filterDemoRows()
    return
  }
  busy.value = true
  failed.value = false
  try {
    await request('pool/account/update', { username: row.username, blocked: nextBlocked }, props.token)
    row.blocked = nextBlocked
    emit('changed')
    if (activeFilter.value === 'blocked' && !nextBlocked) {
      await load(false)
    }
  } catch {
    failed.value = true
  } finally {
    busy.value = false
  }
}

watch(activeFilter, () => {
  void load(false)
})

watch(search, () => {
  window.clearTimeout(searchTimer)
  searchTimer = window.setTimeout(() => {
    void load(false)
  }, 180)
})

watch(
  () => props.demoAccounts,
  () => {
    if (props.demoAccounts) rows.value = filterDemoRows()
  },
  { deep: true },
)

onMounted(() => {
  void load(false)
})
</script>

<template>
  <div class="account-panel">
    <div class="account-toolbar">
      <div class="search-box">
        <Search class="search-ico" />
        <input
          v-model="search"
          type="search"
          class="search-input"
          :placeholder="t('pool.searchAccount')"
          :aria-label="t('pool.searchAccount')"
        />
        <button
          v-if="search"
          type="button"
          class="search-clear"
          :aria-label="t('cancel')"
          @click="search = ''"
        >
          <X />
        </button>
      </div>

      <div class="filter-pills" role="tablist">
        <button
          v-for="tab in filterTabs"
          :key="tab.key"
          type="button"
          class="filter-pill"
          :class="{ 'is-active': activeFilter === tab.key }"
          :aria-pressed="activeFilter === tab.key"
          @click="activeFilter = tab.key"
        >
          <span>{{ tab.label }}</span>
          <span v-if="tab.count" class="pill-count">{{ tab.count }}</span>
        </button>
      </div>
    </div>

    <p v-if="failed" class="banner is-danger" role="alert">{{ t('pool.unavailable') }}</p>

    <div class="pool-card-list">
      <div v-if="!rows.length && !busy && !failed" class="pool-empty">
        <p>{{ t(search || activeFilter !== 'all' ? 'pool.noMatch' : 'pool.noAccounts') }}</p>
      </div>

      <article
        v-for="row in rows"
        :key="row.username"
        class="account-row"
        :class="{ 'is-blocked': row.blocked }"
      >
        <div class="account-identity">
          <div class="account-avatar" :class="{ 'is-blocked': row.blocked }">
            {{ row.username.slice(0, 1).toUpperCase() }}
          </div>
          <div class="account-meta">
            <div class="account-name-line">
              <strong class="account-name">{{ row.username }}</strong>
              <span v-if="row.blocked" class="status-chip is-danger">
                {{ t('pool.blockedTag') }}
              </span>
              <span v-else class="status-chip" :class="row.community ? 'is-brand' : 'is-neutral'">
                {{ t(row.community ? 'pool.community' : 'pool.official') }}
              </span>
            </div>
            <div class="account-sub-line">
              <span>{{ t('pool.deviceCount', { count: row.devices }) }}</span>
              <span class="meta-dot">·</span>
              <span>{{ formatRelative(row.last_active) }}</span>
              <template v-for="linked in row.providers" :key="linked.provider + linked.handle">
                <span class="meta-dot">·</span>
                <span class="provider-badge">
                  <ProviderIcon
                    v-if="knownProvider(linked.provider)"
                    :provider="knownProvider(linked.provider)!"
                    :size="12"
                  />
                  <span>{{ linked.handle || linked.provider }}</span>
                </span>
              </template>
            </div>
          </div>
        </div>

        <div class="account-controls">
          <form v-if="editing === row.username" class="rate-inline-form" @submit.prevent="saveRate(row)">
            <input
              v-model.number="override"
              class="text-input rate-input"
              type="number"
              min="1"
              max="10000"
              :aria-label="t('pool.rateLimit')"
              :placeholder="t('pool.defaultRate', { rate })"
            />
            <button type="submit" class="btn btn-primary btn-sm" :disabled="busy">
              <Check class="ico-xs" />
              <span>{{ t('save') }}</span>
            </button>
            <button
              v-if="row.mbps !== null"
              type="button"
              class="btn btn-secondary btn-sm"
              :disabled="busy"
              @click="saveRate(row, true)"
            >
              <RotateCcw class="ico-xs" />
              <span>{{ t('pool.resetRate') }}</span>
            </button>
            <button type="button" class="btn btn-ghost btn-sm" :disabled="busy" @click="editing = ''">
              {{ t('cancel') }}
            </button>
          </form>

          <div v-else class="account-actions">
            <button
              type="button"
              class="rate-badge-btn"
              :class="{ 'is-custom': row.mbps !== null }"
              :disabled="busy"
              @click="startEdit(row)"
            >
              <Gauge class="ico-xs" />
              <span>{{ t('pool.mbps', { rate: row.mbps || rate }) }}</span>
              <span v-if="row.mbps !== null" class="custom-dot" :title="t('pool.customRateTag')" />
            </button>

            <button
              type="button"
              class="restrict-btn"
              :class="{ 'is-restore': row.blocked }"
              :disabled="busy"
              @click="toggleBlock(row)"
            >
              <ShieldCheck v-if="row.blocked" class="ico-xs" />
              <Ban v-else class="ico-xs" />
              <span>{{ t(row.blocked ? 'pool.unblockRelay' : 'pool.blockRelay') }}</span>
            </button>
          </div>
        </div>
      </article>
    </div>

    <button v-if="more" type="button" class="btn btn-secondary btn-block load-more-btn" :disabled="busy" @click="load(true)">
      {{ t('pool.more') }}
    </button>
  </div>
</template>
