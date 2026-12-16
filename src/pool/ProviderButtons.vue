<script setup lang="ts">
import { Github, MessageCircle, ArrowUpRight } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import type { Provider } from '../account'

defineProps<{ available: Provider[]; disabled?: boolean }>()
defineEmits<{ select: [provider: Provider] }>()
const { t } = useI18n()
const icons = { linuxdo: MessageCircle, github: Github }
</script>

<template>
  <div class="provider-buttons">
    <button v-for="(id, index) in available" :key="id" class="btn btn-block"
      :class="index ? 'btn-secondary' : 'btn-primary'" type="button"
      :disabled="disabled" @click="$emit('select', id)">
      <component :is="icons[id]" :size="18" />
      {{ t('auth.signIn', { name: t('auth.' + id) }) }}
      <ArrowUpRight class="provider-open" :size="16" />
    </button>
  </div>
</template>

<style scoped>
.provider-buttons { display: grid; width: 100%; gap: 10px; }
.provider-buttons .btn { position: relative; min-height: 44px; }
.provider-open { position: absolute; inset-inline-end: 14px; }
</style>
