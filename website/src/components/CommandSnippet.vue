<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { Check, Copy } from 'lucide-vue-next'
import { useCopy } from '@/composables/useCopy'

const props = defineProps<{
  label?: string
  code: string
}>()

const { t } = useI18n()
const { copiedKey, copy } = useCopy()

function handleCopy() {
  copy(props.code, 'snippet')
}
</script>

<template>
  <div class="cmd-box">
    <div class="cmd-head">
      <span class="cmd-label">{{ label || 'sh' }}</span>
      <button type="button" class="cmd-copy" @click="handleCopy">
        <Check v-if="copiedKey === 'snippet'" class="h-3.5 w-3.5" />
        <Copy v-else class="h-3.5 w-3.5" />
        <span>{{ copiedKey === 'snippet' ? t('common.copied') : t('common.copy') }}</span>
      </button>
    </div>
    <pre class="cmd-pre"><code>{{ code }}</code></pre>
  </div>
</template>

<style scoped>
.cmd-box {
  border-radius: var(--radius-md);
  background: var(--terminal-bg);
  border: 1px solid var(--terminal-line);
  overflow: hidden;
}

.cmd-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 9px 12px 9px 14px;
  background: var(--terminal-surface);
  border-bottom: 1px solid var(--terminal-line);
}

.cmd-label {
  font-family: var(--font-mono);
  font-size: 11px;
  letter-spacing: 0.05em;
  text-transform: uppercase;
  color: var(--terminal-muted);
}

.cmd-copy {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 4px 10px;
  border-radius: 6px;
  border: 1px solid var(--terminal-line);
  background: transparent;
  color: var(--terminal-muted);
  font-size: 12px;
  cursor: pointer;
  transition: color 150ms ease, border-color 150ms ease;
}

.cmd-copy:hover {
  color: var(--terminal-ink);
  border-color: var(--terminal-prompt);
}

.cmd-pre {
  margin: 0;
  padding: 14px 16px;
  overflow-x: auto;
  font-family: var(--font-mono);
  font-size: 13px;
  line-height: 1.65;
  color: var(--terminal-ink);
}
</style>
