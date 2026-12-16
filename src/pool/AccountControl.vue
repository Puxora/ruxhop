<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { request } from './api'

interface Account {
  username: string
  devices: number
  community: boolean
  mbps: number | null
}
const props = defineProps<{ token: string; rate: number }>()
const emit = defineEmits<{ changed: [] }>()
const { t } = useI18n()
const rows = ref<Account[]>([])
const more = ref(false)
const busy = ref(false)
const failed = ref(false)
const editing = ref('')
const override = ref<number | ''>('')

async function load() {
  busy.value = true
  failed.value = false
  try {
    const result = await request<{ items: Account[]; more: boolean }>(
      'pool/account/list', { after: rows.value.at(-1)?.username }, props.token,
    )
    rows.value.push(...result.items)
    more.value = result.more
  } catch {
    failed.value = true
  } finally {
    busy.value = false
  }
}

async function save(row: Account) {
  if (!window.confirm(t('pool.rateWarning'))) return
  busy.value = true
  failed.value = false
  const mbps = override.value || null
  try {
    await request('pool/account/update', { username: row.username, mbps }, props.token)
    row.mbps = mbps
    editing.value = ''
    emit('changed')
  } catch {
    failed.value = true
  } finally {
    busy.value = false
  }
}
onMounted(load)
</script>

<template>
  <div class="pool-list">
    <p v-if="failed" class="banner is-danger" role="alert">{{ t('pool.unavailable') }}</p>
    <p v-if="!rows.length && !busy && !failed" class="pool-empty">{{ t('pool.noAccounts') }}</p>
    <article v-for="row in rows" :key="row.username" class="pool-account">
      <div class="node-info">
        <strong>{{ row.username }}</strong>
        <span>{{ t('pool.deviceCount', { count: row.devices }) }}</span>
      </div>
      <span>{{ t(row.community ? 'pool.allow' : 'pool.official') }}</span>
      <form v-if="editing === row.username" @submit.prevent="save(row)">
        <input v-model.number="override" class="text-input" type="number" min="1" max="10000"
          :aria-label="t('pool.rateLimit')" :placeholder="t('pool.defaultRate', { rate })" />
        <button class="btn btn-primary" :disabled="busy">{{ t('save') }}</button>
        <button class="btn btn-ghost" :disabled="busy" type="button" @click="editing = ''">{{ t('cancel') }}</button>
      </form>
      <nav v-else>
        <span>{{ t('pool.mbps', { rate: row.mbps || rate }) }}</span>
        <button type="button" :disabled="busy" @click="editing = row.username; override = row.mbps || ''">
          {{ t('pool.rateLimit') }}
        </button>
      </nav>
    </article>
    <button v-if="more" type="button" class="btn btn-ghost btn-block" :disabled="busy" @click="load">
      {{ t('pool.more') }}
    </button>
  </div>
</template>
