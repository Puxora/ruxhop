<script setup lang="ts">
import { ArrowUpRight } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import type { Provider } from '../account'
import ProviderIcon from '../components/ProviderIcon.vue'

defineProps<{ available: Provider[]; disabled?: boolean }>()
defineEmits<{ select: [provider: Provider] }>()
const { t } = useI18n()
</script>

<template>
  <div class="provider-buttons">
    <button
      v-for="(id, index) in available"
      :key="id"
      class="btn btn-block"
      :class="index ? 'btn-secondary' : 'btn-primary'"
      type="button"
      :disabled="disabled"
      @click="$emit('select', id)"
    >
      <ProviderIcon :provider="id" :size="17" />
      <span>{{ t('auth.signIn', { name: t('auth.' + id) }) }}</span>
      <ArrowUpRight class="provider-open" :size="15" />
    </button>
  </div>
</template>

<style scoped>
.provider-buttons {
  display: grid;
  width: 100%;
  gap: 8px;
}

.provider-buttons .btn {
  position: relative;
  min-height: 40px;
  padding: 0 38px;
}

.provider-open {
  position: absolute;
  inset-inline-end: 13px;
  opacity: 0.72;
}
</style>
