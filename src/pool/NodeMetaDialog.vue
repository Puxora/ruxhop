<script setup lang="ts">
import { reactive, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { NodeMetaPayload, RelayNode } from './types'

const props = defineProps<{
  node: RelayNode
  busy?: boolean
}>()

const emit = defineEmits<{
  save: [payload: NodeMetaPayload]
  cancel: []
}>()

const { t } = useI18n()
const form = reactive({
  region: props.node.region || '',
  label: props.node.label || '',
  contributor: props.node.contributor || '',
  contributor_url: props.node.contributor_url || '',
})

watch(
  () => props.node,
  (node) => {
    form.region = node.region || ''
    form.label = node.label || ''
    form.contributor = node.contributor || ''
    form.contributor_url = node.contributor_url || ''
  },
)

function submit() {
  emit('save', {
    id: props.node.id,
    region: form.region.trim().toLowerCase(),
    label: form.label.trim(),
    contributor: form.contributor.trim(),
    contributor_url: form.contributor_url.trim(),
  })
}
</script>

<template>
  <form class="meta-editor" @submit.prevent="submit">
    <div class="meta-grid">
      <label class="field-label">
        {{ t('pool.nodeLabel') }}
        <input
          v-model="form.label"
          class="text-input"
          maxlength="64"
          :placeholder="t('pool.nodeLabelPlaceholder')"
        />
      </label>
      <label class="field-label">
        {{ t('pool.region') }}
        <input
          v-model="form.region"
          class="text-input"
          pattern="[a-z0-9\-]{0,32}"
          maxlength="32"
          placeholder="jp-tokyo"
        />
      </label>
      <label class="field-label">
        {{ t('pool.contributor') }}
        <input
          v-model="form.contributor"
          class="text-input"
          maxlength="64"
          :placeholder="t('pool.contributorPlaceholder')"
        />
      </label>
      <label class="field-label">
        {{ t('pool.contributorUrl') }}
        <input
          v-model="form.contributor_url"
          type="url"
          class="text-input"
          maxlength="255"
          :placeholder="t('pool.contributorUrlPlaceholder')"
        />
      </label>
    </div>

    <div class="meta-actions">
      <button type="button" class="btn btn-secondary btn-sm" :disabled="busy" @click="emit('cancel')">
        {{ t('cancel') }}
      </button>
      <button type="submit" class="btn btn-primary btn-sm" :disabled="busy">
        {{ t('save') }}
      </button>
    </div>
  </form>
</template>
