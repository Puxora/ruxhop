<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref, watch, nextTick } from 'vue'
import { useI18n } from 'vue-i18n'
import { X } from 'lucide-vue-next'
import AppTooltip from './AppTooltip.vue'

const props = defineProps<{
  title?: string
  dismissible?: boolean
  size?: 'default' | 'wide'
  hideHeader?: boolean
}>()

const emit = defineEmits<{ close: [] }>()
const { t } = useI18n()
const sheet = ref<HTMLElement>()
let previous: HTMLElement | null = null

function focusables() {
  return Array.from(sheet.value?.querySelectorAll<HTMLElement>(
    'button:not(:disabled), input:not(:disabled), textarea:not(:disabled), a[href], summary, [tabindex="0"]',
  ) ?? []).filter((el) => el.getClientRects().length)
}
function onKey(event: KeyboardEvent) {
  if (event.defaultPrevented || document.querySelector('dialog[open]')) return
  if (event.key === 'Escape' && props.dismissible !== false) {
    event.preventDefault()
    emit('close')
  }
  if (event.key !== 'Tab') return
  const list = focusables()
  const index = list.indexOf(document.activeElement as HTMLElement)
  if (index < 0 || (event.shiftKey ? index === 0 : index === list.length - 1)) {
    event.preventDefault()
    const target = event.shiftKey ? list.at(-1) : list[0]
    ;(target ?? sheet.value)?.focus()
  }
}
onMounted(() => {
  previous = document.activeElement as HTMLElement
  sheet.value?.focus({ preventScroll: true })
  document.addEventListener('keydown', onKey)
})
watch(() => props.title, async () => {
  await nextTick()
  sheet.value?.focus({ preventScroll: true })
})
onBeforeUnmount(() => {
  document.removeEventListener('keydown', onKey)
  if (previous?.isConnected) previous.focus({ preventScroll: true })
})
</script>

<template>
  <div class="veil" @click.self="dismissible !== false && emit('close')">
    <section
      ref="sheet"
      class="modal-sheet"
      :class="{ 'is-wide': size === 'wide', 'is-headerless': hideHeader }"
      role="dialog"
      aria-modal="true"
      :aria-label="title"
      tabindex="-1"
    >
      <div v-if="!hideHeader" class="modal-header">
        <h2 v-if="title" class="modal-title break">{{ title }}</h2>
        <div v-else class="modal-title-spacer" />
        <AppTooltip v-if="dismissible !== false" :content="t('close')">
          <button
            type="button"
            class="icon-btn modal-close"
            :aria-label="t('close')"
            @click="emit('close')"
          >
            <X />
          </button>
        </AppTooltip>
      </div>

      <div v-else-if="dismissible !== false" class="modal-float-close">
        <AppTooltip :content="t('close')">
          <button
            type="button"
            class="icon-btn modal-close"
            :aria-label="t('close')"
            @click="emit('close')"
          >
            <X />
          </button>
        </AppTooltip>
      </div>

      <div class="modal-body">
        <slot />
      </div>
      <div v-if="$slots.footer" class="modal-footer">
        <slot name="footer" />
      </div>
    </section>
  </div>
</template>
