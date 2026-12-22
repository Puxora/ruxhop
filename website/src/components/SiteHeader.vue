<script setup lang="ts">
import { ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { ArrowUpRight, Github, Menu, Moon, Sun, X } from 'lucide-vue-next'
import { NAV_ITEMS, SITE } from '@/data/site'
import { useTheme } from '@/composables/useTheme'
import { toggleSiteLocale } from '@/i18n'

const { t } = useI18n()
const route = useRoute()
const { isDark, cycleTheme } = useTheme()
const mobileOpen = ref(false)

watch(
  () => route.fullPath,
  () => {
    mobileOpen.value = false
  }
)

function isActive(prefix?: string): boolean {
  if (!prefix) return false
  return route.path === prefix || route.path.startsWith(`${prefix}/`)
}
</script>

<template>
  <header class="site-header">
    <div class="site-container header-inner">
      <RouterLink to="/" class="brand-link">
        <img src="/app-192.png" :alt="t('brand.name')" class="brand-logo" width="28" height="28" />
        <span class="brand-wordmark">{{ t('brand.name') }}</span>
      </RouterLink>

      <nav class="desktop-nav" :aria-label="t('nav.menu')">
        <RouterLink
          v-for="item in NAV_ITEMS"
          :key="item.to"
          :to="item.to"
          class="nav-link"
          :class="{ 'is-active': isActive(item.matchPrefix) }"
        >
          {{ t(item.key) }}
        </RouterLink>
      </nav>

      <div class="header-actions">
        <a :href="SITE.webAppUrl" target="_blank" rel="noopener noreferrer" class="web-link">
          <span>{{ t('nav.webApp') }}</span>
          <ArrowUpRight class="h-3.5 w-3.5" />
        </a>

        <button type="button" class="icon-btn" :aria-label="t('locale.switchLabel')" @click="toggleSiteLocale">
          <span class="locale-tag">{{ t('locale.switchLabel') }}</span>
        </button>

        <button type="button" class="icon-btn" :aria-label="t('theme.toggle')" @click="cycleTheme">
          <Sun v-if="isDark" class="h-4 w-4" />
          <Moon v-else class="h-4 w-4" />
        </button>

        <a
          :href="SITE.repoUrl"
          target="_blank"
          rel="noopener noreferrer"
          class="icon-btn"
          :aria-label="t('nav.github')"
        >
          <Github class="h-4 w-4" />
        </a>

        <button
          type="button"
          class="mobile-toggle icon-btn"
          :aria-label="mobileOpen ? t('nav.close') : t('nav.menu')"
          @click="mobileOpen = !mobileOpen"
        >
          <X v-if="mobileOpen" class="h-4 w-4" />
          <Menu v-else class="h-4 w-4" />
        </button>
      </div>
    </div>

    <div v-if="mobileOpen" class="mobile-drawer">
      <div class="site-container drawer-stack">
        <RouterLink
          v-for="item in NAV_ITEMS"
          :key="item.to"
          :to="item.to"
          class="drawer-link"
          :class="{ 'is-active': isActive(item.matchPrefix) }"
        >
          {{ t(item.key) }}
        </RouterLink>
        <a :href="SITE.webAppUrl" target="_blank" rel="noopener noreferrer" class="drawer-link">
          <span>{{ t('nav.webApp') }}</span>
          <ArrowUpRight class="h-4 w-4" />
        </a>
      </div>
    </div>
  </header>
</template>

<style scoped>
.site-header {
  position: sticky;
  top: 0;
  z-index: 40;
  background: var(--header-bg);
  backdrop-filter: blur(14px);
  -webkit-backdrop-filter: blur(14px);
  border-bottom: 1px solid var(--line);
}

.header-inner {
  height: 62px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
}

.brand-link {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  text-decoration: none;
  color: var(--ink);
}

.brand-logo {
  border-radius: 8px;
  display: block;
}

.brand-wordmark {
  font-family: var(--font-display);
  font-weight: 700;
  font-size: 16px;
  letter-spacing: -0.025em;
}

.desktop-nav {
  display: none;
  align-items: center;
  gap: 6px;
}

@media (min-width: 768px) {
  .desktop-nav {
    display: flex;
  }
}

.nav-link {
  padding: 7px 13px;
  border-radius: 999px;
  font-size: 14px;
  font-weight: 500;
  color: var(--ink-secondary);
  text-decoration: none;
  transition: color 160ms ease, background-color 160ms ease;
}

.nav-link:hover {
  color: var(--ink);
  background: var(--surface-hover);
}

.nav-link.is-active {
  color: var(--ink);
  background: var(--surface-active);
}

.header-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}

.web-link {
  display: none;
  align-items: center;
  gap: 4px;
  padding: 7px 12px;
  border-radius: 999px;
  font-size: 13px;
  font-weight: 500;
  color: var(--ink-secondary);
  border: 1px solid var(--line-strong);
  text-decoration: none;
  margin-right: 4px;
  transition: color 160ms ease, border-color 160ms ease, background-color 160ms ease;
}

.web-link:hover {
  color: var(--ink);
  background: var(--surface);
  border-color: var(--ink-muted);
}

@media (min-width: 768px) {
  .web-link {
    display: inline-flex;
  }
}

.icon-btn {
  width: 34px;
  height: 34px;
  border-radius: 999px;
  border: none;
  background: transparent;
  color: var(--ink-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  text-decoration: none;
  transition: color 160ms ease, background-color 160ms ease;
}

.icon-btn:hover {
  color: var(--ink);
  background: var(--surface-hover);
}

.locale-tag {
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.02em;
}

.mobile-toggle {
  display: inline-flex;
}

@media (min-width: 768px) {
  .mobile-toggle {
    display: none;
  }
}

.mobile-drawer {
  border-top: 1px solid var(--line);
  background: var(--surface);
  padding: 12px 0 18px;
}

@media (min-width: 768px) {
  .mobile-drawer {
    display: none;
  }
}

.drawer-stack {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.drawer-link {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 10px 12px;
  border-radius: var(--radius-sm);
  color: var(--ink-secondary);
  font-size: 15px;
  font-weight: 500;
  text-decoration: none;
}

.drawer-link.is-active,
.drawer-link:hover {
  color: var(--ink);
  background: var(--surface-hover);
}
</style>
