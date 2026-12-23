<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Clipboard, History, Home, Monitor, Settings, UserRound } from 'lucide-vue-next'
import StageHomeView from './stage/StageHomeView.vue'
import StageDevicesView from './stage/StageDevicesView.vue'
import StageClipboardView from './stage/StageClipboardView.vue'
import StageHistoryView from './stage/StageHistoryView.vue'

type NavKey = 'home' | 'devices' | 'clipboard' | 'history'

const { t } = useI18n()

const navItems: Array<{ key: NavKey; labelKey: string; badge?: number }> = [
  { key: 'home', labelKey: 'stage.sidebar.home' },
  { key: 'devices', labelKey: 'stage.sidebar.devices' },
  { key: 'clipboard', labelKey: 'stage.sidebar.clipboard', badge: 3 },
  { key: 'history', labelKey: 'stage.sidebar.history', badge: 1 },
]

const activeNav = ref<NavKey>('devices')

const navSliderStyle = computed(() => {
  const index = navItems.findIndex((i) => i.key === activeNav.value)
  return { transform: `translateY(${Math.max(0, index) * 40}px)` }
})
</script>

<template>
  <div class="stage-root animate-rise-delay-2">
    <div class="stage-aura" aria-hidden="true" />

    <div class="rux-window">
      <aside class="rux-sidebar">
        <div>
          <div class="rux-brand">
            <img src="/app-192.png" :alt="t('brand.name')" width="24" height="24" class="rux-logo" />
            <span class="rux-brand-name">{{ t('brand.name') }}</span>
          </div>

          <nav class="rux-nav" :aria-label="t('brand.name')">
            <div class="rux-nav-slider" :style="navSliderStyle" aria-hidden="true" />
            <button
              v-for="item in navItems"
              :key="item.key"
              type="button"
              class="rux-nav-btn"
              :class="{ 'is-active': activeNav === item.key }"
              @click="activeNav = item.key"
            >
              <span class="nav-lead">
                <Home v-if="item.key === 'home'" class="nav-ico" />
                <Monitor v-else-if="item.key === 'devices'" class="nav-ico" />
                <Clipboard v-else-if="item.key === 'clipboard'" class="nav-ico" />
                <History v-else class="nav-ico" />
                <span>{{ t(item.labelKey) }}</span>
              </span>
              <span v-if="item.badge" class="nav-badge">{{ item.badge }}</span>
            </button>
          </nav>
        </div>

        <div class="rux-sidebar-foot">
          <div class="foot-item">
            <Settings class="nav-ico" />
            <span>{{ t('stage.sidebar.settings') }}</span>
          </div>
          <button type="button" class="foot-item is-btn" @click="activeNav = 'devices'">
            <UserRound class="nav-ico" />
            <span>{{ t('stage.sidebar.account') }}</span>
          </button>
        </div>
      </aside>

      <div class="mobile-shell-tabs">
        <button
          v-for="item in navItems"
          :key="item.key"
          type="button"
          class="mobile-tab"
          :class="{ 'is-active': activeNav === item.key }"
          @click="activeNav = item.key"
        >
          {{ t(item.labelKey) }}
        </button>
      </div>

      <div class="rux-canvas">
        <StageHomeView v-if="activeNav === 'home'" @enter-devices="activeNav = 'devices'" />
        <StageDevicesView v-else-if="activeNav === 'devices'" @open-home="activeNav = 'home'" />
        <StageClipboardView v-else-if="activeNav === 'clipboard'" />
        <StageHistoryView v-else />
      </div>
    </div>
  </div>
</template>

<style scoped>
.stage-root {
  position: relative;
  width: 100%;
  margin: clamp(24px, 3.2vh, 38px) auto 0;
}

.stage-aura {
  position: absolute;
  inset: -32px 10% auto;
  height: 240px;
  background: var(--stage-halo);
  filter: blur(44px);
  pointer-events: none;
  z-index: 0;
}

.rux-window {
  position: relative;
  z-index: 2;
  display: grid;
  grid-template-columns: 1fr;
  gap: 10px;
  padding: 10px;
  border-radius: 22px;
  background: var(--stage-shell);
  box-shadow: var(--shadow-window);
}

@media (min-width: 760px) {
  .rux-window {
    grid-template-columns: 224px minmax(0, 1fr);
    min-height: clamp(490px, 58vh, 576px);
  }
}

.rux-sidebar {
  display: none;
  flex-direction: column;
  justify-content: space-between;
  padding: 14px 8px 10px;
}

@media (min-width: 760px) {
  .rux-sidebar {
    display: flex;
  }
}

.rux-brand {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 2px 10px 18px;
}

.rux-logo {
  border-radius: 7px;
  display: block;
}

.rux-brand-name {
  font-family: var(--font-display);
  font-size: 15px;
  font-weight: 700;
  color: var(--ink);
  letter-spacing: -0.02em;
}

.rux-nav {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.rux-nav-slider {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 36px;
  border-radius: 11px;
  background: var(--stage-canvas);
  box-shadow: var(--shadow-xs);
  transition: transform 260ms var(--ease-out-expo);
  pointer-events: none;
}

.rux-nav-btn {
  position: relative;
  z-index: 1;
  height: 36px;
  padding: 0 11px;
  border: none;
  border-radius: 11px;
  background: transparent;
  color: var(--ink-secondary);
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 13.5px;
  font-weight: 500;
  cursor: pointer;
  transition: color 150ms ease;
}

.rux-nav-btn:hover {
  color: var(--ink);
}

.rux-nav-btn.is-active {
  color: var(--ink);
  font-weight: 600;
}

.rux-nav-btn.is-active .nav-ico {
  color: var(--brand);
}

.nav-lead {
  display: inline-flex;
  align-items: center;
  gap: 10px;
}

.nav-ico {
  width: 16px;
  height: 16px;
  flex-shrink: 0;
}

.nav-badge {
  min-width: 20px;
  height: 18px;
  padding: 0 6px;
  border-radius: 999px;
  background: var(--brand-soft);
  color: var(--brand-text);
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 600;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.rux-sidebar-foot {
  margin-top: auto;
  padding-top: 10px;
  border-top: 1px solid var(--line);
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.foot-item {
  height: 34px;
  padding: 0 11px;
  border-radius: 10px;
  border: none;
  background: transparent;
  color: var(--ink-secondary);
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 13px;
  font-weight: 500;
}

.foot-item.is-btn {
  cursor: pointer;
  transition: background-color 150ms ease, color 150ms ease;
}

.foot-item.is-btn:hover {
  background: var(--surface-hover);
  color: var(--ink);
}

.mobile-shell-tabs {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 4px;
  padding: 4px;
  border-radius: 12px;
  background: var(--stage-canvas);
  border: 1px solid var(--line);
}

@media (min-width: 760px) {
  .mobile-shell-tabs {
    display: none;
  }
}

.mobile-tab {
  padding: 7px 6px;
  border: none;
  border-radius: 9px;
  background: transparent;
  color: var(--ink-secondary);
  font-size: 12.5px;
  font-weight: 500;
  cursor: pointer;
}

.mobile-tab.is-active {
  background: var(--brand-soft);
  color: var(--brand-text);
  font-weight: 600;
}

.rux-canvas {
  border-radius: 16px;
  background: var(--stage-canvas);
  border: 1px solid var(--line);
  padding: clamp(22px, 2.8vw, 32px);
  display: flex;
  flex-direction: column;
  min-height: clamp(468px, 55.5vh, 554px);
}
</style>
