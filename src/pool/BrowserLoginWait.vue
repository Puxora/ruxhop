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
  return state.value.ready ? 'auth.waiting' : 'connecting'
})
</script>

<template>
  <div class="browser-wait">
    <div role="status" aria-live="polite" class="wait-status" :class="{ 'has-error': failed && state.copy !== 'copied' }">
      <Check v-if="state.copy === 'copied'" />
      <CircleAlert v-else-if="failed" />
      <LoaderCircle v-else class="spinner" />
      <span>{{ t(message) }}</span>
    </div>
    <button type="button" class="btn btn-primary btn-block" :disabled="!state.ready || state.opening"
      @click="login.open">
      <ArrowUpRight />{{ t(state.opening ? 'auth.opening' : 'auth.reopen') }}
    </button>
    <button type="button" class="btn btn-secondary btn-block" :disabled="!state.ready || state.copy === 'busy'"
      @click="login.copy">
      <Check v-if="state.copy === 'copied'" /><Copy v-else />
      {{ t(state.copy === 'copied' ? 'copied' : 'auth.copy') }}
    </button>
    <button type="button" class="btn btn-ghost btn-block" @click="login.cancel">{{ t('cancel') }}</button>
  </div>
</template>

<style scoped>
.browser-wait { display: grid; gap: 10px; min-width: 0; }
.wait-status { display: flex; gap: 10px; align-items: center; min-height: 40px; color: var(--ink-secondary); }
.wait-status svg { width: 18px; height: 18px; flex: none; color: var(--brand-text); }
.wait-status.has-error { color: var(--danger); }
.spinner { animation: spin 1s linear infinite; }
</style>
