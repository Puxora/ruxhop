<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Cloud, Server } from 'lucide-vue-next'
import SmoothSwitch, { type SwitchOption } from '../SmoothSwitch.vue'
import { normalizeCenterUrl, useServiceConfig, type ServiceMode } from '../../composables/useServiceConfig'
import { loginOptions } from '../../pool/oauth'

const { t, te } = useI18n()
const { serviceMode, selfHostedUrl, setServiceMode, setSelfHostedUrl, commitSelfHostedUrl } =
  useServiceConfig()

const draftUrl = ref(selfHostedUrl.value)
const testing = ref(false)
const testResult = ref<{ ok: boolean; text: string } | null>(null)

const isOfficial = computed(() => serviceMode.value === 'official')
const modeOptions = computed<SwitchOption<ServiceMode>[]>(() => [
  { value: 'official', label: t('service.official') },
  { value: 'selfhosted', label: t('service.selfhosted') },
])

watch(selfHostedUrl, (next) => {
  if (next !== draftUrl.value) draftUrl.value = next
})

function onModeChange(value: string) {
  if (value === 'official' || value === 'selfhosted') {
    setServiceMode(value)
    testResult.value = null
  }
}

function handleUrlInput(event: Event) {
  const value = (event.target as HTMLInputElement).value
  draftUrl.value = value
  setSelfHostedUrl(value)
  testResult.value = null
}

function handleUrlBlur() {
  if (!draftUrl.value.trim()) return
  try {
    const normalized = normalizeCenterUrl(draftUrl.value)
    draftUrl.value = normalized
    setSelfHostedUrl(normalized)
  } catch {
    // Keep draft as-is until user finishes editing.
  }
}

async function testConnection() {
  if (testing.value || !draftUrl.value.trim()) return
  testing.value = true
  testResult.value = null
  const start = performance.now()
  try {
    const normalized = commitSelfHostedUrl(draftUrl.value)
    draftUrl.value = normalized
    await loginOptions(true, normalized)
    const elapsed = Math.max(1, Math.round(performance.now() - start))
    testResult.value = { ok: true, text: `${elapsed}ms` }
  } catch (e) {
    const key = typeof e === 'string' && te('error.' + e) ? 'error.' + e : 'service.connectFailed'
    testResult.value = { ok: false, text: t(key) }
  } finally {
    testing.value = false
  }
}
</script>

<template>
  <div class="win-service-block">
    <div class="section-bar">
      <span class="section-label">{{ t('service.section') }}</span>
    </div>

    <div class="group-card">
      <div class="group-row">
        <span class="settings-icon-tile" aria-hidden="true">
          <Cloud />
        </span>
        <div class="info">
          <span class="info-title">{{ t('service.section') }}</span>
        </div>
        <SmoothSwitch
          :model-value="serviceMode"
          :options="modeOptions"
          :label="t('service.section')"
          @update:model-value="onModeChange"
        />
      </div>

      <div v-if="!isOfficial" class="group-row win-service-url-row">
        <span class="settings-icon-tile" aria-hidden="true">
          <Server />
        </span>
        <div class="win-service-url-field">
          <input
            :value="draftUrl"
            type="url"
            class="win-service-url-input"
            :placeholder="t('service.centerPlaceholder')"
            :aria-label="t('centerServer')"
            autocomplete="url"
            spellcheck="false"
            @input="handleUrlInput"
            @blur="handleUrlBlur"
            @keydown.enter.prevent="testConnection"
          />
          <span v-if="testResult && !testResult.ok" class="win-service-err">{{ testResult.text }}</span>
        </div>
        <button
          type="button"
          class="win-pill-cta win-service-test-btn"
          :class="{ 'is-ready': Boolean(draftUrl.trim()) }"
          :disabled="testing || !draftUrl.trim()"
          @click="testConnection"
        >
          {{ testing ? t('service.testing') : testResult?.ok ? testResult.text : t('service.test') }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.win-service-block {
  margin-bottom: 14px;
}

.win-service-url-row {
  gap: 12px;
}

.win-service-url-field {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.win-service-url-input {
  width: 100%;
  min-width: 0;
  border: none;
  background: transparent;
  color: var(--ink);
  font-family: var(--mono);
  font-size: 13px;
  outline: none;
  padding: 2px 0;
}

.win-service-url-input::placeholder {
  color: var(--win-ink-3);
}

.win-service-err {
  font-size: 11.5px;
  color: var(--win-danger);
}

.win-service-test-btn {
  height: 30px;
  padding: 0 13px;
  font-size: 12px;
}

.win-service-test-btn:not(.is-ready) {
  background: var(--win-soft);
  color: var(--win-ink-3);
}
</style>
