<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowUpRight } from 'lucide-vue-next'
import {
  CHANGELOG_FILTERS,
  CHANGELOG_RELEASES,
  type ChangelogTag,
} from '@/data/changelog'

const { t, tm } = useI18n()
const selectedFilter = ref<'all' | ChangelogTag>('all')

const visibleReleases = computed(() => {
  if (selectedFilter.value === 'all') return CHANGELOG_RELEASES
  const tag = selectedFilter.value
  return CHANGELOG_RELEASES.filter((release) => release.tags.includes(tag))
})

function getEntryItems(id: string): string[] {
  return (tm(`changelog.entries.${id}.items`) as string[]) || []
}
</script>

<template>
  <div class="changelog-page">
    <section class="changelog-head">
      <div class="site-container">
        <span class="eyebrow">{{ t('changelog.eyebrow') }}</span>
        <h1 class="page-title">{{ t('changelog.title') }}</h1>
        <p class="page-subtitle">{{ t('changelog.subtitle') }}</p>

        <div class="filter-bar" role="tablist">
          <button
            v-for="filter in CHANGELOG_FILTERS"
            :key="filter"
            type="button"
            role="tab"
            :aria-selected="selectedFilter === filter"
            class="filter-pill"
            :class="{ 'is-active': selectedFilter === filter }"
            @click="selectedFilter = filter"
          >
            {{ t(`changelog.filters.${filter}`) }}
          </button>
        </div>
      </div>
    </section>

    <section class="timeline-section section-rule">
      <div class="site-container timeline-stack">
        <article v-for="release in visibleReleases" :key="release.id" class="release-row">
          <div class="release-meta">
            <div class="meta-sticky">
              <span class="version-badge">{{ release.version }}</span>
              <time class="release-date">{{ t(`changelog.entries.${release.id}.date`) }}</time>
              <div class="tag-list">
                <span v-for="tag in release.tags" :key="tag" class="platform-tag">
                  {{ t(`changelog.filters.${tag}`) }}
                </span>
              </div>
            </div>
          </div>

          <div class="release-content">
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
    </section>
  </div>
</template>

<style scoped>
.changelog-head {
  padding: clamp(48px, 7vw, 84px) 0 40px;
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

.filter-bar {
  margin-top: 28px;
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.filter-pill {
  padding: 7px 14px;
  border-radius: 999px;
  border: 1px solid var(--line-strong);
  background: var(--surface);
  color: var(--ink-secondary);
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  transition: background-color 150ms ease, color 150ms ease, border-color 150ms ease;
}

.filter-pill:hover {
  color: var(--ink);
}

.filter-pill.is-active {
  background: var(--cta-bg);
  color: var(--cta-fg);
  border-color: var(--cta-bg);
}

.timeline-section {
  padding: 48px 0 0;
}

.timeline-stack {
  display: flex;
  flex-direction: column;
}

.release-row {
  display: grid;
  grid-template-columns: 1fr;
  gap: 20px;
  padding: 36px 0;
  border-bottom: 1px solid var(--line);
}

.release-row:first-child {
  padding-top: 8px;
}

.release-row:last-child {
  border-bottom: none;
}

@media (min-width: 820px) {
  .release-row {
    grid-template-columns: 220px minmax(0, 1fr);
    gap: 48px;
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
  }
}

.version-badge {
  align-self: flex-start;
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 700;
  padding: 4px 11px;
  border-radius: 999px;
  background: var(--brand-soft);
  color: var(--brand-text);
}

.release-date {
  font-family: var(--font-mono);
  font-size: 13px;
  color: var(--ink-muted);
}

.tag-list {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 4px;
}

.platform-tag {
  font-size: 11.5px;
  padding: 2px 8px;
  border-radius: 6px;
  background: var(--surface-muted);
  color: var(--ink-secondary);
}

.release-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 1.45rem;
  font-weight: 700;
  letter-spacing: -0.02em;
  color: var(--ink);
}

.release-summary {
  margin: 10px 0 0;
  color: var(--ink-secondary);
  line-height: 1.7;
}

.bullet-list {
  list-style: none;
  margin: 22px 0 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.bullet-item {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  font-size: 14.5px;
  line-height: 1.65;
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
