<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  Activity,
  ArrowUpRight,
  Gauge,
  Globe,
  HardDrive,
  HeartHandshake,
  RefreshCw,
  Server,
  ShieldCheck,
} from 'lucide-vue-next'
import { SITE } from '@/data/site'
import { formatPoolBytes, usePublicPool, type PublicPoolNode } from '@/composables/usePublicPool'

type PoolFilter = 'all' | 'official' | 'community'

const { t, locale } = useI18n()
const { data, loading, failed, isDemo, refresh } = usePublicPool()
const activeFilter = ref<PoolFilter>('all')

const summary = computed(() => data.value?.summary)

const filteredNodes = computed(() => {
  const list = data.value?.nodes ?? []
  if (activeFilter.value === 'official') return list.filter((n) => n.official)
  if (activeFilter.value === 'community') return list.filter((n) => !n.official)
  return list
})

const filterOptions = computed<Array<{ key: PoolFilter; label: string; count: number }>>(() => [
  { key: 'all', label: t('poolPage.filters.all'), count: summary.value?.total_nodes ?? 0 },
  { key: 'official', label: t('poolPage.filters.official'), count: summary.value?.official_nodes ?? 0 },
  { key: 'community', label: t('poolPage.filters.community'), count: summary.value?.community_nodes ?? 0 },
])

const kpiCards = computed(() => [
  {
    key: 'nodes',
    label: t('poolPage.metrics.nodes'),
    value: summary.value ? `${summary.value.healthy_nodes} / ${summary.value.total_nodes}` : '—',
    tone: summary.value && summary.value.healthy_nodes > 0 ? 'is-success' : 'is-neutral',
  },
  {
    key: 'regions',
    label: t('poolPage.metrics.regions'),
    value: summary.value ? String(summary.value.regions.length) : '—',
    tone: 'is-neutral',
  },
  {
    key: 'bandwidth',
    label: t('poolPage.metrics.bandwidth'),
    value: summary.value ? `${summary.value.total_mbps} Mbps` : '—',
    tone: 'is-brand',
  },
  {
    key: 'traffic',
    label: t('poolPage.metrics.traffic'),
    value: summary.value ? formatPoolBytes(summary.value.total_used_bytes) : '—',
    tone: 'is-neutral',
  },
])

const formattedUpdatedAt = computed(() => {
  const ts = data.value?.updated_at
  if (!ts) return ''
  return new Date(ts * 1000).toLocaleTimeString(locale.value, {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  })
})

function nodeDisplayTitle(node: PublicPoolNode): string {
  if (node.label) return node.label
  const prefix = node.region ? node.region.toUpperCase() : t(node.official ? 'poolPage.officialTag' : 'poolPage.communityTag')
  return `${prefix} · ${node.key.slice(0, 4).toUpperCase()}`
}

function quotaPercent(node: PublicPoolNode): number {
  if (!node.quota_bytes || node.quota_bytes <= 0) return 0
  return Math.min(100, Math.round((node.used_bytes / node.quota_bytes) * 100))
}

const contributeGuideUrl = `${SITE.repoUrl}/blob/main/center/POOL.md`
</script>

<template>
  <div class="pool-public-page">
    <section class="pool-hero-section bg-grid-surface">
      <div class="pool-hero-ambient" aria-hidden="true" />
      <div class="site-container pool-hero-inner">
        <div class="pool-head-row">
          <div class="pool-head-copy">
            <h1 class="pool-title">{{ t('poolPage.title') }}</h1>
            <p class="pool-subtitle">{{ t('poolPage.subtitle') }}</p>
          </div>

          <div class="pool-head-status">
            <span
              v-if="summary"
              class="overall-pill"
              :class="`is-${summary.status}`"
            >
              <span class="overall-dot" />
              <span>{{ t(`poolPage.status.${summary.status}`) }}</span>
            </span>

            <span v-if="isDemo" class="preview-chip">{{ t('poolPage.demoNotice') }}</span>

            <button
              type="button"
              class="refresh-btn"
              :aria-label="t('poolPage.refresh')"
              :disabled="loading"
              @click="refresh(true)"
            >
              <RefreshCw class="h-3.5 w-3.5" :class="{ 'is-spinning': loading }" />
            </button>
          </div>
        </div>

        <div class="kpi-grid">
          <div v-for="card in kpiCards" :key="card.key" class="kpi-card">
            <span class="kpi-label">{{ card.label }}</span>
            <strong class="kpi-value" :class="card.tone">{{ card.value }}</strong>
          </div>
        </div>
      </div>
    </section>

    <section class="pool-list-section section-rule">
      <div class="site-container">
        <div class="list-toolbar">
          <div class="filter-bar" role="tablist">
            <button
              v-for="item in filterOptions"
              :key="item.key"
              type="button"
              class="filter-tab"
              :class="{ 'is-active': activeFilter === item.key }"
              :aria-pressed="activeFilter === item.key"
              @click="activeFilter = item.key"
            >
              <span>{{ item.label }}</span>
              <span class="filter-count">{{ item.count }}</span>
            </button>
          </div>

          <span v-if="formattedUpdatedAt" class="updated-meta">
            {{ t('poolPage.updatedAt', { time: formattedUpdatedAt }) }}
          </span>
        </div>

        <div v-if="failed" class="state-card">
          <Server class="state-ico" />
          <p class="state-text">{{ t('poolPage.unavailable') }}</p>
          <button type="button" class="btn-secondary" @click="refresh(true)">
            <RefreshCw class="h-3.5 w-3.5" />
            <span>{{ t('poolPage.retry') }}</span>
          </button>
        </div>

        <div v-else-if="!filteredNodes.length && !loading" class="state-card">
          <Server class="state-ico" />
          <p class="state-text">{{ t('poolPage.empty') }}</p>
        </div>

        <div v-else class="nodes-grid">
          <article v-for="node in filteredNodes" :key="node.key" class="public-node-card">
            <div class="card-head">
              <div class="card-title-group">
                <div class="card-badges">
                  <span class="type-pill" :class="node.official ? 'is-official' : 'is-community'">
                    {{ t(node.official ? 'poolPage.officialTag' : 'poolPage.communityTag') }}
                  </span>
                  <span v-if="node.region" class="region-pill">
                    <Globe class="h-3 w-3" />
                    <span>{{ node.region }}</span>
                  </span>
                </div>
                <h2 class="node-name">{{ nodeDisplayTitle(node) }}</h2>
              </div>

              <span class="node-state-pill" :class="`is-${node.state}`">
                <span class="node-state-dot" />
                <span>{{ t(`poolPage.nodeState.${node.state}`) }}</span>
              </span>
            </div>

            <div class="card-meters">
              <div class="meter-block">
                <div class="meter-row">
                  <span class="meter-label">
                    <Gauge class="h-3.5 w-3.5" />
                    <span>{{ t(`poolPage.load.${node.load}`) }}</span>
                  </span>
                  <span class="meter-val">{{ node.mbps }} Mbps</span>
                </div>
                <div class="bar-track">
                  <div
                    class="bar-fill"
                    :class="`is-load-${node.load}`"
                    :style="{ width: `${node.healthy ? Math.max(6, node.load_percent) : 0}%` }"
                  />
                </div>
              </div>

              <div class="meter-block">
                <div class="meter-row">
                  <span class="meter-label">
                    <HardDrive class="h-3.5 w-3.5" />
                    <span>{{ formatPoolBytes(node.used_bytes) }}</span>
                  </span>
                  <span class="meter-val">
                    {{
                      node.quota_bytes
                        ? t('poolPage.monthlyCap', { size: formatPoolBytes(node.quota_bytes) })
                        : t('poolPage.unlimited')
                    }}
                  </span>
                </div>
                <div class="bar-track">
                  <div
                    class="bar-fill is-brand"
                    :style="{ width: node.quota_bytes ? `${quotaPercent(node)}%` : '0%' }"
                  />
                </div>
              </div>
            </div>

            <div class="card-foot">
              <div class="contributor-slot">
                <HeartHandshake class="h-3.5 w-3.5 contributor-ico" />
                <a
                  v-if="node.contributor && node.contributor_url"
                  :href="node.contributor_url"
                  target="_blank"
                  rel="noopener noreferrer"
                  class="contributor-anchor"
                >
                  <span>{{ t('poolPage.contributedBy', { name: node.contributor }) }}</span>
                  <ArrowUpRight class="h-3.5 w-3.5" />
                </a>
                <span v-else class="contributor-plain">
                  {{
                    node.contributor
                      ? t('poolPage.contributedBy', { name: node.contributor })
                      : t(node.official ? 'poolPage.officialMaintainer' : 'poolPage.anonymousContributor')
                  }}
                </span>
              </div>

              <span class="privacy-tag">
                <Activity class="h-3 w-3" />
                <span>E2EE</span>
              </span>
            </div>
          </article>
        </div>

        <!-- Contribute CTA Banner -->
        <div class="contribute-banner">
          <div class="contribute-glow" aria-hidden="true" />
          <div class="contribute-copy">
            <h2 class="contribute-title">{{ t('poolPage.contribute.title') }}</h2>
            <p class="contribute-body">{{ t('poolPage.contribute.body') }}</p>
          </div>
          <div class="contribute-actions">
            <a :href="contributeGuideUrl" target="_blank" rel="noopener noreferrer" class="btn-brand">
              <span>{{ t('poolPage.contribute.primary') }}</span>
              <ArrowUpRight class="h-4 w-4" />
            </a>
            <RouterLink to="/docs/security" class="contribute-ghost">
              <ShieldCheck class="h-4 w-4" />
              <span>{{ t('poolPage.contribute.secondary') }}</span>
            </RouterLink>
          </div>
        </div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.pool-hero-section {
  position: relative;
  padding: clamp(36px, 5vw, 60px) 0 clamp(32px, 4.5vw, 52px);
  overflow: hidden;
}

.pool-hero-ambient {
  position: absolute;
  inset: 0;
  background: var(--ambient-glow);
  pointer-events: none;
}

.pool-hero-inner {
  position: relative;
  z-index: 1;
}

.pool-head-row {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 20px;
  flex-wrap: wrap;
}

.pool-head-copy {
  max-width: 680px;
}

.pool-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: clamp(2rem, 4vw, 3rem);
  font-weight: 800;
  letter-spacing: -0.036em;
  line-height: 1.08;
  color: var(--ink);
}

.pool-subtitle {
  margin: 12px 0 0;
  font-size: 15px;
  line-height: 1.65;
  color: var(--ink-secondary);
}

.pool-head-status {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.overall-pill {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  height: 34px;
  padding: 0 14px;
  border-radius: 999px;
  font-size: 13px;
  font-weight: 600;
  border: 1px solid var(--line);
  background: var(--surface-elevated);
  color: var(--ink);
}

.overall-dot {
  width: 8px;
  height: 8px;
  border-radius: 999px;
  background: currentColor;
}

.overall-pill.is-operational {
  background: var(--success-soft);
  border-color: transparent;
  color: var(--success);
}

.overall-pill.is-degraded {
  background: var(--warning-soft);
  border-color: transparent;
  color: var(--warning);
}

.overall-pill.is-offline {
  background: var(--brand-soft);
  border-color: transparent;
  color: var(--brand-text);
}

.preview-chip {
  padding: 4px 10px;
  border-radius: 999px;
  background: var(--brand-soft);
  color: var(--brand-text);
  font-size: 12px;
  font-weight: 600;
}

.refresh-btn {
  width: 34px;
  height: 34px;
  border-radius: 999px;
  border: 1px solid var(--line-strong);
  background: var(--surface-elevated);
  color: var(--ink-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  transition: color 150ms ease, border-color 150ms ease, background-color 150ms ease;
}

.refresh-btn:hover:not(:disabled) {
  color: var(--ink);
  border-color: var(--ink-muted);
}

/* KPI Grid */
.kpi-grid {
  margin-top: 28px;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 14px;
}

@media (min-width: 768px) {
  .kpi-grid {
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }
}

.kpi-card {
  padding: 18px 20px;
  border-radius: var(--radius-lg);
  background: var(--surface-elevated);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.kpi-label {
  font-size: 12.5px;
  font-weight: 550;
  color: var(--ink-muted);
}

.kpi-value {
  font-family: var(--font-display);
  font-size: clamp(1.5rem, 2.4vw, 1.95rem);
  font-weight: 800;
  letter-spacing: -0.03em;
  font-variant-numeric: tabular-nums;
  line-height: 1.1;
  color: var(--ink);
}

.kpi-value.is-success {
  color: var(--success);
}

.kpi-value.is-brand {
  color: var(--brand-text);
}

/* List Section */
.pool-list-section {
  padding: clamp(32px, 4.5vw, 52px) 0 clamp(64px, 8vw, 96px);
}

.list-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  flex-wrap: wrap;
}

.filter-bar {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.filter-tab {
  height: 34px;
  padding: 0 14px;
  border-radius: 999px;
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink-secondary);
  font: inherit;
  font-size: 13px;
  font-weight: 560;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  cursor: pointer;
  transition: background-color 140ms ease, color 140ms ease, border-color 140ms ease;
}

.filter-tab:hover {
  color: var(--ink);
  border-color: var(--line-strong);
}

.filter-tab.is-active {
  background: var(--cta-bg);
  border-color: transparent;
  color: var(--cta-fg);
}

.filter-count {
  font-family: var(--font-mono);
  font-size: 11px;
  opacity: 0.78;
}

.updated-meta {
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--ink-muted);
}

.state-card {
  margin-top: 24px;
  padding: 56px 24px;
  border-radius: var(--radius-xl);
  background: var(--surface);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
  text-align: center;
}

.state-ico {
  width: 28px;
  height: 28px;
  color: var(--ink-muted);
}

.state-text {
  margin: 0;
  color: var(--ink-secondary);
  font-size: 14.5px;
}

/* Node Cards */
.nodes-grid {
  margin-top: 22px;
  display: grid;
  grid-template-columns: 1fr;
  gap: 16px;
}

@media (min-width: 820px) {
  .nodes-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

.public-node-card {
  padding: 22px 24px;
  border-radius: var(--radius-xl);
  background: var(--surface-elevated);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 18px;
  transition: box-shadow 200ms ease, transform 200ms var(--ease-out-expo);
}

.public-node-card:hover {
  box-shadow: var(--shadow-card-hover);
  transform: translateY(-1px);
}

.card-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.card-title-group {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.card-badges {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.type-pill,
.region-pill {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 9px;
  border-radius: 999px;
  font-size: 11.5px;
  font-weight: 600;
}

.type-pill.is-official {
  background: var(--brand-soft);
  color: var(--brand-text);
}

.type-pill.is-community,
.region-pill {
  background: var(--surface-muted);
  color: var(--ink-secondary);
}

.region-pill {
  font-family: var(--font-mono);
}

.node-name {
  margin: 0;
  font-family: var(--font-display);
  font-size: 1.18rem;
  font-weight: 750;
  letter-spacing: -0.02em;
  color: var(--ink);
}

.node-state-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 4px 10px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 600;
  background: var(--surface-muted);
  color: var(--ink-muted);
  flex-shrink: 0;
}

.node-state-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: currentColor;
}

.node-state-pill.is-online {
  background: var(--success-soft);
  color: var(--success);
}

.node-state-pill.is-draining,
.node-state-pill.is-maintenance,
.node-state-pill.is-quota_full {
  background: var(--warning-soft);
  color: var(--warning);
}

.card-meters {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}

@media (max-width: 520px) {
  .card-meters {
    grid-template-columns: 1fr;
  }
}

.meter-block {
  display: flex;
  flex-direction: column;
  gap: 7px;
}

.meter-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 12.5px;
  font-variant-numeric: tabular-nums;
}

.meter-label {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-weight: 600;
  color: var(--ink);
}

.meter-val {
  font-family: var(--font-mono);
  font-size: 11.5px;
  color: var(--ink-muted);
}

.bar-track {
  height: 5px;
  border-radius: 999px;
  background: var(--surface-muted);
  overflow: hidden;
}

.bar-fill {
  height: 100%;
  border-radius: 999px;
  transition: width 260ms var(--ease-out-expo);
}

.bar-fill.is-load-low {
  background: var(--success);
}

.bar-fill.is-load-medium {
  background: var(--warning);
}

.bar-fill.is-load-high,
.bar-fill.is-brand {
  background: var(--brand);
}

.card-foot {
  padding-top: 14px;
  border-top: 1px solid var(--line);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.contributor-slot {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  min-width: 0;
}

.contributor-ico {
  color: var(--brand);
  flex-shrink: 0;
}

.contributor-anchor {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  color: var(--ink);
  font-weight: 600;
  text-decoration: none;
}

.contributor-anchor:hover {
  color: var(--brand-text);
}

.contributor-plain {
  color: var(--ink-secondary);
  font-weight: 540;
}

.privacy-tag {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--surface-muted);
  color: var(--ink-muted);
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 600;
}

/* Contribute CTA */
.contribute-banner {
  position: relative;
  overflow: hidden;
  margin-top: 40px;
  padding: clamp(28px, 4.5vw, 44px);
  border-radius: 24px;
  background: var(--contrast-bg);
  border: 1px solid var(--contrast-line-strong);
  display: flex;
  flex-direction: column;
  gap: 24px;
}

@media (min-width: 860px) {
  .contribute-banner {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }
}

.contribute-glow {
  position: absolute;
  top: -70px;
  right: -50px;
  width: 300px;
  height: 300px;
  border-radius: 999px;
  background: radial-gradient(circle, rgba(255, 117, 68, 0.22) 0%, transparent 70%);
  pointer-events: none;
}

.contribute-copy {
  position: relative;
  z-index: 1;
  max-width: 580px;
}

.contribute-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: clamp(1.45rem, 2.6vw, 1.95rem);
  font-weight: 800;
  letter-spacing: -0.03em;
  color: var(--contrast-ink);
}

.contribute-body {
  margin: 10px 0 0;
  font-size: 14.5px;
  line-height: 1.65;
  color: var(--contrast-secondary);
}

.contribute-actions {
  position: relative;
  z-index: 1;
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  flex-shrink: 0;
}

.contribute-ghost {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 12px 18px;
  border-radius: 999px;
  background: var(--contrast-surface);
  border: 1px solid var(--contrast-line-strong);
  color: var(--contrast-ink);
  font-size: 14px;
  font-weight: 500;
  text-decoration: none;
  transition: background-color 160ms ease, transform 200ms var(--ease-out-expo);
}

.contribute-ghost:hover {
  background: var(--contrast-elevated);
  transform: translateY(-1px);
}

.is-spinning {
  animation: poolSpin 0.9s linear infinite;
}

@keyframes poolSpin {
  to {
    transform: rotate(360deg);
  }
}
</style>
