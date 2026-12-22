<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, Copy, Download, Search, Trash2 } from 'lucide-vue-next'
import { useCopy } from '@/composables/useCopy'

type PeerKey = 'macbook' | 'server' | 'phone'

interface ClipSeed {
  kind: 'text' | 'image'
  peerKey: PeerKey
  text?: string
  copyValue: string
  size?: string
  previewVariant?: 'desktop' | 'transfer'
}

interface ClipItem extends ClipSeed {
  id: string
  time: string
  fresh?: boolean
}

const { t } = useI18n()
const { copiedKey, copy } = useCopy()

const streamQueue: ClipSeed[] = [
  {
    kind: 'image',
    peerKey: 'macbook',
    size: '613.6 KB',
    previewVariant: 'desktop',
    copyValue: 'ruxhop-screenshot-desktop.png',
  },
  {
    kind: 'text',
    peerKey: 'phone',
    text: 'https://ruxhop.com/download',
    copyValue: 'https://ruxhop.com/download',
  },
  {
    kind: 'text',
    peerKey: 'server',
    text: 'ruxhop send ./release-0.5.5.zip --to My-PC',
    copyValue: 'ruxhop send ./release-0.5.5.zip --to My-PC',
  },
  {
    kind: 'image',
    peerKey: 'phone',
    size: '428.2 KB',
    previewVariant: 'transfer',
    copyValue: 'ruxhop-transfer-ring.png',
  },
  {
    kind: 'text',
    peerKey: 'macbook',
    text: 'curl -fsSL https://app.ruxhop.com/install.sh -o ruxhop-install.sh',
    copyValue: 'curl -fsSL https://app.ruxhop.com/install.sh -o ruxhop-install.sh',
  },
  {
    kind: 'text',
    peerKey: 'server',
    text: '482 · 917 · 305',
    copyValue: '482917305',
  },
]

const feed = ref<ClipItem[]>([
  { ...streamQueue[1], id: 'init-1', time: '10:13' },
  { ...streamQueue[2], id: 'init-2', time: '10:09' },
  { ...streamQueue[0], id: 'init-3', time: '09:57' },
])

let cursor = 3
let uid = 10
const paused = ref(false)
let streamTimer: ReturnType<typeof setInterval> | undefined
let freshTimer: ReturnType<typeof setTimeout> | undefined

function pushNextClip() {
  if (paused.value || (typeof document !== 'undefined' && document.hidden)) return

  const nextSeed = streamQueue[cursor % streamQueue.length]
  cursor += 1
  const newItem: ClipItem = {
    ...nextSeed,
    id: `clip-${++uid}`,
    time: t('stage.justNow'),
    fresh: true,
  }

  feed.value = [newItem, ...feed.value.slice(0, 2)]

  if (freshTimer) clearTimeout(freshTimer)
  freshTimer = setTimeout(() => {
    feed.value = feed.value.map((item) => (item.id === newItem.id ? { ...item, fresh: false } : item))
  }, 900)
}

onMounted(() => {
  const reduced =
    typeof window !== 'undefined' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  if (reduced) return
  streamTimer = setInterval(pushNextClip, 2800)
})

onBeforeUnmount(() => {
  if (streamTimer) clearInterval(streamTimer)
  if (freshTimer) clearTimeout(freshTimer)
})
</script>

<template>
  <div class="canvas-pane" @mouseenter="paused = true" @mouseleave="paused = false">
    <div class="pane-head">
      <h2 class="pane-title">{{ t('stage.clipboardHeading') }}</h2>
      <span class="circle-icon-btn" aria-hidden="true">
        <Search class="h-3.5 w-3.5" />
      </span>
    </div>

    <TransitionGroup name="clip-stream" tag="div" class="clip-feed">
      <article
        v-for="item in feed"
        :key="item.id"
        class="clip-item"
        :class="{ 'is-fresh': item.fresh }"
      >
        <div class="clip-meta-row">
          <div class="clip-sender">
            <span class="sender-dot" />
            <span class="sender-name">{{ t(`stage.devices.${item.peerKey}.name`) }}</span>
            <span class="sender-time">· {{ item.time }}</span>
            <span v-if="item.size" class="sender-time">· {{ item.size }}</span>
          </div>

          <div class="clip-actions">
            <button
              type="button"
              class="mini-ico-btn"
              :aria-label="t('common.copy')"
              @click="copy(item.copyValue, item.id)"
            >
              <Check v-if="copiedKey === item.id" class="h-3.5 w-3.5 is-copied" />
              <Copy v-else class="h-3.5 w-3.5" />
            </button>
            <span v-if="item.kind === 'image'" class="mini-ico-btn is-muted" aria-hidden="true">
              <Download class="h-3.5 w-3.5" />
            </span>
            <span class="mini-ico-btn is-muted" aria-hidden="true">
              <Trash2 class="h-3.5 w-3.5" />
            </span>
          </div>
        </div>

        <div v-if="item.kind === 'image'" class="clip-thumb">
          <div v-if="item.previewVariant === 'desktop'" class="mock-shot is-desktop">
            <div class="shot-side">
              <span class="shot-logo" />
              <span class="shot-nav is-on" />
              <span class="shot-nav" />
              <span class="shot-nav" />
            </div>
            <div class="shot-body">
              <div class="shot-grid">
                <span class="shot-tile is-brand" />
                <span class="shot-tile" />
                <span class="shot-tile" />
                <span class="shot-tile" />
              </div>
            </div>
          </div>

          <div v-else class="mock-shot is-transfer">
            <span class="shot-ring">
              <span class="shot-ring-core" />
            </span>
            <div class="shot-lines">
              <span class="shot-bar is-wide" />
              <span class="shot-bar is-brand" />
            </div>
          </div>

          <span class="thumb-tag">{{ t('stage.clipScreenshotTag') }}</span>
        </div>

        <div v-else class="clip-content">{{ item.text }}</div>
      </article>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.canvas-pane {
  flex: 1;
  display: flex;
  flex-direction: column;
}

.pane-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 16px;
}

.pane-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 18px;
  font-weight: 700;
  color: var(--ink);
}

.circle-icon-btn {
  width: 32px;
  height: 32px;
  border-radius: 999px;
  background: var(--stage-card);
  border: 1px solid var(--line);
  color: var(--ink-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.clip-feed {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.clip-item {
  padding: 12px 15px;
  border-radius: 14px;
  background: var(--stage-canvas);
  border: 1px solid var(--line);
  transition: border-color 320ms ease, box-shadow 320ms ease;
}

.clip-item.is-fresh {
  border-color: var(--brand-line);
  box-shadow: 0 0 0 3px var(--brand-soft);
}

.clip-meta-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.clip-sender {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12.5px;
  min-width: 0;
}

.sender-dot {
  width: 6px;
  height: 6px;
  border-radius: 999px;
  background: var(--brand);
  flex-shrink: 0;
}

.sender-name {
  font-weight: 650;
  color: var(--ink);
  white-space: nowrap;
}

.sender-time {
  font-family: var(--font-mono);
  font-size: 11.5px;
  color: var(--ink-muted);
  white-space: nowrap;
}

.clip-actions {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  flex-shrink: 0;
}

.mini-ico-btn {
  width: 26px;
  height: 26px;
  border-radius: 7px;
  border: none;
  background: transparent;
  color: var(--ink-muted);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.mini-ico-btn:hover {
  background: var(--surface-hover);
  color: var(--ink);
}

.mini-ico-btn.is-muted {
  cursor: default;
}

.mini-ico-btn .is-copied {
  color: var(--success);
}

.clip-content {
  margin-top: 7px;
  font-family: var(--font-mono);
  font-size: 13px;
  color: var(--ink);
  word-break: break-all;
  line-height: 1.48;
}

/* Embedded screenshot thumbnail card */
.clip-thumb {
  margin-top: 8px;
  position: relative;
  width: 196px;
  height: 82px;
  padding: 8px;
  border-radius: 10px;
  background: var(--stage-card);
  border: 1px solid var(--line);
  display: flex;
  align-items: stretch;
  overflow: hidden;
}

.thumb-tag {
  position: absolute;
  right: 7px;
  bottom: 6px;
  padding: 1px 6px;
  border-radius: 5px;
  background: var(--surface-elevated);
  border: 1px solid var(--line);
  font-family: var(--font-mono);
  font-size: 10px;
  font-weight: 600;
  color: var(--ink-muted);
}

.mock-shot {
  flex: 1;
  border-radius: 7px;
  background: var(--stage-canvas);
  border: 1px solid var(--line);
  display: flex;
  overflow: hidden;
}

.mock-shot.is-desktop {
  gap: 6px;
  padding: 6px;
}

.shot-side {
  width: 34px;
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding-right: 5px;
  border-right: 1px solid var(--line);
}

.shot-logo {
  width: 10px;
  height: 10px;
  border-radius: 3px;
  background: var(--brand);
  margin-bottom: 2px;
}

.shot-nav {
  height: 5px;
  border-radius: 3px;
  background: var(--line-strong);
}

.shot-nav.is-on {
  background: var(--brand-soft-strong);
}

.shot-body {
  flex: 1;
  display: flex;
  align-items: center;
}

.shot-grid {
  width: 100%;
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 4px;
}

.shot-tile {
  height: 22px;
  border-radius: 4px;
  background: var(--stage-card);
  border: 1px solid var(--line);
}

.shot-tile.is-brand {
  border-color: var(--brand-line);
  background: var(--brand-soft);
}

.mock-shot.is-transfer {
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
}

.shot-ring {
  width: 34px;
  height: 34px;
  border-radius: 999px;
  border: 2.5px solid var(--brand);
  background: var(--brand-soft);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}

.shot-ring-core {
  width: 12px;
  height: 9px;
  border-radius: 2px;
  border: 1.5px solid var(--brand-text);
}

.shot-lines {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.shot-bar {
  height: 6px;
  border-radius: 999px;
  background: var(--line-strong);
}

.shot-bar.is-wide {
  width: 82%;
}

.shot-bar.is-brand {
  width: 58%;
  background: var(--brand);
}

.clip-stream-enter-active,
.clip-stream-leave-active,
.clip-stream-move {
  transition: transform 380ms var(--ease-out-expo), opacity 280ms ease;
}

.clip-stream-enter-from {
  opacity: 0;
  transform: translateY(-14px);
}

.clip-stream-leave-active {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
}

.clip-stream-leave-to {
  opacity: 0;
  transform: translateY(14px);
}
</style>
