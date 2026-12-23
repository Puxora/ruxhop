<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowLeft, ChevronRight, Globe, Monitor } from 'lucide-vue-next'
import Artwork from '../Artwork.vue'
import AppTooltip from './AppTooltip.vue'
import HelpHint from './HelpHint.vue'

const props = defineProps<{
  hostname?: string
  internet: boolean
}>()

const emit = defineEmits<{
  submit: [payload: { mode: 'create' | 'join'; name: string; ticket: string }]
  toggleNetwork: []
  login: []
}>()

const { t } = useI18n()
const mode = ref<'create' | 'join'>('create')
const name = ref(props.hostname?.trim() || t('defaultName'))
const nameTouched = ref(false)
const ticket = ref('')

watch(
  () => props.hostname,
  (hostName) => {
    if (hostName && !nameTouched.value) {
      name.value = hostName
    }
  },
  { immediate: true },
)

function openJoin() {
  mode.value = 'join'
}

function backToCreate() {
  mode.value = 'create'
}

function handleSubmit() {
  const trimmedName = name.value.trim()
  if (!trimmedName) return
  if (mode.value === 'join' && !ticket.value.trim()) return
  emit('submit', {
    mode: mode.value,
    name: trimmedName,
    ticket: ticket.value.trim(),
  })
}
</script>

<template>
  <section class="centered-view setup-view">
    <div class="setup-shell">
      <div v-if="mode === 'join'" class="setup-head">
        <AppTooltip :content="t('back')">
          <button
            type="button"
            class="icon-btn"
            :aria-label="t('back')"
            @click="backToCreate"
          >
            <ArrowLeft />
          </button>
        </AppTooltip>
        <h1 class="page-title">{{ t('join') }}</h1>
      </div>

      <header v-else class="setup-hero">
        <Artwork />
        <h1 class="page-title setup-title">{{ t('intro') }}</h1>
      </header>

      <form class="setup-form" @submit.prevent="handleSubmit">
        <div class="setup-card">
          <label class="setup-row setup-input-row">
            <Monitor class="setup-row-icon" />
            <span class="setup-row-label">{{ t('myName') }}</span>
            <input
              v-model="name"
              class="setup-inline-input"
              maxlength="30"
              required
              @input="nameTouched = true"
            />
          </label>

          <button
            type="button"
            class="setup-row setup-switch-row"
            role="switch"
            :aria-checked="internet"
            :aria-description="t('networkInfo')"
            @click="emit('toggleNetwork')"
          >
            <Globe class="setup-row-icon" />
            <span class="setup-row-label-group">
              <span class="setup-row-label">{{ t('network') }}</span>
              <HelpHint :content="t('networkInfo')" />
            </span>
            <span class="toggle-track" :class="{ 'is-on': internet }" />
          </button>

          <label v-if="mode === 'join'" class="setup-ticket-row">
            <span class="setup-ticket-label">{{ t('invitation') }}</span>
            <textarea
              v-model="ticket"
              class="setup-ticket-area"
              :placeholder="t('ticket')"
              required
              rows="3"
              maxlength="2048"
            />
          </label>
        </div>

        <div class="setup-actions">
          <button
            type="submit"
            class="btn btn-primary btn-block"
            :disabled="!name.trim() || (mode === 'join' && !ticket.trim())"
          >
            {{ mode === 'create' ? t('create') : t('joinShort') }}
          </button>

          <button
            v-if="mode === 'create'"
            type="button"
            class="btn setup-secondary-btn btn-block"
            @click="openJoin"
          >
            {{ t('join') }}
          </button>
        </div>
      </form>

      <template v-if="mode === 'create'">
        <div class="setup-divider" aria-hidden="true">
          <span>{{ t('or') }}</span>
        </div>

        <button type="button" class="setup-center-btn" @click="emit('login')">
          <span class="setup-center-icon">
            <Globe />
          </span>
          <span class="setup-center-label">{{ t('signIn') }}</span>
          <ChevronRight class="setup-center-chevron" />
        </button>
      </template>
    </div>
  </section>
</template>

<style scoped>
.setup-view {
  padding-top: 12px;
  padding-bottom: 20px;
}

.setup-shell {
  width: 100%;
  max-width: 348px;
  margin: auto;
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.setup-hero {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
}

.setup-hero :deep(.art) {
  margin: 0 auto;
  width: min(82%, 228px);
  height: clamp(72px, 16dvh, 108px);
}

.setup-head {
  display: flex;
  align-items: center;
  gap: 8px;
}

.setup-title {
  text-align: center;
}

.setup-form {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.setup-card {
  display: flex;
  flex-direction: column;
  border-radius: var(--radius);
  background: var(--surface-elevated);
  box-shadow: var(--shadow-card);
  overflow: hidden;
}

.setup-row {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  min-height: 46px;
  padding: 0 14px;
  text-align: left;
  transition: background 0.16s ease;
}

.setup-card > * + * {
  border-top: 1px solid var(--line);
}

.setup-row-icon {
  width: 16px;
  height: 16px;
  color: var(--ink-secondary);
  flex-shrink: 0;
}

.setup-row-label-group {
  flex: 1 1 0;
  min-width: 0;
  display: inline-flex;
  align-items: center;
  gap: 5px;
}

.setup-row-label {
  font-size: 13.5px;
  font-weight: 520;
  color: var(--ink);
  white-space: nowrap;
  flex-shrink: 0;
}

.setup-input-row:focus-within {
  background: var(--surface-hover);
}

.setup-inline-input {
  flex: 1 1 0;
  min-width: 0;
  border: 0;
  padding: 8px 0;
  background: transparent;
  color: var(--ink);
  font: inherit;
  font-size: 13.5px;
  font-weight: 500;
  text-align: right;
  outline: none;
}

.setup-inline-input:focus-visible {
  outline: none;
}

.setup-switch-row:hover:not(:disabled) {
  background: var(--surface-hover);
}

.setup-ticket-row {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 11px 14px 12px;
}

.setup-ticket-label {
  font-size: 12px;
  font-weight: 540;
  color: var(--muted);
}

.setup-ticket-area {
  width: 100%;
  padding: 8px 10px;
  border-radius: 9px;
  border: 1px solid var(--line-strong);
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  font-size: 13px;
  line-height: 1.45;
  resize: none;
  outline: none;
  transition: border-color 0.16s ease, box-shadow 0.16s ease;
}

.setup-ticket-area:focus {
  border-color: var(--brand);
  box-shadow: 0 0 0 3px var(--brand-soft);
}

.setup-ticket-area::placeholder {
  color: var(--muted);
}

.setup-actions {
  display: flex;
  flex-direction: column;
  gap: 9px;
}

.setup-secondary-btn {
  background: var(--surface-elevated);
  color: var(--ink);
  box-shadow: var(--shadow-card);
}

.setup-secondary-btn:hover:not(:disabled) {
  background: var(--surface-hover);
  box-shadow: var(--shadow-card-hover);
}

.setup-divider {
  display: flex;
  align-items: center;
  gap: 12px;
  color: var(--muted);
  font-size: 11.5px;
  font-weight: 500;
}

.setup-divider::before,
.setup-divider::after {
  content: '';
  flex: 1 1 0;
  height: 1px;
  background: var(--line);
}

.setup-center-btn {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  min-height: 44px;
  padding: 0 13px;
  border-radius: 12px;
  background: var(--surface-elevated);
  box-shadow: var(--shadow-card);
  color: var(--ink-secondary);
  font-size: 13.5px;
  font-weight: 530;
  transition:
    background 0.16s ease,
    color 0.16s ease,
    box-shadow 0.18s ease;
}

.setup-center-btn:hover {
  background: var(--surface-hover);
  color: var(--ink);
  box-shadow: var(--shadow-card-hover);
}

.setup-center-icon {
  width: 26px;
  height: 26px;
  border-radius: 8px;
  display: grid;
  place-items: center;
  background: var(--brand-soft);
  color: var(--brand-text);
  flex-shrink: 0;
}

.setup-center-icon .lucide {
  width: 14px;
  height: 14px;
}

.setup-center-label {
  flex: 1 1 0;
  text-align: left;
}

.setup-center-chevron {
  width: 15px;
  height: 15px;
  color: var(--muted);
  flex-shrink: 0;
}

@media (max-height: 620px) {
  .setup-shell {
    gap: 12px;
  }
  .setup-hero :deep(.art) {
    height: 76px;
  }
  .setup-form {
    gap: 11px;
  }
  .setup-row {
    min-height: 42px;
  }
}
</style>
