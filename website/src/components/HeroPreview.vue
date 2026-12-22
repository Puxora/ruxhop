<script setup lang="ts">
import { onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, Laptop, Monitor, Send, Server, ShieldCheck, Smartphone } from 'lucide-vue-next'

type RouteType = 'lan' | 'p2p' | 'relay'
type DeviceKind = 'desktop' | 'laptop' | 'server' | 'phone'

interface PreviewDevice {
  id: string
  nameKey: string
  metaKey: string
  kind: DeviceKind
  route: RouteType
  latency: string
}

const { t } = useI18n()

const devices: PreviewDevice[] = [
  {
    id: 'macbook',
    nameKey: 'preview.devices.macbook',
    metaKey: 'preview.deviceMeta.macbook',
    kind: 'laptop',
    route: 'lan',
    latency: '1.2 ms',
  },
  {
    id: 'server',
    nameKey: 'preview.devices.server',
    metaKey: 'preview.deviceMeta.server',
    kind: 'server',
    route: 'p2p',
    latency: '14 ms',
  },
  {
    id: 'iphone',
    nameKey: 'preview.devices.iphone',
    metaKey: 'preview.deviceMeta.iphone',
    kind: 'phone',
    route: 'relay',
    latency: '28 ms',
  },
]

const selectedId = ref<string>('macbook')
const phase = ref<'idle' | 'sending' | 'done'>('done')
const progress = ref(100)
let timer: ReturnType<typeof setInterval> | undefined

function triggerHop(deviceId: string) {
  selectedId.value = deviceId
  if (timer) clearInterval(timer)
  phase.value = 'sending'
  progress.value = 14

  timer = setInterval(() => {
    progress.value = Math.min(100, progress.value + 22)
    if (progress.value >= 100) {
      phase.value = 'done'
      if (timer) clearInterval(timer)
    }
  }, 140)
}

onBeforeUnmount(() => {
  if (timer) clearInterval(timer)
})

function activeDevice(): PreviewDevice {
  return devices.find((d) => d.id === selectedId.value) ?? devices[0]
}
</script>

<template>
  <div class="window-frame animate-rise-delay-2">
    <div class="window-bar">
      <div class="window-brand">
        <img src="/app-192.png" :alt="t('brand.name')" width="20" height="20" class="window-icon" />
        <span class="window-title">{{ t('preview.windowTitle') }}</span>
      </div>

      <div class="window-status">
        <span class="status-dot" />
        <span>{{ t('preview.centerOnline') }}</span>
      </div>
    </div>

    <div class="window-body">
      <div class="device-list">
        <button
          v-for="device in devices"
          :key="device.id"
          type="button"
          class="device-row"
          :class="{ 'is-selected': selectedId === device.id }"
          @click="triggerHop(device.id)"
        >
          <span class="device-icon-wrap">
            <Laptop v-if="device.kind === 'laptop'" class="h-4 w-4" />
            <Server v-else-if="device.kind === 'server'" class="h-4 w-4" />
            <Smartphone v-else-if="device.kind === 'phone'" class="h-4 w-4" />
            <Monitor v-else class="h-4 w-4" />
          </span>

          <span class="device-info">
            <span class="device-name">{{ t(device.nameKey) }}</span>
            <span class="device-meta">{{ t(device.metaKey) }}</span>
          </span>

          <span class="route-pill" :class="`is-${device.route}`">
            <span>{{ t(`preview.routes.${device.route}`) }}</span>
            <span class="route-rtt">{{ device.latency }}</span>
          </span>

          <span class="send-chip">
            <Send class="h-3.5 w-3.5" />
          </span>
        </button>
      </div>

      <div class="transfer-bar">
        <div class="transfer-top">
          <div class="transfer-file">
            <span class="file-name">{{ t('preview.sampleFile') }}</span>
            <span class="file-size">{{ t('preview.sampleSize') }} → {{ t(activeDevice().nameKey) }}</span>
          </div>

          <span class="transfer-state" :class="{ 'is-done': phase === 'done' }">
            <Check v-if="phase === 'done'" class="h-3.5 w-3.5" />
            <span>{{ phase === 'done' ? t('preview.delivered') : `${progress}%` }}</span>
          </span>
        </div>

        <div class="progress-track">
          <div class="progress-fill" :style="{ width: `${progress}%` }" />
        </div>

        <div class="transfer-foot">
          <span class="verify-tag">
            <ShieldCheck class="h-3.5 w-3.5" />
            <span>{{ t('preview.verified') }}</span>
          </span>
          <span class="tap-hint">{{ t('preview.tapHint') }}</span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.window-frame {
  border-radius: var(--radius-xl);
  background: var(--surface);
  box-shadow: var(--shadow-window);
  overflow: hidden;
}

.window-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 13px 18px;
  border-bottom: 1px solid var(--line);
  background: var(--surface-elevated);
}

.window-brand {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.window-icon {
  border-radius: 5px;
}

.window-title {
  font-family: var(--font-display);
  font-size: 13.5px;
  font-weight: 700;
  color: var(--ink);
}

.window-status {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  font-size: 12px;
  font-weight: 500;
  color: var(--ink-secondary);
}

.status-dot {
  width: 7px;
  height: 7px;
  border-radius: 999px;
  background: var(--success);
}

.window-body {
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.device-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.device-row {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 13px;
  border-radius: var(--radius-md);
  border: 1px solid var(--line);
  background: var(--surface-elevated);
  color: var(--ink);
  text-align: left;
  cursor: pointer;
  transition: border-color 180ms ease, background-color 180ms ease, transform 200ms var(--ease-out-expo);
}

.device-row:hover {
  border-color: var(--line-strong);
  transform: translateY(-1px);
}

.device-row.is-selected {
  border-color: var(--brand-line);
  background: var(--brand-soft);
}

.device-icon-wrap {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: var(--surface-muted);
  color: var(--ink-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}

.device-row.is-selected .device-icon-wrap {
  background: var(--surface-elevated);
  color: var(--brand-text);
}

.device-info {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.device-name {
  font-size: 14px;
  font-weight: 600;
  color: var(--ink);
  line-height: 1.3;
}

.device-meta {
  font-size: 12px;
  color: var(--ink-muted);
}

.route-pill {
  display: none;
  align-items: center;
  gap: 6px;
  padding: 4px 9px;
  border-radius: 999px;
  font-size: 11.5px;
  font-weight: 500;
  white-space: nowrap;
}

@media (min-width: 480px) {
  .route-pill {
    display: inline-flex;
  }
}

.route-pill.is-lan {
  background: var(--success-soft);
  color: var(--success);
}

.route-pill.is-p2p {
  background: var(--info-soft);
  color: var(--info);
}

.route-pill.is-relay {
  background: var(--warning-soft);
  color: var(--warning);
}

.route-rtt {
  font-family: var(--font-mono);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
  opacity: 0.9;
}

.send-chip {
  width: 30px;
  height: 30px;
  border-radius: 999px;
  background: var(--surface-muted);
  color: var(--ink-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  transition: background-color 180ms ease, color 180ms ease;
}

.device-row.is-selected .send-chip {
  background: var(--brand);
  color: var(--on-brand);
}

.transfer-bar {
  padding: 14px;
  border-radius: var(--radius-md);
  background: var(--surface-muted);
  border: 1px solid var(--line);
}

.transfer-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.transfer-file {
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.file-name {
  font-family: var(--font-mono);
  font-size: 12.5px;
  font-weight: 500;
  color: var(--ink);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.file-size {
  font-size: 12px;
  color: var(--ink-muted);
}

.transfer-state {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-family: var(--font-mono);
  font-size: 12px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  color: var(--brand-text);
  white-space: nowrap;
}

.transfer-state.is-done {
  color: var(--success);
}

.progress-track {
  margin-top: 10px;
  height: 5px;
  border-radius: 999px;
  background: var(--line);
  overflow: hidden;
}

.progress-fill {
  height: 100%;
  border-radius: 999px;
  background: var(--brand);
  transition: width 180ms var(--ease-out-expo);
}

.transfer-foot {
  margin-top: 10px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  font-size: 11.5px;
  color: var(--ink-muted);
}

.verify-tag {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--ink-secondary);
  font-weight: 500;
}

.tap-hint {
  opacity: 0.85;
}
</style>
