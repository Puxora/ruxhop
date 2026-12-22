<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowRight,
  ArrowUpRight,
  Download,
  Globe,
  Laptop,
  Monitor,
  Server,
  Smartphone,
  Terminal,
} from 'lucide-vue-next'
import { SITE } from '@/data/site'
import {
  LINUX_INSTALL_SNIPPET,
  PLATFORM_DOWNLOADS,
  SHA256_VERIFY_SNIPPET,
  type PlatformDownloadItem,
} from '@/data/releases'
import { usePlatform } from '@/composables/usePlatform'
import CommandSnippet from '@/components/CommandSnippet.vue'

const { t } = useI18n()
const { platform, platformLabel } = usePlatform()

const recommendedItem = computed<PlatformDownloadItem | null>(() => {
  if (platform.value === 'unknown') return null
  return PLATFORM_DOWNLOADS.find((item) => item.id === platform.value) ?? null
})
</script>

<template>
  <div class="download-page">
    <section class="download-hero">
      <div class="site-container">
        <span class="eyebrow">{{ t('download.eyebrow') }}</span>
        <h1 class="page-title">{{ t('download.title') }}</h1>
        <p class="page-subtitle">{{ t('download.subtitle', { version: SITE.version }) }}</p>

        <div v-if="recommendedItem" class="recommend-banner animate-rise">
          <div class="recommend-meta">
            <span class="recommend-badge">{{ t('download.recommended') }}</span>
            <span class="recommend-os">{{ t('download.detectedOs', { platform: platformLabel }) }}</span>
            <h2 class="recommend-title">{{ t(recommendedItem.nameKey) }}</h2>
            <p class="recommend-desc">{{ t(recommendedItem.summaryKey) }}</p>
          </div>

          <div class="recommend-actions">
            <a
              v-if="recommendedItem.external && recommendedItem.href"
              :href="recommendedItem.href"
              target="_blank"
              rel="noopener noreferrer"
              class="btn-brand"
            >
              <Download class="h-4 w-4" />
              <span>{{ t(recommendedItem.actionKey) }}</span>
            </a>
            <RouterLink v-else-if="recommendedItem.to" :to="recommendedItem.to" class="btn-brand">
              <span>{{ t(recommendedItem.actionKey) }}</span>
              <ArrowRight class="h-4 w-4" />
            </RouterLink>

            <a :href="SITE.releasesUrl" target="_blank" rel="noopener noreferrer" class="btn-secondary">
              <span>{{ t('download.viewAllReleases') }}</span>
              <ArrowUpRight class="h-4 w-4" />
            </a>
          </div>
        </div>
      </div>
    </section>

    <section class="platforms-section section-rule">
      <div class="site-container">
        <div class="platforms-grid">
          <article
            v-for="item in PLATFORM_DOWNLOADS"
            :key="item.id"
            class="platform-card"
            :class="{ 'is-highlighted': recommendedItem?.id === item.id }"
          >
            <div class="platform-top">
              <span class="platform-icon">
                <Monitor v-if="item.id === 'windows'" class="h-4 w-4" />
                <Laptop v-else-if="item.id === 'macos'" class="h-4 w-4" />
                <Terminal v-else-if="item.id === 'linux'" class="h-4 w-4" />
                <Smartphone v-else-if="item.id === 'ios' || item.id === 'android'" class="h-4 w-4" />
                <Globe v-else-if="item.id === 'web'" class="h-4 w-4" />
                <Server v-else class="h-4 w-4" />
              </span>
              <span class="platform-status">{{ t(item.statusKey) }}</span>
            </div>

            <h3 class="platform-name">{{ t(item.nameKey) }}</h3>
            <p class="platform-arch">{{ t(item.archKey) }}</p>
            <p class="platform-summary">{{ t(item.summaryKey) }}</p>

            <div class="platform-foot">
              <span class="platform-req">{{ t(item.requirementKey) }}</span>

              <a
                v-if="item.external && item.href"
                :href="item.href"
                target="_blank"
                rel="noopener noreferrer"
                class="platform-link"
              >
                <span>{{ t(item.actionKey) }}</span>
                <ArrowUpRight class="h-4 w-4" />
              </a>
              <RouterLink v-else-if="item.to" :to="item.to" class="platform-link">
                <span>{{ t(item.actionKey) }}</span>
                <ArrowRight class="h-4 w-4" />
              </RouterLink>
            </div>
          </article>
        </div>
      </div>
    </section>

    <section class="verify-section section-rule">
      <div class="site-container verify-grid">
        <div>
          <h2 class="verify-title">{{ t('download.linuxQuickTitle') }}</h2>
          <div class="snippet-wrap">
            <CommandSnippet label="linux-cli" :code="LINUX_INSTALL_SNIPPET" />
          </div>
        </div>

        <div>
          <h2 class="verify-title">{{ t('download.verifyTitle') }}</h2>
          <p class="verify-body">{{ t('download.verifyBody') }}</p>
          <div class="snippet-wrap">
            <CommandSnippet label="sha256" :code="SHA256_VERIFY_SNIPPET" />
          </div>
        </div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.download-hero {
  padding: clamp(48px, 7vw, 84px) 0 48px;
}

.eyebrow {
  display: inline-block;
  font-family: var(--font-mono);
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--brand-text);
}

.page-title {
  margin: 12px 0 0;
  font-family: var(--font-display);
  font-size: clamp(2.1rem, 4.5vw, 3.2rem);
  font-weight: 800;
  letter-spacing: -0.035em;
  line-height: 1.08;
  color: var(--ink);
}

.page-subtitle {
  margin: 14px 0 0;
  max-width: 56ch;
  color: var(--ink-secondary);
  font-size: 16px;
}

.recommend-banner {
  margin-top: 32px;
  padding: clamp(22px, 3.5vw, 34px);
  border-radius: var(--radius-xl);
  background: var(--surface);
  border: 1px solid var(--brand-line);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 24px;
}

@media (min-width: 820px) {
  .recommend-banner {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
}

.recommend-badge {
  display: inline-block;
  padding: 3px 10px;
  border-radius: 999px;
  background: var(--brand-soft);
  color: var(--brand-text);
  font-size: 12px;
  font-weight: 600;
  margin-right: 10px;
}

.recommend-os {
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--ink-muted);
}

.recommend-title {
  margin: 10px 0 0;
  font-family: var(--font-display);
  font-size: 1.4rem;
  font-weight: 700;
  color: var(--ink);
}

.recommend-desc {
  margin: 6px 0 0;
  max-width: 52ch;
  color: var(--ink-secondary);
}

.recommend-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  flex-shrink: 0;
}

.platforms-section {
  padding: 52px 0;
}

.platforms-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 18px;
}

@media (min-width: 720px) {
  .platforms-grid {
    grid-template-columns: repeat(2, 1fr);
  }
}

@media (min-width: 1040px) {
  .platforms-grid {
    grid-template-columns: repeat(3, 1fr);
  }
}

.platform-card {
  display: flex;
  flex-direction: column;
  padding: 22px;
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-card);
  transition: transform 200ms var(--ease-out-expo), box-shadow 200ms ease;
}

.platform-card:hover {
  transform: translateY(-2px);
}

.platform-card.is-highlighted {
  box-shadow: 0 0 0 1.5px var(--brand-line), var(--shadow-xs);
}

.platform-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.platform-icon {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: var(--surface-muted);
  color: var(--ink);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.platform-status {
  font-family: var(--font-mono);
  font-size: 11.5px;
  font-weight: 600;
  padding: 3px 9px;
  border-radius: 999px;
  background: var(--surface-muted);
  color: var(--ink-secondary);
}

.platform-name {
  margin: 16px 0 0;
  font-family: var(--font-display);
  font-size: 1.12rem;
  font-weight: 700;
  color: var(--ink);
}

.platform-arch {
  margin: 4px 0 0;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--ink-muted);
}

.platform-summary {
  margin: 12px 0 0;
  font-size: 14px;
  line-height: 1.65;
  color: var(--ink-secondary);
  flex: 1;
}

.platform-foot {
  margin-top: 20px;
  padding-top: 14px;
  border-top: 1px solid var(--line);
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.platform-req {
  font-size: 12.5px;
  color: var(--ink-muted);
}

.platform-link {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 14px;
  font-weight: 600;
  color: var(--brand-text);
  text-decoration: none;
}

.platform-link:hover {
  text-decoration: underline;
  text-underline-offset: 4px;
}

.verify-section {
  padding: 52px 0 0;
}

.verify-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 32px;
}

@media (min-width: 860px) {
  .verify-grid {
    grid-template-columns: 1fr 1fr;
    gap: 40px;
  }
}

.verify-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 1.18rem;
  font-weight: 700;
  color: var(--ink);
}

.verify-body {
  margin: 8px 0 0;
  font-size: 14px;
  color: var(--ink-secondary);
}

.snippet-wrap {
  margin-top: 14px;
}
</style>
