<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, Copy } from 'lucide-vue-next'
import AppTooltip from './AppTooltip.vue'
import { formatMiddleEllipsis } from '../utils/format'

const props = defineProps<{
  id: string
  localName?: string
  statusText?: string
  online?: boolean
}>()

const emit = defineEmits<{
  copied: []
  failed: []
}>()

const { t } = useI18n()
const copied = ref(false)
let resetTimer = 0

const local = computed(() => props.localName !== undefined)
const shortId = computed(() => formatMiddleEllipsis(props.id, 8, 8))

async function copyId() {
  try {
    await navigator.clipboard.writeText(props.id)
    copied.value = true
    emit('copied')
    window.clearTimeout(resetTimer)
    resetTimer = window.setTimeout(() => {
      copied.value = false
    }, 1800)
  } catch {
    copied.value = false
    emit('failed')
  }
}

onBeforeUnmount(() => {
  window.clearTimeout(resetTimer)
})
</script>

<template>
  <div :class="local ? 'device-row local-device' : 'id-row'">
    <div :class="local ? 'device-main' : 'id-contents'">
      <span
        v-if="local"
        class="device-avatar"
        :class="{ 'is-online': online }"
        aria-hidden="true"
      >
        <slot />
      </span>
      <div :class="local ? 'info' : 'id-row-meta'">
        <span v-if="local" class="local-heading">
          <AppTooltip :content="localName" only-when-truncated>
            <bdi class="info-title">{{ localName }}</bdi>
          </AppTooltip>
          <span class="pill is-active">{{ t('thisDevice') }}</span>
        </span>
        <span v-else class="id-row-label">{{ t('deviceId') }}</span>

        <span v-if="local && statusText" class="info-sub">{{ statusText }}</span>
        <AppTooltip v-else :content="id" break-all>
          <span class="id-row-value" dir="ltr" tabindex="0">
            <span class="sr-only">{{ id }}</span>
            <span aria-hidden="true">{{ shortId }}</span>
          </span>
        </AppTooltip>
      </div>
    </div>

    <AppTooltip v-if="!(local && statusText)" :content="t(copied ? 'copied' : 'copyId')">
      <button
        type="button"
        class="icon-btn"
        :class="{ 'id-copy-btn': !local, 'is-copied': copied }"
        :aria-label="t('copyId')"
        @click="copyId"
      >
        <component :is="copied ? Check : Copy" />
      </button>
    </AppTooltip>
  </div>
</template>

<style scoped>
.id-contents { display: contents; }
.local-heading {
  --label-gap: 6px;
  display: flex;
  align-items: center;
  gap: var(--label-gap);
  min-width: 0;
}
.local-device .device-avatar {
  color: var(--brand-text);
  background: var(--brand-soft);
}
.local-device .id-row-value { color: var(--muted); }
.local-device .is-copied { color: var(--success); }
@media (pointer: coarse) {
  .local-device .icon-btn {
    --copy-target: 44px;
    width: var(--copy-target);
    height: var(--copy-target);
  }
}
</style>
