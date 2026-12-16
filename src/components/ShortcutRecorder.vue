<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { RotateCcw, X } from 'lucide-vue-next'
import AppTooltip from './AppTooltip.vue'

const DEFAULT_SHORTCUT = 'Alt+Shift+R'

const props = defineProps<{
  modelValue: string
  active?: boolean
}>()

const emit = defineEmits<{
  change: [value: string]
  recordingChange: [recording: boolean]
}>()

const { t } = useI18n()
const recording = ref(false)
const triggerEl = ref<HTMLButtonElement>()

const isMac =
  typeof navigator !== 'undefined' && /mac|iphone|ipad/i.test(navigator.userAgent)

const MODIFIER_CODES = new Set([
  'ControlLeft',
  'ControlRight',
  'AltLeft',
  'AltRight',
  'ShiftLeft',
  'ShiftRight',
  'MetaLeft',
  'MetaRight',
])

const SPECIAL_CODE_MAP: Record<string, string> = {
  Space: 'Space',
  Tab: 'Tab',
  Enter: 'Enter',
  Backspace: 'Backspace',
  Delete: 'Delete',
  Insert: 'Insert',
  Home: 'Home',
  End: 'End',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
  ArrowUp: 'ArrowUp',
  ArrowDown: 'ArrowDown',
  ArrowLeft: 'ArrowLeft',
  ArrowRight: 'ArrowRight',
  Minus: 'Minus',
  Equal: 'Equal',
  BracketLeft: 'BracketLeft',
  BracketRight: 'BracketRight',
  Backslash: 'Backslash',
  Semicolon: 'Semicolon',
  Quote: 'Quote',
  Comma: 'Comma',
  Period: 'Period',
  Slash: 'Slash',
  Backquote: 'Backquote',
}

const DISPLAY_TOKEN_MAP: Record<string, string> = {
  ArrowUp: '↑',
  ArrowDown: '↓',
  ArrowLeft: '←',
  ArrowRight: '→',
  Minus: '-',
  Equal: '=',
  BracketLeft: '[',
  BracketRight: ']',
  Backslash: '\\',
  Semicolon: ';',
  Quote: "'",
  Comma: ',',
  Period: '.',
  Slash: '/',
  Backquote: '`',
  Space: 'Space',
}

function normalizeMainKey(code: string): string | null {
  if (MODIFIER_CODES.has(code)) return null
  if (/^Key[A-Z]$/.test(code)) return code.slice(3)
  if (/^Digit[0-9]$/.test(code)) return code.slice(5)
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code
  return SPECIAL_CODE_MAP[code] ?? null
}

function formatToken(token: string): string {
  const lower = token.toLowerCase()
  if (lower === 'control' || lower === 'ctrl') return isMac ? '⌃' : 'Ctrl'
  if (lower === 'alt' || lower === 'option') return isMac ? '⌥' : 'Alt'
  if (lower === 'shift') return isMac ? '⇧' : 'Shift'
  if (lower === 'super' || lower === 'meta' || lower === 'cmd' || lower === 'command') {
    return isMac ? '⌘' : 'Win'
  }
  if (/^Key[A-Z]$/.test(token)) return token.slice(3)
  if (/^Digit[0-9]$/.test(token)) return token.slice(5)
  return DISPLAY_TOKEN_MAP[token] ?? token
}

const formattedShortcut = computed(() => {
  const raw = props.modelValue.trim()
  if (!raw) return ''
  const parts = raw.split('+').filter(Boolean).map(formatToken)
  return isMac ? parts.join(' ') : parts.join(' + ')
})

const hasConflict = computed(() => Boolean(props.modelValue.trim()) && props.active === false)
const canReset = computed(() => props.modelValue.trim() !== DEFAULT_SHORTCUT)

function setRecording(next: boolean) {
  if (recording.value === next) return
  recording.value = next
  emit('recordingChange', next)
}

function startRecording() {
  setRecording(true)
  triggerEl.value?.focus()
}

function stopRecording() {
  setRecording(false)
}

function onKeydown(event: KeyboardEvent) {
  if (!recording.value) return
  if (event.code === 'Tab' && !event.ctrlKey && !event.altKey && !event.metaKey) {
    stopRecording()
    return
  }
  event.preventDefault()
  event.stopPropagation()

  if (event.code === 'Escape' && !event.ctrlKey && !event.altKey && !event.shiftKey && !event.metaKey) {
    stopRecording()
    triggerEl.value?.blur()
    return
  }

  const mainKey = normalizeMainKey(event.code)
  if (!mainKey) return

  const mods: string[] = []
  if (event.ctrlKey) mods.push('Control')
  if (event.altKey) mods.push('Alt')
  if (event.shiftKey) mods.push('Shift')
  if (event.metaKey) mods.push('Super')
  if (!mods.length) return

  const combo = [...mods, mainKey].join('+')
  stopRecording()
  triggerEl.value?.blur()
  emit('change', combo)
}

function clearShortcut() {
  stopRecording()
  emit('change', '')
}

function resetShortcut() {
  stopRecording()
  emit('change', DEFAULT_SHORTCUT)
}

onBeforeUnmount(() => {
  if (recording.value) {
    emit('recordingChange', false)
  }
})
</script>

<template>
  <div class="shortcut-control">
    <AppTooltip :content="t(hasConflict ? 'shortcutConflictShort' : 'shortcutRecordHint')">
      <button
        ref="triggerEl"
        type="button"
        class="shortcut-cap"
        :class="{
          'is-recording': recording,
          'is-empty': !formattedShortcut && !recording,
          'is-conflict': hasConflict && !recording,
        }"
        @click="recording ? stopRecording() : startRecording()"
        @keydown="onKeydown"
        @blur="stopRecording"
      >
        <span v-if="recording">{{ t('shortcutPressKeys') }}</span>
        <span v-else-if="formattedShortcut">{{ formattedShortcut }}</span>
        <span v-else>{{ t('shortcutUnset') }}</span>
      </button>
    </AppTooltip>

    <AppTooltip v-if="modelValue && !recording" :content="t('shortcutClear')">
      <button
        type="button"
        class="icon-btn shortcut-action"
        :aria-label="t('shortcutClear')"
        @click="clearShortcut"
      >
        <X />
      </button>
    </AppTooltip>

    <AppTooltip v-if="canReset && !recording" :content="t('shortcutReset')">
      <button
        type="button"
        class="icon-btn shortcut-action"
        :aria-label="t('shortcutReset')"
        @click="resetShortcut"
      >
        <RotateCcw />
      </button>
    </AppTooltip>
  </div>
</template>

<style scoped>
.shortcut-control {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  flex-shrink: 0;
}

.shortcut-cap {
  min-width: 96px;
  height: 28px;
  padding: 0 11px;
  border-radius: 7px;
  background: var(--surface-subtle);
  border: 1px solid var(--line-strong);
  box-shadow: 0 1px 0 var(--line-strong);
  color: var(--ink);
  font-size: 12px;
  font-weight: 580;
  font-variant-numeric: tabular-nums;
  letter-spacing: 0.01em;
  white-space: nowrap;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  transition:
    background 0.16s ease,
    border-color 0.16s ease,
    box-shadow 0.16s ease,
    color 0.16s ease;
}

.shortcut-cap:hover {
  background: var(--surface-active);
}

.shortcut-cap.is-empty {
  color: var(--muted);
  font-weight: 500;
  box-shadow: none;
}

.shortcut-cap.is-recording {
  background: var(--brand-soft);
  border-color: var(--brand);
  color: var(--brand-text);
  box-shadow: 0 0 0 2px var(--brand-ring);
}

.shortcut-cap.is-conflict {
  background: var(--warning-soft);
  border-color: var(--warning);
  color: var(--warning);
  box-shadow: none;
}

.shortcut-action {
  width: 26px;
  height: 26px;
  color: var(--muted);
}

.shortcut-action .lucide {
  width: 13.5px;
  height: 13.5px;
}
</style>
