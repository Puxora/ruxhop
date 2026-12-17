<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { size } from '../i18n'
import { centerLinkContext } from '../composables/useServiceConfig'
import { linkLabel, resolveLinkLabelKey, traversalStatus, type LinkInfo } from '../utils/links'
import type { Center } from '../account'

const props = defineProps<{ link?: LinkInfo | null; idle: string; center?: Center | null }>()
const { t, locale } = useI18n()
const linkContext = computed(() => centerLinkContext(props.center))
const rows = computed(() => {
  const link = props.link
  if (!link) return []
  const flow = (tx: number, rx: number) => t('linkBytes', { tx: size(tx), rx: size(rx) })
  return [
    ['currentPath', linkLabel(link, t, linkContext.value)],
    ['natTraversal', t(traversalStatus(link))],
    ['linkLoss', link.loss == null ? '' : (link.loss / 100).toLocaleString(locale.value, { style: 'percent', maximumFractionDigits: 2 })],
    ['directTraffic', flow(link.directTx, link.directRx)],
    ['relayTraffic', flow(link.relayTx, link.relayRx)],
    ['relayAddress', link.relay || ''],
  ].filter((row) => row[1])
})
function time(at: number) {
  return new Date(at * 1000).toLocaleTimeString(locale.value, { hour12: false })
}
</script>

<template>
  <details class="connection">
    <summary>{{ t('linkDetails') }}</summary>
    <template v-if="link">
      <dl>
        <template v-for="[label, value] in rows" :key="label">
          <dt>{{ t(label) }}</dt>
          <dd>{{ value }}</dd>
        </template>
      </dl>
      <div v-if="link.partial" role="status">{{ t('partialTraffic') }}</div>
      <ol v-if="link.changes.length" :aria-label="t('changeHistory')">
        <li v-for="(change, i) in link.changes" :key="i">
          <time>{{ time(change.at) }}</time> {{ t(resolveLinkLabelKey(change.label, linkContext)) }}
        </li>
      </ol>
    </template>
    <p v-else>{{ idle }}</p>
  </details>
</template>

<style scoped>
.connection {
  --space: 8px;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  color: var(--muted);
  min-width: 0;
}
summary {
  cursor: pointer;
  padding-block: var(--space);
  color: var(--ink);
  font-weight: 600;
}
dl {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  gap: var(--space);
}
dd {
  color: var(--ink);
  overflow-wrap: anywhere;
  text-align: right;
  user-select: text;
}
ol {
  border-top: 1px solid var(--line);
  margin-top: var(--space);
  padding-top: var(--space);
}
li { line-height: 1.7; }
time { margin-inline-end: var(--space); }
</style>
