<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { X } from 'lucide-vue-next'
import AppTooltip from './AppTooltip.vue'

defineProps<{
  title?: string
  dismissible?: boolean
}>()

const emit = defineEmits<{ close: [] }>()
const { t } = useI18n()
</script>

<template>
  <div class="veil" @click.self="dismissible !== false && emit('close')">
    <section class="modal-sheet" role="dialog" aria-modal="true">
      <div class="modal-header">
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
      <div class="modal-body">
        <slot />
      </div>
      <div v-if="$slots.footer" class="modal-footer">
        <slot name="footer" />
      </div>
    </section>
  </div>
</template>
