<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { ArrowUpRight } from 'lucide-vue-next'
import { CHANGELOG_RELEASES } from '@/data/changelog'

const { t, tm } = useI18n()

function getEntryItems(id: string): string[] {
  return (tm(`changelog.entries.${id}.items`) as string[]) || []
}
</script>

<template>
  <div class="site-container changelog-page">
    <header class="page-head">
      <h1 class="page-title">{{ t('nav.changelog') }}</h1>
    </header>

    <div class="timeline-stack">
      <article
        v-for="(release, idx) in CHANGELOG_RELEASES"
        :key="release.id"
        class="release-row"
      >
        <div class="release-meta">
          <div class="meta-sticky">
            <div class="version-line">
              <span class="timeline-dot" :class="{ 'is-latest': idx === 0 }" />
              <span class="version-badge">{{ release.version }}</span>
            </div>
            <time class="release-date">{{ t(`changelog.entries.${release.id}.date`) }}</time>
          </div>
        </div>

        <div class="release-card">
          <h2 class="release-title">{{ t(`changelog.entries.${release.id}.title`) }}</h2>
          <p class="release-summary">{{ t(`changelog.entries.${release.id}.summary`) }}</p>

          <ul class="bullet-list">
            <li v-for="bullet in release.bullets" :key="bullet.index" class="bullet-item">
              <span class="kind-badge" :class="`is-${bullet.kind}`">
                {{ t(`changelog.types.${bullet.kind}`) }}
              </span>
              <span class="bullet-text">{{ getEntryItems(release.id)[bullet.index] }}</span>
            </li>
          </ul>

          <a
            :href="release.releaseUrl"
            target="_blank"
            rel="noopener noreferrer"
            class="release-link"
          >
            <span>{{ t('changelog.viewRelease') }}</span>
            <ArrowUpRight class="h-4 w-4" />
          </a>
        </div>
      </article>
    </div>
  </div>
</template>

<style scoped>
.changelog-page {
  padding-top: clamp(36px, 5vw, 56px);
}

.page-head {
  padding-bottom: 28px;
  border-bottom: 1px solid var(--line);
}

.page-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: clamp(1.85rem, 3.2vw, 2.45rem);
  font-weight: 800;
  letter-spacing: -0.032em;
  line-height: 1.1;
  color: var(--ink);
}

.timeline-stack {
  margin-top: 36px;
  display: flex;
  flex-direction: column;
  gap: 28px;
}

.release-row {
  display: grid;
  grid-template-columns: 1fr;
  gap: 16px;
}

@media (min-width: 820px) {
  .release-row {
    grid-template-columns: 196px minmax(0, 1fr);
    gap: 40px;
  }
}

.meta-sticky {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

@media (min-width: 820px) {
  .meta-sticky {
    position: sticky;
    top: 88px;
    padding-top: 6px;
  }
}

.version-line {
  display: inline-flex;
  align-items: center;
  gap: 9px;
}

.timeline-dot {
  width: 9px;
  height: 9px;
  border-radius: 999px;
  background: var(--line-strong);
}

.timeline-dot.is-latest {
  background: var(--brand);
  box-shadow: 0 0 0 4px var(--brand-soft);
}

.version-badge {
  font-family: var(--font-mono);
  font-size: 13.5px;
  font-weight: 700;
  padding: 4px 11px;
  border-radius: 999px;
  background: var(--brand-soft);
  color: var(--brand-text);
}

.release-date {
  font-family: var(--font-mono);
  font-size: 12.5px;
  color: var(--ink-muted);
  padding-left: 18px;
}

.release-card {
  padding: clamp(22px, 3.2vw, 30px);
  border-radius: var(--radius-xl);
  background: var(--surface);
  box-shadow: var(--shadow-card);
}

.release-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 1.35rem;
  font-weight: 700;
  letter-spacing: -0.02em;
  color: var(--ink);
}

.release-summary {
  margin: 8px 0 0;
  color: var(--ink-secondary);
  line-height: 1.68;
}

.bullet-list {
  list-style: none;
  margin: 20px 0 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 11px;
}

.bullet-item {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  font-size: 14.5px;
  line-height: 1.62;
  color: var(--ink);
}

.kind-badge {
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 600;
  padding: 2px 8px;
  border-radius: 6px;
  white-space: nowrap;
  margin-top: 3px;
}

.kind-badge.is-feat {
  background: var(--brand-soft);
  color: var(--brand-text);
}

.kind-badge.is-improve {
  background: var(--info-soft);
  color: var(--info);
}

.kind-badge.is-fix {
  background: var(--success-soft);
  color: var(--success);
}

.release-link {
  margin-top: 22px;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 13.5px;
  font-weight: 600;
  color: var(--brand-text);
  text-decoration: none;
}

.release-link:hover {
  text-decoration: underline;
  text-underline-offset: 4px;
}
</style>
