<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  Check,
  Clipboard,
  Copy,
  Download,
  ImagePlus,
  Loader2,
  Search,
  SendHorizontal,
  Trash2,
  X,
} from 'lucide-vue-next'
import ClipboardPreview from './ClipboardPreview.vue'
import AppTooltip from './AppTooltip.vue'
import SmoothSwitch, { type SwitchOption } from './SmoothSwitch.vue'
import { isMacDesktop } from '../chrome'
import { size as formatSize } from '../i18n'
import { blobToPng } from '../utils/image'

export interface ClipboardDisplayItem {
  id: string
  peerName: string
  incoming: boolean
  kind: 'text/plain' | 'image/png'
  text?: string
  imageUrl?: string
  loading?: boolean
  size: number
  time: number
}

const props = defineProps<{
  items: ClipboardDisplayItem[]
  sending?: boolean
  canSave?: boolean
  copyItem: (id: string) => Promise<boolean>
  externalSearchControl?: boolean
  searchOpen?: boolean
}>()

const emit = defineEmits<{
  sendText: [text: string]
  sendImage: [bytes: Uint8Array, dataUrl: string]
  saveItem: [id: string]
  removeItem: [id: string]
  error: [code: string]
  'update:searchOpen': [open: boolean]
}>()

const { t, locale } = useI18n()
const mac = isMacDesktop()
const draft = ref('')
const imageInput = ref<HTMLInputElement>()
const searchInput = ref<HTMLInputElement>()
const copiedId = ref('')
const expandedIds = ref<Record<string, boolean>>({})
const previewId = ref('')
const searchQuery = ref('')
const filterKind = ref<'all' | 'text' | 'image'>('all')
const localSearchOpen = ref(false)
const preview = computed(() => props.items.find(item => item.id === previewId.value))
let copyTimer = 0

const isSearchOpen = computed({
  get: () => (props.externalSearchControl ? Boolean(props.searchOpen) : localSearchOpen.value),
  set: (value: boolean) => {
    if (props.externalSearchControl) {
      emit('update:searchOpen', value)
    } else {
      localSearchOpen.value = value
    }
  },
})

const filterOptions = computed<SwitchOption<'all' | 'text' | 'image'>[]>(() => [
  { value: 'all', label: t('clipboardFilterAll') },
  { value: 'text', label: t('clipboardFilterText') },
  { value: 'image', label: t('clipboardFilterImage') },
])

const hasActiveFilter = computed(
  () => filterKind.value !== 'all' || Boolean(searchQuery.value.trim()),
)

const filteredItems = computed(() => {
  const q = searchQuery.value.trim().toLowerCase()
  return props.items.filter((item) => {
    if (filterKind.value === 'text' && item.kind !== 'text/plain') return false
    if (filterKind.value === 'image' && item.kind !== 'image/png') return false
    if (!q) return true
    const peer = (item.incoming ? item.peerName : t('clipboardSelf')).toLowerCase()
    const body = (item.text || '').toLowerCase()
    return peer.includes(q) || body.includes(q)
  })
})

function onFilterChange(value: string) {
  if (value === 'all' || value === 'text' || value === 'image') {
    filterKind.value = value
  }
}

function resetFilter() {
  searchQuery.value = ''
  filterKind.value = 'all'
}

function toggleSearch() {
  isSearchOpen.value = !isSearchOpen.value
}

function closeSearch() {
  isSearchOpen.value = false
}

watch(isSearchOpen, (open) => {
  if (open) {
    void nextTick(() => searchInput.value?.focus())
  } else {
    resetFilter()
  }
})

watch(
  () => props.items.length,
  (count) => {
    if (count === 0) {
      resetFilter()
      if (isSearchOpen.value) isSearchOpen.value = false
    }
  },
)

function onGlobalKeydown(event: KeyboardEvent) {
  if (!props.items.length) return
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'f') {
    event.preventDefault()
    if (!isSearchOpen.value) {
      isSearchOpen.value = true
    } else {
      void nextTick(() => searchInput.value?.focus())
    }
  }
}

onMounted(() => {
  window.addEventListener('keydown', onGlobalKeydown)
})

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

let attempt = 0
async function triggerCopy(id: string) {
  const current = ++attempt
  copiedId.value = ''
  if (!(await props.copyItem(id)) || current !== attempt) return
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
  attempt += 1
  window.clearTimeout(copyTimer)
  window.removeEventListener('keydown', onGlobalKeydown)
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
        :placeholder="t(mac ? 'clipboardPlaceholderMac' : 'clipboardPlaceholder')"
        @keydown="onKeydown"
        @paste="onPaste"
      />
      <div class="composer-bar">
        <div class="composer-tools">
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

          <AppTooltip v-if="!externalSearchControl && items.length" :content="t('clipboardSearch')">
            <button
              type="button"
              class="icon-btn"
              :class="{ 'is-search-active': isSearchOpen }"
              :aria-label="t('clipboardSearch')"
              :aria-pressed="isSearchOpen"
              @click="toggleSearch"
            >
              <Search />
            </button>
          </AppTooltip>
        </div>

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

    <!-- Filter Toolbar & Feed -->
    <template v-else>
      <Transition name="clip-search-slide">
        <div v-if="isSearchOpen" class="clip-toolbar">
          <div class="clip-search">
            <Search class="clip-search-icon" />
            <input
              ref="searchInput"
              v-model="searchQuery"
              type="text"
              class="clip-search-input"
              :placeholder="t('clipboardSearchPlaceholder')"
              :aria-label="t('clipboardSearchPlaceholder')"
              autocomplete="off"
              @keydown.escape="closeSearch"
            />
            <button
              v-if="searchQuery"
              type="button"
              class="clip-search-clear"
              :aria-label="t('clipboardClearSearch')"
              @click="searchQuery = ''"
            >
              <X />
            </button>
          </div>

          <SmoothSwitch
            :model-value="filterKind"
            :options="filterOptions"
            :label="t('tabClipboard')"
            @update:model-value="onFilterChange"
          />
        </div>
      </Transition>

      <div v-if="!filteredItems.length" class="clip-no-match">
        <span>{{ t('clipboardNoMatch') }}</span>
        <button v-if="hasActiveFilter" type="button" class="clip-reset-btn" @click="resetFilter">
          {{ t('clipboardClearSearch') }}
        </button>
      </div>

      <div v-else class="clipboard-feed">
        <article v-for="item in filteredItems" :key="item.id" class="clip-card">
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
          @click="previewId = item.id"
        >
          <img :src="item.imageUrl" :alt="t('clipboardImageAlt')" class="clip-image" />
        </button>

        <div v-else-if="item.loading" class="clip-image-loading">
          <Loader2 class="is-spinning" />
          <span>{{ t('clipboardLoadingImage') }}</span>
        </div>
        </article>
      </div>
    </template>

    <ClipboardPreview
      v-if="preview?.imageUrl"
      :key="preview.id"
      :src="preview.imageUrl"
      :can-save="canSave"
      @close="previewId = ''"
      @copy="triggerCopy(previewId)"
      @save="emit('saveItem', previewId)"
    />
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

@media (max-width: 619px), (pointer: coarse) {
  .composer-input {
    font-size: 16px;
  }
}

.composer-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px 8px 8px 8px;
  border-top: 1px solid var(--line);
}

.composer-tools {
  display: inline-flex;
  align-items: center;
  gap: 2px;
}

.icon-btn.is-search-active {
  background: var(--surface-active);
  color: var(--ink);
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

.clip-toolbar {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}

.clip-search-slide-enter-active,
.clip-search-slide-leave-active {
  transition:
    opacity 0.2s cubic-bezier(0.22, 1, 0.36, 1),
    transform 0.2s cubic-bezier(0.22, 1, 0.36, 1);
}

.clip-search-slide-enter-from,
.clip-search-slide-leave-to {
  opacity: 0;
  transform: translateY(-6px);
}

.clip-search {
  flex: 1 1 180px;
  min-width: 0;
  height: 34px;
  padding: 0 8px 0 11px;
  border-radius: 999px;
  background: var(--surface-subtle);
  border: 1px solid transparent;
  display: flex;
  align-items: center;
  gap: 7px;
  transition: background 0.16s ease, border-color 0.16s ease;
}

.clip-search:focus-within {
  background: var(--surface-elevated);
  border-color: var(--line-strong);
}

.clip-search-icon {
  width: 14px;
  height: 14px;
  color: var(--muted);
  flex-shrink: 0;
}

.clip-search-input {
  flex: 1;
  min-width: 0;
  border: none;
  background: transparent;
  color: var(--ink);
  font-size: 12.5px;
  outline: none;
}

.clip-search-input::placeholder {
  color: var(--muted);
}

.clip-search-clear {
  width: 20px;
  height: 20px;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: var(--muted);
  display: grid;
  place-items: center;
  cursor: pointer;
  flex-shrink: 0;
}

.clip-search-clear svg {
  width: 12px;
  height: 12px;
}

.clip-search-clear:hover {
  background: var(--surface-hover);
  color: var(--ink);
}

.clip-no-match {
  padding: 36px 12px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  font-size: 13px;
  color: var(--muted);
}

.clip-reset-btn {
  padding: 5px 12px;
  border: none;
  border-radius: 999px;
  background: var(--surface-subtle);
  color: var(--ink);
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
}

.clip-reset-btn:hover {
  background: var(--surface-active);
}

.clip-image-wrap {
  display: block;
  width: 224px;
  height: 140px;
  max-width: 100%;
  padding: 0;
  border-radius: 10px;
  overflow: hidden;
  background: var(--surface-subtle);
  border: 1px solid var(--line);
  cursor: pointer;
  transition: transform 0.16s ease, box-shadow 0.16s ease;
}

.clip-image-wrap:hover {
  box-shadow: var(--shadow-xs);
}

.clip-image-wrap:active {
  transform: scale(0.985);
}

.clip-image {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.clip-image-loading {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  width: 224px;
  height: 140px;
  max-width: 100%;
  border-radius: 10px;
  background: var(--surface-subtle);
  border: 1px solid var(--line);
  color: var(--muted);
  font-size: 12px;
}

.clip-image-loading .lucide {
  width: 15px;
  height: 15px;
}

.is-spinning {
  animation: spin 0.9s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

</style>
