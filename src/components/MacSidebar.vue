<script setup lang="ts">
import type { Component } from 'vue'
import { useI18n } from 'vue-i18n'
import { LockKeyhole, Settings2 } from 'lucide-vue-next'
import { startWindowDrag } from '../chrome'

export interface SidebarNavItem {
  key: 'home' | 'clipboard' | 'history'
  label: string
  icon: Component
  badge?: number
  subtleCount?: number
}

defineProps<{
  activeKey: string
  items: SidebarNavItem[]
  settingsOpen?: boolean
  hasUpdate?: boolean
  internet?: boolean
  miniName?: string
  miniStatus?: string
}>()

const emit = defineEmits<{
  select: [key: 'home' | 'clipboard' | 'history']
  openSettings: []
  openMiniJob: []
}>()

const { t } = useI18n()
</script>

<template>
  <aside class="mac-sidebar" :aria-label="t('title')">
    <div class="mac-traffic-safe window-drag-region" @mousedown="startWindowDrag" />

    <div class="mac-brand window-drag-region" @mousedown="startWindowDrag">
      <img src="/ruxhop.png" alt="" class="mac-brand-logo" draggable="false" />
      <span class="mac-brand-name">{{ t('title') }}</span>
    </div>

    <nav class="mac-nav" :aria-label="t('title')">
      <button
        v-for="item in items"
        :key="item.key"
        type="button"
        class="mac-nav-item"
        :class="{ 'is-active': !settingsOpen && activeKey === item.key }"
        :aria-current="!settingsOpen && activeKey === item.key ? 'page' : undefined"
        @click="emit('select', item.key)"
      >
        <component :is="item.icon" class="mac-nav-icon" />
        <span class="mac-nav-label">{{ item.label }}</span>
        <span v-if="item.badge" class="mac-nav-badge">{{ item.badge }}</span>
        <span v-else-if="item.subtleCount" class="mac-nav-count">{{ item.subtleCount }}</span>
      </button>
    </nav>

    <div class="mac-sidebar-spacer window-drag-region" @mousedown="startWindowDrag" />

    <div v-if="miniName" class="mac-mini-wrap">
      <button type="button" class="mac-mini-pill" @click="emit('openMiniJob')">
        <span class="mini-dot" />
        <span class="mac-mini-copy">
          <span class="mac-mini-name">{{ miniName }}</span>
          <span v-if="miniStatus" class="mac-mini-meta">{{ miniStatus }}</span>
        </span>
      </button>
    </div>

    <div class="mac-sidebar-foot">
      <button
        type="button"
        class="mac-nav-item"
        :class="{ 'is-active': settingsOpen }"
        :aria-current="settingsOpen ? 'page' : undefined"
        @click="emit('openSettings')"
      >
        <span class="mac-settings-icon-wrap">
          <Settings2 class="mac-nav-icon" />
          <span v-if="hasUpdate && !settingsOpen" class="mac-update-dot" aria-hidden="true" />
        </span>
        <span class="mac-nav-label">{{ t('settings') }}</span>
      </button>

      <div class="mac-security-foot">
        <LockKeyhole />
        <span>{{ t('e2e') }} · {{ t(internet ? 'wan' : 'local') }}</span>
      </div>
    </div>
  </aside>
</template>

<style scoped>
.mac-sidebar {
  width: 212px;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  background: var(--bg);
  border-right: 1px solid var(--line);
  user-select: none;
  min-height: 0;
}

.mac-traffic-safe {
  height: 52px;
  flex-shrink: 0;
}

.mac-brand {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 2px 14px 12px;
}

.mac-brand-logo {
  width: 20px;
  height: 20px;
  flex-shrink: 0;
}

.mac-brand-name {
  font-size: 13.5px;
  font-weight: 640;
  letter-spacing: -0.02em;
  color: var(--ink);
}

.mac-nav {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 0 10px;
}

.mac-nav-item {
  width: 100%;
  height: 34px;
  padding: 0 10px;
  border-radius: 9px;
  display: flex;
  align-items: center;
  gap: 9px;
  font-size: 13px;
  font-weight: 520;
  color: var(--ink-secondary);
  text-align: left;
}

.mac-nav-item:hover:not(.is-active) {
  background: var(--surface-hover);
  color: var(--ink);
}

.mac-nav-item.is-active {
  background: var(--brand-soft);
  color: var(--brand-text);
  font-weight: 590;
}

.mac-nav-item:active {
  transform: none;
}

.mac-nav-icon {
  width: 15.5px;
  height: 15.5px;
  flex-shrink: 0;
}

.mac-nav-label {
  flex: 1 1 0;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mac-nav-badge {
  min-width: 18px;
  height: 18px;
  padding: 0 5px;
  border-radius: 999px;
  background: var(--brand);
  color: var(--on-brand);
  font-size: 10.5px;
  font-weight: 640;
  line-height: 18px;
  text-align: center;
  font-variant-numeric: tabular-nums;
  flex-shrink: 0;
}

.mac-nav-count {
  font-size: 11.5px;
  font-weight: 560;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
  flex-shrink: 0;
}

.mac-nav-item.is-active .mac-nav-count {
  color: var(--brand-text);
}

.mac-sidebar-spacer {
  flex: 1 1 auto;
  min-height: 12px;
}

.mac-mini-wrap {
  padding: 0 10px 8px;
}

.mac-mini-pill {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border-radius: 10px;
  background: var(--surface-elevated);
  box-shadow: var(--shadow-card);
  text-align: left;
}

.mac-mini-pill:hover {
  box-shadow: var(--shadow-card-hover);
}

.mac-mini-copy {
  flex: 1 1 0;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.mac-mini-name {
  font-size: 12px;
  font-weight: 560;
  color: var(--ink);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.mac-mini-meta {
  font-size: 11px;
  color: var(--brand-text);
  font-variant-numeric: tabular-nums;
}

.mac-sidebar-foot {
  padding: 8px 10px 12px;
  border-top: 1px solid var(--line);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.mac-settings-icon-wrap {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.mac-update-dot {
  position: absolute;
  top: -2px;
  right: -3px;
  width: 6.5px;
  height: 6.5px;
  border-radius: 50%;
  background: var(--brand);
  box-shadow: 0 0 0 1.5px var(--bg);
}

.mac-security-foot {
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 2px 10px 0;
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.mac-security-foot .lucide {
  width: 11.5px;
  height: 11.5px;
  flex-shrink: 0;
}
</style>
