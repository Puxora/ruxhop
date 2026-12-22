<script setup lang="ts">
import { useI18n } from 'vue-i18n'

const { t } = useI18n()

const routeMetrics = [
  { key: 'lan', labelKey: 'preview.routes.lan', rttKey: 'features.route.statLan', tone: 'lan' },
  { key: 'p2p', labelKey: 'preview.routes.p2p', rttKey: 'features.route.statP2p', tone: 'p2p' },
  { key: 'relay', labelKey: 'preview.routes.relay', rttKey: 'features.route.statRelay', tone: 'relay' },
]

const secondaryFeatures = [
  { id: 'platforms', index: '02', titleKey: 'features.platforms.title', bodyKey: 'features.platforms.body' },
  { id: 'integrity', index: '03', titleKey: 'features.integrity.title', bodyKey: 'features.integrity.body' },
  { id: 'encryption', index: '04', titleKey: 'features.encryption.title', bodyKey: 'features.encryption.body' },
]
</script>

<template>
  <section class="features-section section-rule">
    <div class="site-container">
      <div class="section-head">
        <span class="eyebrow">{{ t('features.eyebrow') }}</span>
        <h2 class="section-title">{{ t('features.title') }}</h2>
      </div>

      <div class="lead-feature">
        <div class="lead-copy">
          <span class="feature-index">01</span>
          <h3 class="lead-title">{{ t('features.route.title') }}</h3>
          <p class="lead-body">{{ t('features.route.body') }}</p>
        </div>

        <div class="route-strip">
          <div v-for="item in routeMetrics" :key="item.key" class="route-metric">
            <span class="metric-dot" :class="`is-${item.tone}`" />
            <span class="metric-name">{{ t(item.labelKey) }}</span>
            <span class="metric-rtt">{{ t(item.rttKey) }}</span>
          </div>
        </div>
      </div>

      <div class="tri-grid">
        <article v-for="feat in secondaryFeatures" :key="feat.id" class="tri-item">
          <span class="feature-index">{{ feat.index }}</span>
          <h3 class="tri-title">{{ t(feat.titleKey) }}</h3>
          <p class="tri-body">{{ t(feat.bodyKey) }}</p>
        </article>
      </div>
    </div>
  </section>
</template>

<style scoped>
.features-section {
  padding: clamp(64px, 8vw, 108px) 0;
}

.section-head {
  max-width: 640px;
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

.section-title {
  margin: 12px 0 0;
  font-family: var(--font-display);
  font-size: clamp(1.75rem, 3.2vw, 2.5rem);
  font-weight: 700;
  letter-spacing: -0.03em;
  line-height: 1.15;
  color: var(--ink);
}

.lead-feature {
  margin-top: 44px;
  padding: clamp(24px, 4vw, 38px);
  border-radius: var(--radius-xl);
  background: var(--surface);
  box-shadow: var(--shadow-card);
  display: grid;
  grid-template-columns: 1fr;
  gap: 28px;
  align-items: center;
}

@media (min-width: 860px) {
  .lead-feature {
    grid-template-columns: 1.25fr 1fr;
    gap: 44px;
  }
}

.feature-index {
  display: inline-block;
  font-family: var(--font-mono);
  font-size: 12px;
  font-weight: 600;
  color: var(--ink-muted);
  margin-bottom: 10px;
}

.lead-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 1.35rem;
  font-weight: 700;
  letter-spacing: -0.02em;
  color: var(--ink);
}

.lead-body {
  margin: 10px 0 0;
  color: var(--ink-secondary);
  line-height: 1.68;
}

.route-strip {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.route-metric {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 13px 16px;
  border-radius: var(--radius-md);
  background: var(--surface-muted);
  border: 1px solid var(--line);
}

.metric-dot {
  width: 8px;
  height: 8px;
  border-radius: 999px;
  flex-shrink: 0;
}

.metric-dot.is-lan {
  background: var(--success);
}

.metric-dot.is-p2p {
  background: var(--info);
}

.metric-dot.is-relay {
  background: var(--warning);
}

.metric-name {
  flex: 1;
  font-size: 14px;
  font-weight: 500;
  color: var(--ink);
}

.metric-rtt {
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  color: var(--ink-secondary);
}

.tri-grid {
  margin-top: 40px;
  display: grid;
  grid-template-columns: 1fr;
  gap: 32px;
}

@media (min-width: 768px) {
  .tri-grid {
    grid-template-columns: repeat(3, 1fr);
    gap: 36px;
  }
}

.tri-item {
  padding-top: 22px;
  border-top: 1px solid var(--line);
}

.tri-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 1.12rem;
  font-weight: 700;
  letter-spacing: -0.015em;
  color: var(--ink);
}

.tri-body {
  margin: 10px 0 0;
  font-size: 14.5px;
  line-height: 1.68;
  color: var(--ink-secondary);
}
</style>
