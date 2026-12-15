<script setup lang="ts">
import { onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  Check,
  Clipboard,
  Copy,
  Download,
  Image as ImageIcon,
  ImagePlus,
  Loader2,
  SendHorizontal,
  Trash2,
  X,
} from 'lucide-vue-next'
import AppTooltip from './AppTooltip.vue'
import { size as formatSize } from '../i18n'
import { blobToPng } from '../utils/image'

export interface ClipboardDisplayItem {
  id: string
  peerName: string
  incoming: boolean
  kind: 'text/plain' | 'image/png'
  text?: string
  imageUrl?: string
  width?: number
  height?: number
  loaded?: boolean
  loading?: boolean
  size: number
  time: number
}

const props = defineProps<{
  items: ClipboardDisplayItem[]
  sending?: boolean
  canSave?: boolean
}>()

const emit = defineEmits<{
  sendText: [text: string]
  sendImage: [bytes: Uint8Array, dataUrl: string]
  loadImage: [id: string]
  copyItem: [id: string]
  saveItem: [id: string]
  removeItem: [id: string]
  error: [code: string]
}>()

const { t, locale } = useI18n()
const draft = ref('')
const imageInput = ref<HTMLInputElement>()
const copiedId = ref('')
const expandedIds = ref<Record<string, boolean>>({})
const lightboxUrl = ref('')
let copyTimer = 0

function formatTime(secs: number): string {
  return new Date(secs * 1000).toLocaleTimeString(locale.value, {
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  })
}

function submitText() {
  const value = draft.value
  if (!value.trim() || props.sending) return
  emit('sendText', value)
  draft.value = ''
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
    event.preventDefault()
    submitText()
  }
}

async function handleImageBlob(blob: Blob) {
  try {
    const encoded = await blobToPng(blob)
    emit('sendImage', encoded.bytes, encoded.dataUrl)
  } catch (e) {
    const code = e instanceof Error && e.message === 'limit' ? 'limit' : 'file'
    emit('error', code)
  }
}

function onPaste(event: ClipboardEvent) {
  const items = event.clipboardData?.items
  if (!items) return
  for (const item of Array.from(items)) {
    if (item.type.startsWith('image/')) {
      const file = item.getAsFile()
      if (file) {
        event.preventDefault()
        void handleImageBlob(file)
        return
      }
    }
  }
}

function pickImage() {
  imageInput.value?.click()
}

function onFileChange() {
  const file = imageInput.value?.files?.[0]
  if (imageInput.value) imageInput.value.value = ''
  if (file) {
    void handleImageBlob(file)
  }
}

function triggerCopy(id: string) {
  emit('copyItem', id)
  copiedId.value = id
  window.clearTimeout(copyTimer)
  copyTimer = window.setTimeout(() => {
    if (copiedId.value === id) copiedId.value = ''
  }, 1600)
}

function toggleExpand(id: string) {
  expandedIds.value[id] = !expandedIds.value[id]
}

onBeforeUnmount(() => {
  window.clearTimeout(copyTimer)
})
</script>

<template>
  <div class="clipboard-wrap">
    <input
      ref="imageInput"
      hidden
      type="file"
      accept="image/*"
      @change="onFileChange"
    />

    <!-- Composer Card -->
    <div class="clipboard-composer">
      <textarea
        v-model="draft"
        class="composer-input"
        rows="2"
        maxlength="65536"
        :placeholder="t('clipboardPlaceholder')"
        @keydown="onKeydown"
        @paste="onPaste"
      />
      <div class="composer-bar">
        <AppTooltip :content="t('clipboardPickImage')">
          <button
            type="button"
            class="icon-btn"
            :disabled="sending"
            :aria-label="t('clipboardPickImage')"
            @click="pickImage"
          >
            <ImagePlus />
          </button>
        </AppTooltip>

        <button
          type="button"
          class="composer-send"
          :disabled="!draft.trim() || sending"
          @click="submitText"
        >
          <SendHorizontal />
          <span>{{ t('send') }}</span>
        </button>
      </div>
    </div>

    <!-- Empty State -->
    <div v-if="!items.length" class="empty-state clipboard-empty">
      <div class="empty-icon">
        <Clipboard />
      </div>
      <h2>{{ t('clipboardEmpty') }}</h2>
    </div>

    <!-- Shared Clipboard Feed -->
    <div v-else class="clipboard-feed">
      <article v-for="item in items" :key="item.id" class="clip-card">
        <header class="clip-head">
          <div class="clip-source">
            <span class="clip-dot" :class="{ 'is-remote': item.incoming }" />
            <span class="clip-peer">
              {{ item.incoming ? item.peerName : t('clipboardSelf') }}
            </span>
            <span class="clip-sep" aria-hidden="true">·</span>
            <span class="clip-time">{{ formatTime(item.time) }}</span>
            <span v-if="item.kind === 'image/png'" class="clip-size">
              · {{ formatSize(item.size) }}
            </span>
          </div>

          <div class="clip-actions">
            <AppTooltip :content="t(copiedId === item.id ? 'copied' : 'clipboardCopy')">
              <button
                type="button"
                class="icon-btn"
                :class="{ 'is-copied': copiedId === item.id }"
                :aria-label="t('clipboardCopy')"
                @click="triggerCopy(item.id)"
              >
                <component :is="copiedId === item.id ? Check : Copy" />
              </button>
            </AppTooltip>

            <AppTooltip
              v-if="item.kind === 'image/png' && canSave"
              :content="t('download')"
            >
              <button
                type="button"
                class="icon-btn"
                :aria-label="t('download')"
                @click="emit('saveItem', item.id)"
              >
                <Download />
              </button>
            </AppTooltip>

            <AppTooltip :content="t('deleteRecord')">
              <button
                type="button"
                class="icon-btn is-danger"
                :aria-label="t('deleteRecord')"
                @click="emit('removeItem', item.id)"
              >
                <Trash2 />
              </button>
            </AppTooltip>
          </div>
        </header>

        <div
          v-if="item.kind === 'text/plain'"
          class="clip-text"
          :class="{ 'is-expanded': Boolean(expandedIds[item.id]) }"
          @click="toggleExpand(item.id)"
        >
          {{ item.text }}
        </div>

        <button
          v-else-if="item.imageUrl"
          type="button"
          class="clip-image-wrap"
          @click="lightboxUrl = item.imageUrl"
        >
          <img :src="item.imageUrl" :alt="t('clipboardImageAlt')" class="clip-image" />
        </button>

        <button
          v-else
          type="button"
          class="clip-lazy-card"
          :disabled="item.loading"
          @click="emit('loadImage', item.id)"
        >
          <span class="clip-lazy-icon">
            <Loader2 v-if="item.loading" class="is-spinning" />
            <ImageIcon v-else />
          </span>
          <span class="clip-lazy-meta">
            <span class="clip-lazy-title">
              {{ item.loading ? t('clipboardLoadingImage') : t('clipboardRemoteImage') }}
            </span>
            <span class="clip-lazy-sub">
              <template v-if="item.width && item.height">
                {{ item.width }} × {{ item.height }} ·
              </template>
              {{ formatSize(item.size) }}
            </span>
          </span>
          <span class="clip-lazy-action">
            {{ item.loading ? t('clipboardLoadingImage') : t('clipboardLoadPreview') }}
          </span>
        </button>
      </article>
    </div>

    <!-- Image Lightbox -->
    <Transition name="lightbox">
      <div v-if="lightboxUrl" class="lightbox-veil" @click.self="lightboxUrl = ''">
        <div class="lightbox-sheet">
          <AppTooltip :content="t('close')">
            <button
              type="button"
              class="icon-btn lightbox-close"
              :aria-label="t('close')"
              @click="lightboxUrl = ''"
            >
              <X />
            </button>
          </AppTooltip>
          <img :src="lightboxUrl" :alt="t('clipboardImageAlt')" class="lightbox-img" />
        </div>
      </div>
    </Transition>
  </div>
</template>

<style scoped>
.clipboard-wrap {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.clipboard-composer {
  background: var(--surface-elevated);
  border-radius: var(--radius);
  box-shadow: var(--shadow-card);
  overflow: hidden;
  transition: box-shadow 0.18s ease;
}

.clipboard-composer:focus-within {
  box-shadow: 0 0 0 2px var(--brand-ring), var(--shadow-card);
}

.composer-input {
  display: block;
  width: 100%;
  padding: 11px 13px 6px;
  border: 0;
  background: transparent;
  color: var(--ink);
  font: inherit;
  font-size: 13.5px;
  line-height: 1.5;
  resize: none;
  outline: none;
}

.composer-input::placeholder {
  color: var(--muted);
}

.composer-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px 8px 8px 8px;
  border-top: 1px solid var(--line);
}

.composer-send {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 28px;
  padding: 0 12px;
  border-radius: 999px;
  background: var(--brand);
  color: var(--on-brand);
  font-size: 12px;
  font-weight: 580;
}

.composer-send .lucide {
  width: 13px;
  height: 13px;
}

.composer-send:hover:not(:disabled) {
  background: var(--brand-hover);
}

.clipboard-empty {
  padding-top: 30px;
}

.clipboard-feed {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.clip-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 10px 12px 13px;
  border-radius: var(--radius);
  background: var(--surface-elevated);
  box-shadow: var(--shadow-card);
  min-width: 0;
  transition: box-shadow 0.18s ease;
}

.clip-card:hover {
  box-shadow: var(--shadow-card-hover);
}

.clip-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  min-width: 0;
}

.clip-source {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  font-size: 11.5px;
  color: var(--muted);
}

.clip-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--muted);
  opacity: 0.6;
  flex-shrink: 0;
}

.clip-dot.is-remote {
  background: var(--brand);
  opacity: 1;
}

.clip-peer {
  font-weight: 560;
  color: var(--ink-secondary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.clip-sep {
  opacity: 0.6;
}

.clip-time,
.clip-size {
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  flex-shrink: 0;
}

.clip-actions {
  display: flex;
  align-items: center;
  gap: 1px;
  flex-shrink: 0;
  opacity: 0.56;
  transition: opacity 0.16s ease;
}

.clip-card:hover .clip-actions,
.clip-card:focus-within .clip-actions {
  opacity: 1;
}

.clip-actions .icon-btn {
  width: 28px;
  height: 28px;
}

.clip-actions .icon-btn .lucide {
  width: 14.5px;
  height: 14.5px;
}

.clip-actions .icon-btn.is-copied {
  color: var(--success);
  opacity: 1;
}

.clip-text {
  padding-right: 4px;
  font-size: 13px;
  line-height: 1.55;
  color: var(--ink);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  display: -webkit-box;
  -webkit-line-clamp: 4;
  -webkit-box-orient: vertical;
  overflow: hidden;
  cursor: pointer;
}

.clip-text.is-expanded {
  display: block;
  -webkit-line-clamp: unset;
}

.clip-image-wrap {
  display: block;
  width: calc(100% - 3px);
  padding: 0;
  border-radius: 10px;
  overflow: hidden;
  background: var(--surface-subtle);
  border: 1px solid var(--line);
}

.clip-image-wrap:active {
  transform: scale(0.99);
}

.clip-image {
  display: block;
  width: 100%;
  max-height: 172px;
  object-fit: contain;
  background: var(--surface-subtle);
}

.clip-lazy-card {
  display: flex;
  align-items: center;
  gap: 10px;
  width: calc(100% - 3px);
  padding: 11px 12px;
  border-radius: 11px;
  background: var(--surface-subtle);
  border: 1px dashed var(--line-strong);
  text-align: left;
  transition: background 0.16s ease, border-color 0.16s ease;
}

.clip-lazy-card:hover:not(:disabled) {
  background: var(--surface-hover);
  border-color: var(--brand);
}

.clip-lazy-icon {
  width: 34px;
  height: 34px;
  border-radius: 9px;
  display: grid;
  place-items: center;
  background: var(--brand-soft);
  color: var(--brand-text);
  flex-shrink: 0;
}

.clip-lazy-meta {
  flex: 1 1 0;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.clip-lazy-title {
  font-size: 12.5px;
  font-weight: 560;
  color: var(--ink);
}

.clip-lazy-sub {
  font-size: 11.5px;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}

.clip-lazy-action {
  padding: 4px 10px;
  border-radius: 999px;
  background: var(--surface-elevated);
  border: 1px solid var(--line);
  color: var(--brand-text);
  font-size: 11.5px;
  font-weight: 580;
  white-space: nowrap;
  flex-shrink: 0;
}

.is-spinning {
  animation: spin 0.9s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

/* Lightbox */
.lightbox-veil {
  position: fixed;
  inset: 0;
  z-index: 45;
  background: var(--overlay);
  backdrop-filter: blur(8px);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
}

.lightbox-sheet {
  position: relative;
  max-width: 100%;
  max-height: 100%;
  border-radius: 14px;
  overflow: hidden;
  background: var(--surface-elevated);
  box-shadow: var(--shadow-lg);
}

.lightbox-close {
  position: absolute;
  top: 8px;
  right: 8px;
  z-index: 2;
  background: var(--surface-elevated);
  box-shadow: var(--shadow-xs);
}

.lightbox-img {
  display: block;
  max-width: min(88vw, 420px);
  max-height: 78dvh;
  object-fit: contain;
}

.lightbox-enter-active,
.lightbox-leave-active {
  transition: opacity 0.16s ease;
}

.lightbox-enter-from,
.lightbox-leave-to {
  opacity: 0;
}
</style>
