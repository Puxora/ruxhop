<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowRight, Download, Github } from 'lucide-vue-next'
import { SITE } from '@/data/site'
import { usePlatform } from '@/composables/usePlatform'
import HeroPreview from '@/components/HeroPreview.vue'
import FeaturesShowcase from '@/components/FeaturesShowcase.vue'
import CliAgentShowcase from '@/components/CliAgentShowcase.vue'
import WorkflowModes from '@/components/WorkflowModes.vue'
import SecurityStrip from '@/components/SecurityStrip.vue'

const { t } = useI18n()
const { platformLabel } = usePlatform()

const downloadCtaLabel = computed(() =>
  platformLabel
    ? t('hero.downloadFor', { platform: platformLabel })
    : t('hero.downloadGeneric')
)
</script>

<template>
  <div>
    <section class="hero-section">
      <div class="site-container hero-grid">
        <div class="hero-copy animate-rise">
          <RouterLink to="/changelog" class="announcement-pill">
            <span class="pill-dot" />
            <span>{{ t('hero.announcement') }}</span>
            <ArrowRight class="h-3.5 w-3.5" />
          </RouterLink>

          <h1 class="hero-title">
            {{ t('hero.titleLead') }}<span class="hero-accent">{{ t('hero.titleAccent') }}</span>
          </h1>

          <p class="hero-subtitle animate-rise-delay-1">
            {{ t('hero.subtitle') }}
          </p>

          <div class="hero-actions animate-rise-delay-1">
            <RouterLink to="/download" class="btn-brand">
              <Download class="h-4 w-4" />
              <span>{{ downloadCtaLabel }}</span>
            </RouterLink>

            <RouterLink to="/docs/getting-started" class="btn-secondary">
              <span>{{ t('common.learnMore') }}</span>
            </RouterLink>
          </div>

          <p class="hero-platforms">{{ t('hero.platformsStrip') }}</p>
        </div>

        <HeroPreview />
      </div>
    </section>

    <FeaturesShowcase />
    <CliAgentShowcase />
    <WorkflowModes />
    <SecurityStrip />

    <section class="cta-section section-rule">
      <div class="site-container cta-inner">
        <div class="cta-copy">
          <h2 class="cta-title">{{ t('ctaBand.title') }}</h2>
          <p class="cta-body">{{ t('ctaBand.body') }}</p>
        </div>

        <div class="cta-actions">
          <RouterLink to="/download" class="btn-primary">
            <Download class="h-4 w-4" />
            <span>{{ t('ctaBand.primary') }}</span>
          </RouterLink>

          <a :href="SITE.repoUrl" target="_blank" rel="noopener noreferrer" class="btn-secondary">
            <Github class="h-4 w-4" />
            <span>{{ t('ctaBand.secondary') }}</span>
          </a>
        </div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.hero-section {
  padding: clamp(48px, 7vw, 92px) 0 clamp(64px, 8vw, 104px);
}

.hero-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 44px;
  align-items: center;
}

@media (min-width: 960px) {
  .hero-grid {
    grid-template-columns: 1.05fr 1fr;
    gap: 56px;
  }
}

.announcement-pill {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 6px 13px;
  border-radius: 999px;
  background: var(--surface);
  border: 1px solid var(--line-strong);
  font-size: 12.5px;
  font-weight: 500;
  color: var(--ink-secondary);
  text-decoration: none;
  transition: border-color 160ms ease, color 160ms ease;
}

.announcement-pill:hover {
  border-color: var(--brand-line);
  color: var(--ink);
}

.pill-dot {
  width: 7px;
  height: 7px;
  border-radius: 999px;
  background: var(--brand);
}

.hero-title {
  margin: 22px 0 0;
  font-family: var(--font-display);
  font-size: clamp(2.65rem, 6vw, 4.3rem);
  font-weight: 800;
  letter-spacing: -0.04em;
  line-height: 1.04;
  color: var(--ink);
}

.hero-accent {
  color: var(--brand);
}

.hero-subtitle {
  margin: 20px 0 0;
  max-width: 46ch;
  font-size: clamp(1rem, 1.4vw, 1.12rem);
  line-height: 1.68;
  color: var(--ink-secondary);
}

.hero-actions {
  margin-top: 28px;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
}

.hero-platforms {
  margin: 24px 0 0;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--ink-muted);
  letter-spacing: 0.02em;
}

.cta-section {
  padding: clamp(56px, 7vw, 88px) 0 0;
}

.cta-inner {
  display: flex;
  flex-direction: column;
  gap: 24px;
}

@media (min-width: 820px) {
  .cta-inner {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
}

.cta-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: clamp(1.6rem, 3vw, 2.2rem);
  font-weight: 700;
  letter-spacing: -0.03em;
  color: var(--ink);
}

.cta-body {
  margin: 8px 0 0;
  color: var(--ink-secondary);
}

.cta-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  flex-shrink: 0;
}
</style>
