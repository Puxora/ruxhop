<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowUpRight, Check, CircleAlert, Copy, LoaderCircle } from 'lucide-vue-next'
import type { useBrowserLogin } from './oauth'

const props = defineProps<{ login: ReturnType<typeof useBrowserLogin> }>()
const { t } = useI18n()
const state = computed(() => props.login.state)
const failed = computed(() => state.value.failed || state.value.copy === 'failed')
const message = computed(() => {
  if (state.value.copy === 'failed') return 'auth.copyFailed'
  if (state.value.copy === 'copied') return 'auth.pasteHere'
  if (state.value.failed) return 'auth.openFailed'
  if (state.value.opening) return 'auth.opening'
  return state.value.ready ? 'auth.waiting' : 'auth.preparing'
})
</script>

<template>
  <div class="browser-wait">
    <div
      role="status"
      aria-live="polite"
      class="wait-status"
      :class="{
        'has-error': failed && state.copy !== 'copied',
        'is-copied': state.copy === 'copied',
      }"
    >
      <span class="wait-badge" aria-hidden="true">
        <Check v-if="state.copy === 'copied'" />
        <CircleAlert v-else-if="failed" />
        <LoaderCircle v-else class="spinner" />
      </span>
      <span class="wait-copy">{{ t(message) }}</span>
    </div>

    <button
      type="button"
      class="btn btn-primary btn-block"
      :disabled="!state.ready || state.opening"
      @click="login.open"
    >
      <ArrowUpRight />{{ t('auth.reopen') }}
    </button>

    <div class="btn-row">
      <button
        type="button"
        class="btn btn-secondary"
        :disabled="!state.ready || state.copy === 'busy'"
        @click="login.copy"
      >
        <Check v-if="state.copy === 'copied'" /><Copy v-else />
        {{ t(state.copy === 'copied' ? 'copied' : 'auth.copy') }}
      </button>
      <button type="button" class="btn btn-secondary" @click="login.cancel">
        {{ t('cancel') }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.browser-wait {
  display: flex;
  flex-direction: column;
  gap: 10px;
  min-width: 0;
}

.wait-status {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 18px 14px;
  border-radius: 12px;
  background: var(--surface-subtle);
  border: 1px solid var(--line);
  color: var(--ink-secondary);
  text-align: center;
}

.wait-badge {
  width: 36px;
  height: 36px;
  border-radius: 11px;
  display: grid;
  place-items: center;
  background: var(--surface-elevated);
  box-shadow: var(--shadow-xs);
  color: var(--brand-text);
}

.wait-badge svg {
  width: 18px;
  height: 18px;
}

.wait-copy {
  font-size: 13px;
  font-weight: 520;
  line-height: 1.45;
}

.wait-status.has-error {
  background: var(--danger-soft);
  border-color: transparent;
  color: var(--danger);
}

.wait-status.has-error .wait-badge {
  color: var(--danger);
}

.wait-status.is-copied .wait-badge {
  color: var(--success);
}

.spinner {
  animation: spin 1s linear infinite;
}
</style>
