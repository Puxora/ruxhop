<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowRight,
  ArrowUpRight,
  Check,
  ChevronLeft,
  Laptop,
  Monitor,
  MoreHorizontal,
  Plus,
  RefreshCw,
  Search,
  Server,
  Smartphone,
  X,
} from 'lucide-vue-next'

type DeviceId = 'server' | 'macbook' | 'phone'

interface PeerDevice {
  id: DeviceId
  kind: 'server' | 'laptop' | 'phone'
  sending?: boolean
}

const emit = defineEmits<{
  openHome: []
}>()

const { t } = useI18n()

const RING_R = 54
const RING_C = 2 * Math.PI * RING_R

const peers: PeerDevice[] = [
  { id: 'server', kind: 'server', sending: true },
  { id: 'macbook', kind: 'laptop' },
  { id: 'phone', kind: 'phone' },
]

const activeDevice = ref<DeviceId | null>(null)
const phase = ref<'sending' | 'done'>('sending')
const progress = ref(51)
const liveBadgePct = ref(64)
const tileHover = ref(false)
let timer: ReturnType<typeof setInterval> | undefined
let badgeTimer: ReturnType<typeof setInterval> | undefined

const activePeerObj = computed(
  () => peers.find((p) => p.id === activeDevice.value) ?? peers[0]
)

const ringOffset = computed(() => RING_C * (1 - progress.value / 100))
const transferredMb = computed(() => ((482 * progress.value) / 100).toFixed(1))

function openTransfer(id: DeviceId) {
  activeDevice.value = id
  startHop()
}

function startHop() {
  if (timer) clearInterval(timer)
  phase.value = 'sending'
  progress.value = 18

  timer = setInterval(() => {
    progress.value = Math.min(100, progress.value + 16)
    if (progress.value >= 100) {
      phase.value = 'done'
      if (timer) clearInterval(timer)
    }
  }, 150)
}

onMounted(() => {
  const reduced =
    typeof window !== 'undefined' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  if (reduced) return

  badgeTimer = setInterval(() => {
    if (activeDevice.value || tileHover.value || (typeof document !== 'undefined' && document.hidden)) return
    liveBadgePct.value = liveBadgePct.value >= 96 ? 18 : liveBadgePct.value + 3
  }, 260)
})

onBeforeUnmount(() => {
  if (timer) clearInterval(timer)
  if (badgeTimer) clearInterval(badgeTimer)
})
</script>

<template>
  <!-- 2-column Bento Device Grid -->
  <div v-if="!activeDevice" class="canvas-pane" @mouseenter="tileHover = true" @mouseleave="tileHover = false">
    <div class="pane-head">
      <h2 class="pane-title">{{ t('stage.devicesHeading') }}</h2>
      <div class="pane-actions">
        <span class="circle-icon-btn" aria-hidden="true">
          <Search class="h-3.5 w-3.5" />
        </span>
        <button type="button" class="soft-pill-btn" @click="emit('openHome')">
          <Plus class="h-3.5 w-3.5" />
          <span>{{ t('stage.addDevice') }}</span>
        </button>
      </div>
    </div>

    <div class="device-bento-grid">
      <div class="device-tile">
        <div class="tile-top">
          <span class="tile-icon is-brand">
            <Monitor class="h-4 w-4" />
          </span>
          <span class="local-pill">{{ t('stage.localTag') }}</span>
        </div>
        <div class="tile-name">{{ t('stage.localName') }}</div>
        <div class="tile-foot">
          <span class="tile-status">
            <span class="online-dot" />
            <span>{{ t('stage.localStatus') }}</span>
          </span>
        </div>
      </div>

      <button
        v-for="device in peers"
        :key="device.id"
        type="button"
        class="device-tile is-peer"
        @click="openTransfer(device.id)"
      >
        <div class="tile-top">
          <span class="tile-icon">
            <Laptop v-if="device.kind === 'laptop'" class="h-4 w-4" />
            <Server v-else-if="device.kind === 'server'" class="h-4 w-4" />
            <Smartphone v-else class="h-4 w-4" />
          </span>
          <span v-if="device.sending" class="sending-pill">
            {{ t('stage.sendingPillPct', { pct: liveBadgePct }) }}
          </span>
        </div>
        <div class="tile-name">{{ t(`stage.devices.${device.id}.name`) }}</div>
        <div class="tile-foot">
          <span class="tile-status">
            <span class="online-dot" />
            <span>{{ t(`stage.devices.${device.id}.meta`) }}</span>
          </span>
          <ArrowRight class="h-3.5 w-3.5 tile-arrow" />
        </div>
      </button>
    </div>
  </div>

  <!-- Push-in Transfer Halo Detail View -->
  <div v-else class="transfer-view">
    <div class="transfer-head">
      <div class="transfer-head-left">
        <button type="button" class="circle-back-btn" :aria-label="t('stage.back')" @click="activeDevice = null">
          <ChevronLeft class="h-4 w-4" />
        </button>

        <span class="detail-icon-tile">
          <Laptop v-if="activePeerObj.kind === 'laptop'" class="h-4 w-4" />
          <Server v-else-if="activePeerObj.kind === 'server'" class="h-4 w-4" />
          <Smartphone v-else class="h-4 w-4" />
        </span>

        <div class="detail-meta">
          <div class="transfer-peer-name">{{ t(`stage.devices.${activeDevice}.name`) }}</div>
          <div class="detail-status">
            <span class="online-dot" />
            <span>{{ t(`stage.devices.${activeDevice}.meta`) }}</span>
          </div>
        </div>
      </div>

      <button type="button" class="mini-ico-btn" :aria-label="t('stage.resend')" @click="startHop">
        <RefreshCw v-if="phase === 'done'" class="h-4 w-4" />
        <MoreHorizontal v-else class="h-4 w-4" />
      </button>
    </div>

    <div class="transfer-center">
      <div class="ring-box">
        <span class="ring-halo-outer" aria-hidden="true" />
        <svg class="ring-svg" viewBox="0 0 132 132" aria-hidden="true">
          <circle class="ring-bg" cx="66" cy="66" :r="RING_R" />
          <circle
            class="ring-fg"
            :class="{ 'is-done': phase === 'done' }"
            cx="66"
            cy="66"
            :r="RING_R"
            :stroke-dasharray="RING_C"
            :stroke-dashoffset="ringOffset"
          />
        </svg>

        <div class="ring-inner">
          <div v-if="phase !== 'done'" class="window-pct-box">
            <div class="mini-win-dots" aria-hidden="true">
              <span /><span />
            </div>
            <span class="ring-pct">{{ progress }}%</span>
          </div>
          <span v-else class="done-badge">
            <Check class="h-5 w-5" />
          </span>
        </div>
      </div>

      <div class="stage-status-pill" :class="{ 'is-done': phase === 'done' }">
        <span class="pill-dot" />
        <span>{{ phase === 'done' ? t('stage.doneBadge') : t('stage.sendingBadge') }}</span>
      </div>

      <div class="transfer-file-card">
        <div class="tf-top">
          <span class="tf-dir-tile">
            <ArrowUpRight class="h-3.5 w-3.5" />
          </span>
          <span class="tf-name">{{ t('stage.sampleFile') }}</span>
          <button type="button" class="tf-action-btn" :aria-label="t('stage.resend')" @click="startHop">
            <RefreshCw v-if="phase === 'done'" class="h-3.5 w-3.5" />
            <X v-else class="h-3.5 w-3.5" />
          </button>
        </div>

        <div class="tf-bottom">
          <span class="tf-speed-wrap">
            <strong class="tf-speed">
              {{ t(`stage.devices.${activeDevice}.speed`) }} {{ t('stage.speedUnit') }}
            </strong>
            <span>· {{ phase === 'done' ? t('stage.delivered') : t('stage.etaText') }}</span>
          </span>
          <span class="tf-bytes">{{ transferredMb }} MB / {{ t('stage.sampleSize') }}</span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.canvas-pane,
.transfer-view {
  flex: 1;
  display: flex;
  flex-direction: column;
}

.pane-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 18px;
}

.pane-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 18px;
  font-weight: 700;
  color: var(--ink);
}

.pane-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.circle-icon-btn,
.circle-back-btn {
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

.circle-back-btn {
  cursor: pointer;
}

.circle-back-btn:hover {
  color: var(--ink);
  border-color: var(--line-strong);
}

.soft-pill-btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 32px;
  padding: 0 13px;
  border-radius: 999px;
  border: 1px solid var(--line);
  background: var(--stage-card);
  color: var(--ink);
  font-size: 12.5px;
  font-weight: 500;
  cursor: pointer;
  white-space: nowrap;
}

.soft-pill-btn:hover {
  border-color: var(--line-strong);
  background: var(--surface-hover);
}

.device-bento-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 16px;
}

@media (min-width: 560px) {
  .device-bento-grid {
    grid-template-columns: repeat(2, 1fr);
  }
}

.device-tile {
  display: flex;
  flex-direction: column;
  padding: 20px 22px;
  min-height: 146px;
  border-radius: 16px;
  border: 1px solid var(--line);
  background: var(--stage-card);
  color: var(--ink);
  text-align: left;
  transition: border-color 160ms ease, background-color 160ms ease, transform 180ms var(--ease-out-expo);
}

.device-tile.is-peer {
  cursor: pointer;
}

.device-tile.is-peer:hover {
  border-color: var(--brand-line);
  background: var(--stage-canvas);
  transform: translateY(-1px);
}

.tile-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.tile-icon {
  width: 36px;
  height: 36px;
  border-radius: 10px;
  background: var(--surface-hover);
  color: var(--ink-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.tile-icon.is-brand {
  background: var(--brand-soft);
  color: var(--brand);
}

.local-pill,
.sending-pill {
  padding: 2px 9px;
  border-radius: 999px;
  background: var(--brand-soft);
  color: var(--brand-text);
  font-size: 11.5px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}

.tile-name {
  margin-top: auto;
  padding-top: 22px;
  font-size: 15px;
  font-weight: 700;
  color: var(--ink);
}

.tile-foot {
  margin-top: 6px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.tile-status {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--ink-muted);
}

.online-dot {
  width: 6px;
  height: 6px;
  border-radius: 999px;
  background: var(--success);
  flex-shrink: 0;
}

.tile-arrow {
  color: var(--ink-muted);
  flex-shrink: 0;
  transition: transform 160ms ease, color 160ms ease;
}

.device-tile.is-peer:hover .tile-arrow {
  color: var(--ink);
  transform: translateX(2px);
}

.transfer-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.transfer-head-left {
  display: flex;
  align-items: center;
  gap: 10px;
}

.detail-icon-tile {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: var(--stage-card);
  border: 1px solid var(--line);
  color: var(--ink-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.detail-meta {
  display: flex;
  flex-direction: column;
}

.transfer-peer-name {
  font-family: var(--font-display);
  font-size: 14.5px;
  font-weight: 700;
  color: var(--ink);
  line-height: 1.2;
}

.detail-status {
  margin-top: 2px;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 11.5px;
  color: var(--ink-muted);
}

.mini-ico-btn {
  width: 28px;
  height: 28px;
  border-radius: 8px;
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

.transfer-center {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 16px 0 4px;
  text-align: center;
}

.ring-box {
  position: relative;
  width: 138px;
  height: 138px;
  display: flex;
  align-items: center;
  justify-content: center;
}

.ring-halo-outer {
  position: absolute;
  inset: -10px;
  border-radius: 999px;
  background: radial-gradient(circle, rgba(var(--brand-rgb), 0.1) 0%, rgba(var(--brand-rgb), 0.02) 60%, transparent 74%);
  border: 1px solid rgba(var(--brand-rgb), 0.08);
  pointer-events: none;
}

.ring-svg {
  width: 132px;
  height: 132px;
  transform: rotate(-90deg);
}

.ring-bg {
  fill: var(--stage-canvas);
  stroke: var(--stage-ring-track);
  stroke-width: 4.5;
}

.ring-fg {
  fill: none;
  stroke: var(--brand);
  stroke-width: 4.5;
  stroke-linecap: round;
  transition: stroke-dashoffset 150ms var(--ease-out-expo), stroke 200ms ease;
}

.ring-fg.is-done {
  stroke: var(--success);
}

.ring-inner {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
}

.window-pct-box {
  width: 54px;
  height: 38px;
  border-radius: 7px;
  border: 1.6px solid var(--ink);
  background: var(--stage-canvas);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  overflow: hidden;
}

.mini-win-dots {
  width: 100%;
  padding: 3px 5px;
  border-bottom: 1px solid var(--line-strong);
  display: flex;
  gap: 3px;
}

.mini-win-dots span {
  width: 3px;
  height: 3px;
  border-radius: 999px;
  background: var(--ink);
}

.ring-pct {
  font-family: var(--font-mono);
  font-size: 13.5px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  color: var(--brand);
  line-height: 1.5;
}

.done-badge {
  width: 36px;
  height: 36px;
  border-radius: 999px;
  background: var(--success-soft);
  color: var(--success);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.stage-status-pill {
  margin-top: 14px;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 5px 14px;
  border-radius: 999px;
  background: var(--stage-canvas);
  box-shadow: var(--shadow-card);
  font-size: 12px;
  font-weight: 600;
  color: var(--brand-text);
}

.stage-status-pill.is-done {
  color: var(--success);
}

.pill-dot {
  width: 6px;
  height: 6px;
  border-radius: 999px;
  background: currentColor;
}

.transfer-file-card {
  margin-top: 16px;
  width: 100%;
  max-width: 380px;
  padding: 13px 15px;
  border-radius: 14px;
  background: var(--stage-canvas);
  border: 1px solid var(--line);
  display: flex;
  flex-direction: column;
  gap: 10px;
  text-align: left;
}

.tf-top {
  display: flex;
  align-items: center;
  gap: 10px;
}

.tf-dir-tile {
  width: 28px;
  height: 28px;
  border-radius: 8px;
  background: var(--brand-soft);
  color: var(--brand);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}

.tf-name {
  flex: 1;
  min-width: 0;
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 650;
  color: var(--ink);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tf-action-btn {
  width: 26px;
  height: 26px;
  border-radius: 999px;
  border: none;
  background: var(--stage-card);
  color: var(--ink-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.tf-action-btn:hover {
  color: var(--ink);
}

.tf-bottom {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  font-size: 12px;
  color: var(--ink-muted);
}

.tf-speed-wrap {
  display: inline-flex;
  align-items: center;
  gap: 5px;
}

.tf-speed {
  font-family: var(--font-mono);
  font-weight: 700;
  color: var(--brand-text);
}

.tf-bytes {
  font-family: var(--font-mono);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
}
</style>
