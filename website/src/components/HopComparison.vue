<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { Cloud, Laptop, Smartphone, Zap } from 'lucide-vue-next'

const { t } = useI18n()

const metrics = ['fileLimit', 'batch', 'cloud', 'endpoints'] as const
</script>

<template>
  <section class="compare-section section-rule">
    <div class="site-container">
      <div v-reveal class="compare-head">
        <h2 class="section-title">{{ t('compare.title') }}</h2>
      </div>

      <div v-reveal class="compare-grid">
        <!-- Legacy Cloud Detour -->
        <article class="compare-card is-muted">
          <div class="card-top">
            <h3 class="card-title">{{ t('compare.cloudTitle') }}</h3>
            <span class="card-tag is-slow">{{ t('compare.cloudTag') }}</span>
          </div>

          <div class="diagram-box">
            <div class="node-chip">
              <Laptop class="h-4 w-4" />
              <span>{{ t('compare.cloudFrom') }}</span>
            </div>

            <svg class="flow-svg" viewBox="0 0 110 32" aria-hidden="true">
              <line x1="4" y1="16" x2="106" y2="16" class="line-base" />
              <line x1="4" y1="16" x2="106" y2="16" class="line-slow svg-packet-slow" />
            </svg>

            <div class="node-chip is-cloud">
              <Cloud class="h-4 w-4" />
              <span>{{ t('compare.cloudMid') }}</span>
            </div>

            <svg class="flow-svg" viewBox="0 0 110 32" aria-hidden="true">
              <line x1="4" y1="16" x2="106" y2="16" class="line-base" />
              <line x1="4" y1="16" x2="106" y2="16" class="line-slow svg-packet-slow" />
            </svg>

            <div class="node-chip">
              <Smartphone class="h-4 w-4" />
              <span>{{ t('compare.cloudTo') }}</span>
            </div>
          </div>

          <p class="card-foot">{{ t('compare.cloudFoot') }}</p>
        </article>

        <!-- RuxHop Direct Hop -->
        <article class="compare-card is-direct">
          <div class="card-top">
            <h3 class="card-title">{{ t('compare.hopTitle') }}</h3>
            <span class="card-tag is-fast">
              <Zap class="h-3 w-3" />
              <span>{{ t('compare.hopTag') }}</span>
            </span>
          </div>

          <div class="diagram-box is-hop">
            <div class="node-chip is-strong">
              <Laptop class="h-4 w-4" />
              <span>{{ t('compare.hopFrom') }}</span>
            </div>

            <div class="hop-arc-wrap">
              <svg class="hop-svg" viewBox="0 0 240 58" aria-hidden="true">
                <path d="M 8 44 Q 120 -6 232 44" class="arc-base" />
                <path d="M 8 44 Q 120 -6 232 44" class="arc-fast svg-packet-fast" />
              </svg>
              <span class="hop-badge">{{ t('compare.hopBadge') }}</span>
            </div>

            <div class="node-chip is-strong">
              <Smartphone class="h-4 w-4" />
              <span>{{ t('compare.hopTo') }}</span>
            </div>
          </div>

          <p class="card-foot">{{ t('compare.hopFoot') }}</p>
        </article>
      </div>

      <!-- High-impact Technical Proof Band -->
      <div v-reveal class="metrics-band">
        <div v-for="key in metrics" :key="key" class="metric-cell">
          <div class="metric-value">{{ t(`compare.metrics.${key}.value`) }}</div>
          <div class="metric-label">{{ t(`compare.metrics.${key}.label`) }}</div>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.compare-section {
  padding: clamp(68px, 8vw, 112px) 0;
}

.compare-head {
  max-width: 660px;
}

.section-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: clamp(1.8rem, 3.2vw, 2.55rem);
  font-weight: 800;
  letter-spacing: -0.032em;
  line-height: 1.14;
  color: var(--ink);
}

.compare-grid {
  margin-top: 38px;
  display: grid;
  grid-template-columns: 1fr;
  gap: 18px;
}

@media (min-width: 900px) {
  .compare-grid {
    grid-template-columns: 1fr 1.12fr;
    gap: 22px;
  }
}

.compare-card {
  padding: clamp(22px, 3vw, 28px);
  border-radius: var(--radius-xl);
  background: var(--surface);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 22px;
}

.compare-card.is-direct {
  box-shadow: 0 0 0 1.5px var(--brand-line), var(--shadow-card);
  background: var(--surface-elevated);
}

.card-top {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.card-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 1.08rem;
  font-weight: 700;
  color: var(--ink);
}

.card-tag {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 4px 10px;
  border-radius: 999px;
  font-family: var(--font-mono);
  font-size: 11.5px;
  font-weight: 600;
}

.card-tag.is-slow {
  background: var(--surface-muted);
  color: var(--ink-muted);
}

.card-tag.is-fast {
  background: var(--brand-soft);
  color: var(--brand-text);
}

.diagram-box {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  padding: 18px 14px;
  border-radius: var(--radius-lg);
  background: var(--surface-muted);
  border: 1px solid var(--line);
}

.diagram-box.is-hop {
  background: var(--brand-soft);
  border-color: var(--brand-line);
}

.node-chip {
  display: inline-flex;
  flex-direction: column;
  align-items: center;
  gap: 5px;
  padding: 10px 11px;
  border-radius: var(--radius-md);
  background: var(--surface);
  border: 1px solid var(--line);
  color: var(--ink-secondary);
  font-size: 11.5px;
  font-weight: 500;
  text-align: center;
  min-width: 74px;
}

.node-chip.is-cloud {
  border-style: dashed;
  color: var(--ink-muted);
}

.node-chip.is-strong {
  background: var(--surface-elevated);
  border-color: var(--line-strong);
  color: var(--ink);
  font-weight: 600;
}

.flow-svg {
  flex: 1;
  min-width: 24px;
  height: 24px;
}

.line-base {
  stroke: var(--line-strong);
  stroke-width: 2;
}

.line-slow {
  stroke: var(--ink-muted);
  stroke-width: 2;
  stroke-linecap: round;
}

.hop-arc-wrap {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  min-width: 90px;
}

.hop-svg {
  width: 100%;
  max-width: 220px;
  height: 48px;
}

.arc-base {
  fill: none;
  stroke: var(--brand-line);
  stroke-width: 2.2;
}

.arc-fast {
  fill: none;
  stroke: var(--brand);
  stroke-width: 2.8;
  stroke-linecap: round;
}

.hop-badge {
  margin-top: -6px;
  padding: 3px 9px;
  border-radius: 999px;
  background: var(--surface-elevated);
  border: 1px solid var(--brand-line);
  font-family: var(--font-mono);
  font-size: 10.5px;
  font-weight: 600;
  color: var(--brand-text);
  white-space: nowrap;
}

.card-foot {
  margin: 0;
  font-size: 14px;
  line-height: 1.65;
  color: var(--ink-secondary);
}

/* Metrics Proof Strip */
.metrics-band {
  margin-top: 28px;
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  border-radius: var(--radius-xl);
  background: var(--surface);
  box-shadow: var(--shadow-card);
  overflow: hidden;
}

@media (min-width: 768px) {
  .metrics-band {
    grid-template-columns: repeat(4, 1fr);
  }
}

.metric-cell {
  padding: 24px 22px;
  border-right: 1px solid var(--line);
  border-bottom: 1px solid var(--line);
}

.metric-cell:nth-child(2n) {
  border-right: none;
}

@media (min-width: 768px) {
  .metric-cell {
    border-bottom: none;
    border-right: 1px solid var(--line);
  }

  .metric-cell:nth-child(2n) {
    border-right: 1px solid var(--line);
  }

  .metric-cell:last-child {
    border-right: none;
  }
}

.metric-value {
  font-family: var(--font-display);
  font-size: clamp(1.55rem, 2.6vw, 2.05rem);
  font-weight: 800;
  letter-spacing: -0.03em;
  font-variant-numeric: tabular-nums;
  color: var(--ink);
  line-height: 1.1;
}

.metric-label {
  margin-top: 6px;
  font-size: 13px;
  color: var(--ink-muted);
}
</style>
