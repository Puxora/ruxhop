<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Network } from 'lucide-vue-next'
import type { PoolInfo } from '../account'

const props = defineProps<{
  pool: PoolInfo
  busy?: boolean
  update: (community: boolean) => Promise<void>
}>()
const { t } = useI18n()
const confirming = ref(false)
const saving = ref(false)
const failed = ref(false)

async function toggle() {
  if (!props.pool.community && !confirming.value) {
    confirming.value = true
    return
  }
  confirming.value = false
  saving.value = true
  failed.value = false
  try {
    await props.update(!props.pool.community)
  } catch {
    failed.value = true
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <button type="button" class="group-row" role="switch"
    :disabled="busy || saving || confirming" :aria-checked="pool.community" @click="toggle">
    <span class="settings-icon-tile" aria-hidden="true">
      <Network />
    </span>
    <div class="info">
      <span class="info-title">{{ t('pool.allow') }}</span>
      <span class="info-sub" aria-live="polite">
        {{ failed ? t('pool.changeFailed') : t('pool.current', {
          source: t('pool.' + pool.source), rate: pool.account_mbps,
        }) }}
      </span>
    </div>
    <span class="toggle-track" :class="{ 'is-on': pool.community }" />
  </button>
  <div v-if="confirming" class="pool-confirm">
    <p>{{ t('pool.disclosure') }}</p>
    <div class="btn-row">
      <button type="button" class="btn btn-secondary" @click="confirming = false">{{ t('cancel') }}</button>
      <button type="button" class="btn btn-primary" :disabled="busy" @click="toggle">{{ t('pool.allow') }}</button>
    </div>
  </div>
</template>

<style scoped>
.pool-confirm {
  padding: 14px;
  border-top: 1px solid var(--line);
  background: var(--surface-subtle);
}

.pool-confirm p {
  margin: 0 0 12px;
  text-align: start;
  color: var(--ink-secondary);
  font-size: 12.5px;
  line-height: 1.5;
}
</style>
