<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { AlertCircle, CheckCircle2, Loader2 } from 'lucide-vue-next'
import type { UpdateInfo, UpdateInstallProgress } from '../desktop'
import { size } from '../i18n'
import { formatReleaseDate, parseReleaseNotes } from '../utils/releaseNotes'

const props = defineProps<{
  updateInfo: UpdateInfo
  progress?: UpdateInstallProgress
}>()

const { t, te, locale } = useI18n()

const blocks = computed(() => parseReleaseNotes(props.updateInfo.notes, locale.value))
const publishedDate = computed(() => formatReleaseDate(props.updateInfo.publishedAt, locale.value))

const isWorking = computed(
  () =>
    props.progress?.stage === 'downloading' ||
    props.progress?.stage === 'verifying' ||
    props.progress?.stage === 'installing',
)

const stageLabel = computed(() => {
  const stage = props.progress?.stage
  if (stage === 'verifying') return t('updateVerifying')
  if (stage === 'installing') return t('updateInstalling')
  return t('updateDownloading')
})

const progressBytes = computed(() => {
  const p = props.progress
  if (!p || p.stage !== 'downloading') return ''
  if (p.total && p.total > 0) return `${size(p.downloaded)} / ${size(p.total)}`
  if (p.downloaded > 0) return size(p.downloaded)
  return ''
})

const progressPercent = computed(() => {
  const p = props.progress
  if (!p) return 0
  if (p.stage === 'verifying' || p.stage === 'installing') return 100
  return Math.max(0, Math.min(100, p.percent ?? 0))
})

const errorMessage = computed(() => {
  const code = props.progress?.error
  if (!code) return ''
  return t(te('error.' + code) ? 'error.' + code : 'error.updateDownloadFailed')
})
</script>

<template>
  <div class="update-sheet">
    <div class="update-hero">
      <div class="update-icon-wrap" aria-hidden="true">
        <img src="/app-192.png" alt="" class="update-app-icon" width="44" height="44" />
      </div>

      <div class="update-heading">
        <h2 class="update-title">{{ t('updateTitleVersion', { v: updateInfo.latest }) }}</h2>
        <time v-if="publishedDate" class="update-date">{{ publishedDate }}</time>
      </div>
    </div>

    <div class="update-notes-panel" tabindex="0">
      <template v-if="blocks.length">
        <template v-for="(block, bIdx) in blocks" :key="bIdx">
          <h3 v-if="block.type === 'heading'" class="note-heading">
            {{ block.text }}
          </h3>

          <ul v-else-if="block.type === 'list'" class="note-list">
            <li v-for="(item, iIdx) in block.items" :key="iIdx" class="note-list-item">
              <span class="note-bullet" aria-hidden="true" />
              <span class="note-line">
                <template v-for="(tok, tIdx) in item" :key="tIdx">
                  <strong v-if="tok.type === 'strong'" class="note-strong">{{ tok.value }}</strong>
                  <code v-else-if="tok.type === 'code'" class="note-code">{{ tok.value }}</code>
                  <template v-else>{{ tok.value }}</template>
                </template>
              </span>
            </li>
          </ul>

          <p v-else class="note-para">
            <template v-for="(tok, tIdx) in block.tokens" :key="tIdx">
              <strong v-if="tok.type === 'strong'" class="note-strong">{{ tok.value }}</strong>
              <code v-else-if="tok.type === 'code'" class="note-code">{{ tok.value }}</code>
              <template v-else>{{ tok.value }}</template>
            </template>
          </p>
        </template>
      </template>

      <p v-else class="note-empty">{{ t('noReleaseNotes') }}</p>
    </div>

    <div v-if="isWorking" class="update-progress-card" role="status" aria-live="polite">
      <div class="progress-top">
        <span class="progress-stage">
          <Loader2 class="progress-spin" aria-hidden="true" />
          <span>{{ stageLabel }}</span>
        </span>
        <span class="progress-meta">
          <span v-if="progressBytes">{{ progressBytes }}</span>
          <span v-if="progressBytes" class="meta-sep">·</span>
          <strong class="progress-pct">{{ progressPercent }}%</strong>
        </span>
      </div>

      <div class="progress-track">
        <div
          class="progress-fill"
          :class="{ 'is-indeterminate': progress?.stage === 'downloading' && !progress?.total }"
          :style="{ width: `${progressPercent}%` }"
        />
      </div>
    </div>

    <div v-else-if="progress?.stage === 'ready'" class="update-ready-bar" role="status">
      <CheckCircle2 class="ready-ico" aria-hidden="true" />
      <span>{{ t('updateReadyBanner') }}</span>
    </div>

    <div v-else-if="progress?.stage === 'error' && errorMessage" class="update-error-bar" role="alert">
      <AlertCircle class="error-ico" aria-hidden="true" />
      <span>{{ errorMessage }}</span>
    </div>
  </div>
</template>

<style scoped>
.update-sheet {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.update-hero {
  display: flex;
  align-items: center;
  gap: 13px;
  padding: 2px 32px 0 0;
}

.update-icon-wrap {
  width: 44px;
  height: 44px;
  border-radius: 12px;
  background: var(--surface-elevated);
  box-shadow: var(--shadow-card);
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  overflow: hidden;
}

.update-app-icon {
  width: 44px;
  height: 44px;
  display: block;
}

.update-heading {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.update-title {
  margin: 0;
  font-size: 17.5px;
  font-weight: 700;
  letter-spacing: -0.024em;
  line-height: 1.2;
  color: var(--ink);
  font-variant-numeric: tabular-nums;
}

.update-date {
  font-size: 12.5px;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}

.update-notes-panel {
  padding: 15px 17px;
  border-radius: 14px;
  background: var(--surface);
  border: 1px solid var(--line);
  max-height: min(44vh, 272px);
  overflow-y: auto;
  overflow-x: hidden;
  overflow-wrap: anywhere;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.update-notes-panel:focus-visible {
  outline: 2px solid var(--brand-ring);
  outline-offset: -1px;
}

.note-heading {
  margin: 4px 0 0;
  font-size: 13px;
  font-weight: 650;
  color: var(--ink);
  letter-spacing: -0.01em;
}

.note-heading:first-child {
  margin-top: 0;
}

.note-para,
.note-empty {
  margin: 0;
  font-size: 13.5px;
  line-height: 1.66;
  color: var(--ink-secondary);
}

.note-empty {
  color: var(--muted);
}

.note-list {
  margin: 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.note-list-item {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  font-size: 13.5px;
  line-height: 1.62;
  color: var(--ink-secondary);
}

.note-bullet {
  width: 5px;
  height: 5px;
  border-radius: 999px;
  background: var(--brand);
  flex-shrink: 0;
  margin-top: 8.5px;
}

.note-line {
  min-width: 0;
  flex: 1;
}

.note-strong {
  font-weight: 600;
  color: var(--ink);
}

.note-code {
  font-family: ui-monospace, 'SFMono-Regular', 'JetBrains Mono', Consolas, monospace;
  font-size: 12px;
  padding: 1px 5px;
  border-radius: 5px;
  background: var(--surface-subtle);
  border: 1px solid var(--line);
  color: var(--ink);
}

.update-progress-card {
  padding: 12px 14px;
  border-radius: 12px;
  background: var(--surface);
  border: 1px solid var(--line);
  display: flex;
  flex-direction: column;
  gap: 9px;
}

.progress-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  font-size: 12.5px;
}

.progress-stage {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  font-weight: 560;
  color: var(--ink);
}

.progress-spin {
  width: 14px;
  height: 14px;
  color: var(--brand);
  animation: update-spin 0.9s linear infinite;
  flex-shrink: 0;
}

.progress-meta {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-family: ui-monospace, 'SFMono-Regular', 'JetBrains Mono', Consolas, monospace;
  font-size: 11.5px;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}

.meta-sep {
  opacity: 0.6;
}

.progress-pct {
  color: var(--ink);
  font-weight: 650;
}

.progress-track {
  height: 4px;
  border-radius: 999px;
  background: var(--line-strong);
  overflow: hidden;
}

.progress-fill {
  height: 100%;
  border-radius: 999px;
  background: var(--brand);
  transition: width 160ms ease;
}

.progress-fill.is-indeterminate {
  width: 38% !important;
  animation: update-slide 1.25s ease-in-out infinite;
}

.update-ready-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 13px;
  border-radius: 11px;
  background: var(--success-soft);
  color: var(--success);
  font-size: 12.5px;
  font-weight: 560;
  line-height: 1.45;
}

.ready-ico {
  width: 15px;
  height: 15px;
  flex-shrink: 0;
}

.update-error-bar {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 10px 12px;
  border-radius: 11px;
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 12.5px;
  line-height: 1.5;
}

.error-ico {
  width: 15px;
  height: 15px;
  flex-shrink: 0;
  margin-top: 1.5px;
}

@keyframes update-spin {
  to {
    transform: rotate(360deg);
  }
}

@keyframes update-slide {
  0% {
    transform: translateX(-100%);
  }
  100% {
    transform: translateX(300%);
  }
}
</style>
