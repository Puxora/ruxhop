<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { Download, Github } from 'lucide-vue-next'
import { SITE } from '@/data/site'
import { usePlatform } from '@/composables/usePlatform'
import HeroParticles from '@/components/HeroParticles.vue'
import HeroStage from '@/components/HeroStage.vue'
import HopComparison from '@/components/HopComparison.vue'
import BentoGrid from '@/components/BentoGrid.vue'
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
    <!-- Centered Grand Hero Stage -->
    <section class="hero-stage-section bg-grid-surface">
      <div class="hero-ambient" aria-hidden="true" />
      <HeroParticles />
      <div class="site-container hero-inner">
        <div class="hero-center animate-rise">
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
              <span>{{ t('hero.secondaryDocs') }}</span>
            </RouterLink>
          </div>
        </div>

        <HeroStage />
      </div>
    </section>

    <HopComparison />
    <BentoGrid />
    <CliAgentShowcase />
    <WorkflowModes />
    <SecurityStrip />

    <!-- High-Contrast Final CTA Card -->
    <section class="cta-section">
      <div class="site-container">
        <div v-reveal class="cta-banner">
          <div class="cta-glow" aria-hidden="true" />
          <div class="cta-copy">
            <h2 class="cta-title">{{ t('ctaBand.title') }}</h2>
            <p class="cta-body">{{ t('ctaBand.body') }}</p>
          </div>

          <div class="cta-actions">
            <RouterLink to="/download" class="btn-brand">
              <Download class="h-4 w-4" />
              <span>{{ t('ctaBand.primary') }}</span>
            </RouterLink>

            <a :href="SITE.repoUrl" target="_blank" rel="noopener noreferrer" class="cta-ghost">
              <Github class="h-4 w-4" />
              <span>{{ t('ctaBand.secondary') }}</span>
            </a>
          </div>
        </div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.hero-stage-section {
  position: relative;
  min-height: calc(100svh - 58px);
  display: flex;
  flex-direction: column;
  justify-content: center;
  padding: clamp(18px, 2.8vh, 36px) 0 clamp(24px, 3.6vh, 44px);
  overflow: hidden;
}

.hero-ambient {
  position: absolute;
  inset: 0;
  background: var(--ambient-glow);
  pointer-events: none;
}

.hero-inner {
  position: relative;
  z-index: 1;
}

.hero-center {
  max-width: 880px;
  margin-inline: auto;
  text-align: center;
  display: flex;
  flex-direction: column;
  align-items: center;
}

.hero-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: clamp(2.65rem, 5.4vw, 4.5rem);
  font-weight: 800;
  letter-spacing: -0.045em;
  line-height: 1.03;
  color: var(--ink);
}

.hero-accent {
  color: var(--brand);
}

.hero-subtitle {
  margin: 12px 0 0;
  max-width: 100%;
  text-wrap: balance;
  font-size: clamp(0.95rem, 1.25vw, 1.06rem);
  line-height: 1.55;
  color: var(--ink-secondary);
}

.hero-actions {
  margin-top: 20px;
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  align-items: center;
  gap: 12px;
}

/* Dark Contrast CTA Banner */
.cta-section {
  padding-top: 16px;
}

.cta-banner {
  position: relative;
  overflow: hidden;
  padding: clamp(34px, 5vw, 56px);
  border-radius: 26px;
  background: var(--contrast-bg);
  border: 1px solid var(--contrast-line-strong);
  display: flex;
  flex-direction: column;
  gap: 28px;
}

@media (min-width: 860px) {
  .cta-banner {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
}

.cta-glow {
  position: absolute;
  top: -80px;
  right: -60px;
  width: 340px;
  height: 340px;
  border-radius: 999px;
  background: radial-gradient(circle, rgba(255, 117, 68, 0.24) 0%, transparent 70%);
  pointer-events: none;
}

.cta-copy {
  position: relative;
  z-index: 1;
  max-width: 560px;
}

.cta-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: clamp(1.7rem, 3.2vw, 2.35rem);
  font-weight: 800;
  letter-spacing: -0.03em;
  line-height: 1.14;
  color: var(--contrast-ink);
}

.cta-body {
  margin: 10px 0 0;
  color: var(--contrast-secondary);
}

.cta-actions {
  position: relative;
  z-index: 1;
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  flex-shrink: 0;
}

.cta-ghost {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 12px 20px;
  border-radius: 999px;
  background: var(--contrast-surface);
  border: 1px solid var(--contrast-line-strong);
  color: var(--contrast-ink);
  font-size: 14px;
  font-weight: 500;
  text-decoration: none;
  transition: background-color 160ms ease, transform 200ms var(--ease-out-expo);
}

.cta-ghost:hover {
  background: var(--contrast-elevated);
  transform: translateY(-1px);
}
</style>
