<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, Copy } from 'lucide-vue-next'
import AppTooltip from './AppTooltip.vue'
import { formatMiddleEllipsis } from '../utils/format'

const props = defineProps<{
  id: string
}>()

const emit = defineEmits<{
  copied: []
}>()

const { t } = useI18n()
const copied = ref(false)
let resetTimer = 0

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
    // Ignore clipboard rejection
  }
}

onBeforeUnmount(() => {
  window.clearTimeout(resetTimer)
})
</script>

<template>
  <div class="id-row">
    <div class="id-row-meta">
      <span class="id-row-label">{{ t('deviceId') }}</span>
      <AppTooltip :content="id" break-all>
        <span class="id-row-value">{{ shortId }}</span>
      </AppTooltip>
    </div>

    <AppTooltip :content="t(copied ? 'copied' : 'copyId')">
      <button
        type="button"
        class="icon-btn id-copy-btn"
        :class="{ 'is-copied': copied }"
        :aria-label="t('copyId')"
        @click="copyId"
      >
        <component :is="copied ? Check : Copy" />
      </button>
    </AppTooltip>
  </div>
</template>
