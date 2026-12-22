<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { ArrowRight } from 'lucide-vue-next'

const { t } = useI18n()

const pillars = [
  { id: 'keys', titleKey: 'security.items.keys.title', bodyKey: 'security.items.keys.body' },
  { id: 'quic', titleKey: 'security.items.quic.title', bodyKey: 'security.items.quic.body' },
  { id: 'localOnly', titleKey: 'security.items.localOnly.title', bodyKey: 'security.items.localOnly.body' },
  { id: 'openSource', titleKey: 'security.items.openSource.title', bodyKey: 'security.items.openSource.body' },
]
</script>

<template>
  <section class="security-section section-rule">
    <div class="site-container">
      <div class="security-head">
        <div>
          <span class="eyebrow">{{ t('security.eyebrow') }}</span>
          <h2 class="section-title">{{ t('security.title') }}</h2>
        </div>

        <RouterLink to="/docs/security" class="read-link">
          <span>{{ t('security.readMore') }}</span>
          <ArrowRight class="h-4 w-4" />
        </RouterLink>
      </div>

      <div class="pillars-grid">
        <div v-for="item in pillars" :key="item.id" class="pillar-item">
          <h3 class="pillar-title">{{ t(item.titleKey) }}</h3>
          <p class="pillar-body">{{ t(item.bodyKey) }}</p>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.security-section {
  padding: clamp(64px, 8vw, 108px) 0;
}

.security-head {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

@media (min-width: 768px) {
  .security-head {
    flex-direction: row;
    align-items: flex-end;
    justify-content: space-between;
  }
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
  font-size: clamp(1.7rem, 3vw, 2.35rem);
  font-weight: 700;
  letter-spacing: -0.03em;
  line-height: 1.16;
  color: var(--ink);
}

.read-link {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 14px;
  font-weight: 600;
  color: var(--brand-text);
  text-decoration: none;
  white-space: nowrap;
}

.read-link:hover {
  text-decoration: underline;
  text-underline-offset: 4px;
}

.pillars-grid {
  margin-top: 40px;
  display: grid;
  grid-template-columns: 1fr;
  gap: 28px 44px;
}

@media (min-width: 768px) {
  .pillars-grid {
    grid-template-columns: repeat(2, 1fr);
  }
}

.pillar-item {
  padding-top: 20px;
  border-top: 1px solid var(--line);
}

.pillar-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 1.06rem;
  font-weight: 700;
  color: var(--ink);
}

.pillar-body {
  margin: 8px 0 0;
  font-size: 14.5px;
  line-height: 1.68;
  color: var(--ink-secondary);
}
</style>
