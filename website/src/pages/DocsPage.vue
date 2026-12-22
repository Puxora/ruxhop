<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { ArrowLeft, ArrowRight, ArrowUpRight, BookOpen, ChevronRight, Search, X } from 'lucide-vue-next'
import { DOC_GROUPS, DOC_PAGES, findDocBySlug } from '@/data/docs'
import { SITE } from '@/data/site'
import type { SiteLocale } from '@/i18n'
import { renderMarkdownDoc } from '@/utils/markdown'

const { t, locale } = useI18n()
const route = useRoute()

const searchQuery = ref('')
const drawerOpen = ref(false)
const activeHeadingId = ref('')

const currentDoc = computed(() => {
  const slug = typeof route.params.slug === 'string' ? route.params.slug : 'getting-started'
  return findDocBySlug(slug)
})

const currentGroupTitleKey = computed(() => {
  const grp = DOC_GROUPS.find((g) => g.key === currentDoc.value.group)
  return grp ? grp.titleKey : 'docs.title'
})

const activeLocale = computed<SiteLocale>(() =>
  locale.value === 'en-US' ? 'en-US' : 'zh-CN'
)

const rendered = computed(() =>
  renderMarkdownDoc(currentDoc.value.content[activeLocale.value], t('common.copy'))
)

const currentIndex = computed(() =>
  DOC_PAGES.findIndex((doc) => doc.slug === currentDoc.value.slug)
)

const prevDoc = computed(() =>
  currentIndex.value > 0 ? DOC_PAGES[currentIndex.value - 1] : null
)

const nextDoc = computed(() =>
  currentIndex.value >= 0 && currentIndex.value < DOC_PAGES.length - 1
    ? DOC_PAGES[currentIndex.value + 1]
    : null
)

const filteredGroups = computed(() => {
  const q = searchQuery.value.trim().toLowerCase()
  return DOC_GROUPS.map((group) => {
    const items = DOC_PAGES.filter((page) => {
      if (page.group !== group.key) return false
      if (!q) return true
      const title = t(page.titleKey).toLowerCase()
      const body = page.content[activeLocale.value].toLowerCase()
      return title.includes(q) || body.includes(q)
    })
    return { ...group, items }
  }).filter((group) => group.items.length > 0)
})

function updateActiveHeading() {
  const list = rendered.value.headings
  if (list.length === 0) {
    activeHeadingId.value = ''
    return
  }
  let current = list[0].id
  for (const h of list) {
    const el = document.getElementById(h.id)
    if (el && el.getBoundingClientRect().top <= 120) {
      current = h.id
    }
  }
  activeHeadingId.value = current
}

onMounted(() => {
  nextTick(updateActiveHeading)
  window.addEventListener('scroll', updateActiveHeading, { passive: true })
})

onBeforeUnmount(() => {
  window.removeEventListener('scroll', updateActiveHeading)
})

watch(
  () => [route.fullPath, locale.value],
  () => {
    drawerOpen.value = false
    nextTick(updateActiveHeading)
  }
)

async function handleProseClick(event: MouseEvent) {
  const target = event.target as HTMLElement | null
  const button = target?.closest<HTMLButtonElement>('[data-copy-code]')
  if (!button) return
  const code = button.getAttribute('data-copy-code') || ''
  try {
    await navigator.clipboard.writeText(code)
  } catch {
    return
  }
  const original = t('common.copy')
  button.textContent = t('common.copied')
  button.classList.add('is-copied')
  window.setTimeout(() => {
    button.textContent = original
    button.classList.remove('is-copied')
  }, 1600)
}
</script>

<template>
  <div class="docs-shell docs-layout">
    <div class="mobile-docs-bar">
      <button type="button" class="mobile-menu-btn" @click="drawerOpen = !drawerOpen">
        <BookOpen class="h-4 w-4" />
        <span>{{ t('docs.menuButton') }}</span>
      </button>
    </div>

    <aside class="docs-sidebar" :class="{ 'is-open': drawerOpen }">
      <div class="sidebar-top">
        <div class="search-box">
          <Search class="search-icon h-4 w-4" />
          <input
            v-model="searchQuery"
            type="search"
            class="search-input"
            :placeholder="t('docs.searchPlaceholder')"
          />
          <button
            v-if="searchQuery"
            type="button"
            class="search-clear"
            :aria-label="t('nav.close')"
            @click="searchQuery = ''"
          >
            <X class="h-3.5 w-3.5" />
          </button>
        </div>

        <button
          type="button"
          class="drawer-close"
          :aria-label="t('nav.close')"
          @click="drawerOpen = false"
        >
          <X class="h-4 w-4" />
        </button>
      </div>

      <nav class="sidebar-nav" :aria-label="t('docs.title')">
        <div v-for="group in filteredGroups" :key="group.key" class="nav-group">
          <h3 class="group-title">{{ t(group.titleKey) }}</h3>
          <ul class="group-list">
            <li v-for="item in group.items" :key="item.slug">
              <RouterLink
                :to="`/docs/${item.slug}`"
                class="doc-link"
                :class="{ 'is-active': currentDoc.slug === item.slug }"
              >
                {{ t(item.titleKey) }}
              </RouterLink>
            </li>
          </ul>
        </div>

        <p v-if="filteredGroups.length === 0" class="no-results">
          {{ t('docs.noResults') }}
        </p>
      </nav>
    </aside>

    <main class="docs-main">
      <div class="doc-breadcrumb">
        <span>{{ t('docs.title') }}</span>
        <ChevronRight class="h-3.5 w-3.5" />
        <span class="crumb-group">{{ t(currentGroupTitleKey) }}</span>
      </div>

      <article class="prose-doc" v-html="rendered.html" @click="handleProseClick" />

      <div class="doc-meta-foot">
        <a :href="SITE.repoUrl" target="_blank" rel="noopener noreferrer" class="github-edit-link">
          <span>{{ t('docs.editOnGithub') }}</span>
          <ArrowUpRight class="h-3.5 w-3.5" />
        </a>
      </div>

      <nav class="pager-nav">
        <RouterLink v-if="prevDoc" :to="`/docs/${prevDoc.slug}`" class="pager-card">
          <span class="pager-label">
            <ArrowLeft class="h-3.5 w-3.5" />
            <span>{{ t('docs.prevPage') }}</span>
          </span>
          <span class="pager-title">{{ t(prevDoc.titleKey) }}</span>
        </RouterLink>
        <div v-else />

        <RouterLink v-if="nextDoc" :to="`/docs/${nextDoc.slug}`" class="pager-card is-next">
          <span class="pager-label">
            <span>{{ t('docs.nextPage') }}</span>
            <ArrowRight class="h-3.5 w-3.5" />
          </span>
          <span class="pager-title">{{ t(nextDoc.titleKey) }}</span>
        </RouterLink>
      </nav>
    </main>

    <aside v-if="rendered.headings.length > 0" class="docs-toc">
      <div class="toc-sticky">
        <h4 class="toc-title">{{ t('docs.onThisPage') }}</h4>
        <ul class="toc-list">
          <li
            v-for="heading in rendered.headings"
            :key="heading.id"
            :class="{ 'is-sub': heading.level === 3 }"
          >
            <a
              :href="`#${heading.id}`"
              class="toc-link"
              :class="{ 'is-active': activeHeadingId === heading.id }"
            >
              {{ heading.text }}
            </a>
          </li>
        </ul>
      </div>
    </aside>
  </div>
</template>

<style scoped>
.docs-shell {
  width: 100%;
  margin-inline: auto;
  padding-inline: clamp(18px, 3vw, 50px);
}

.docs-layout {
  padding-top: 32px;
  display: grid;
  grid-template-columns: 1fr;
  gap: 28px;
}

@media (min-width: 960px) {
  .docs-layout {
    padding-top: 40px;
    grid-template-columns: 252px minmax(0, 1fr);
    gap: 48px;
    align-items: start;
  }
}

@media (min-width: 1120px) {
  .docs-layout {
    grid-template-columns: 260px minmax(0, 1fr) 224px;
    gap: clamp(36px, 4vw, 64px);
  }
}

.mobile-docs-bar {
  display: flex;
}

@media (min-width: 960px) {
  .mobile-docs-bar {
    display: none;
  }
}

.mobile-menu-btn {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 8px 14px;
  border-radius: 999px;
  border: 1px solid var(--line-strong);
  background: var(--surface);
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 500;
  cursor: pointer;
}

.docs-sidebar {
  display: none;
}

.docs-sidebar.is-open {
  display: block;
  padding: 16px;
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-card);
}

@media (min-width: 960px) {
  .docs-sidebar,
  .docs-sidebar.is-open {
    display: block;
    position: sticky;
    top: 88px;
    padding: 0;
    background: transparent;
    box-shadow: none;
  }
}

.sidebar-top {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 22px;
}

.search-box {
  position: relative;
  flex: 1;
}

.search-icon {
  position: absolute;
  left: 11px;
  top: 50%;
  transform: translateY(-50%);
  color: var(--ink-muted);
  pointer-events: none;
}

.search-input {
  width: 100%;
  padding: 8px 30px 8px 34px;
  border-radius: 10px;
  border: 1px solid var(--line-strong);
  background: var(--surface);
  color: var(--ink);
  font-size: 13.5px;
  outline: none;
}

.search-input:focus {
  border-color: var(--brand);
}

.search-clear {
  position: absolute;
  right: 8px;
  top: 50%;
  transform: translateY(-50%);
  border: none;
  background: transparent;
  color: var(--ink-muted);
  cursor: pointer;
  padding: 2px;
}

.drawer-close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  border-radius: 8px;
  border: 1px solid var(--line);
  background: transparent;
  color: var(--ink-secondary);
  cursor: pointer;
}

@media (min-width: 960px) {
  .drawer-close {
    display: none;
  }
}

.sidebar-nav {
  display: flex;
  flex-direction: column;
  gap: 22px;
}

.group-title {
  margin: 0 0 8px;
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.07em;
  text-transform: uppercase;
  color: var(--ink-muted);
}

.group-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.doc-link {
  display: block;
  padding: 7px 11px;
  border-radius: 9px;
  font-size: 14px;
  color: var(--ink-secondary);
  text-decoration: none;
  transition: color 140ms ease, background-color 140ms ease;
}

.doc-link:hover {
  color: var(--ink);
  background: var(--surface-hover);
}

.doc-link.is-active {
  color: var(--brand-text);
  background: var(--brand-soft);
  font-weight: 600;
}

.no-results {
  font-size: 13.5px;
  color: var(--ink-muted);
}

.docs-main {
  min-width: 0;
  width: 100%;
  max-width: 880px;
  margin-inline: auto;
}

.doc-breadcrumb {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 14px;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--ink-muted);
}

.crumb-group {
  color: var(--brand-text);
  font-weight: 600;
}

.doc-meta-foot {
  margin-top: 44px;
  padding-top: 20px;
  border-top: 1px solid var(--line);
}

.github-edit-link {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 13.5px;
  color: var(--ink-muted);
  text-decoration: none;
}

.github-edit-link:hover {
  color: var(--ink);
}

.pager-nav {
  margin-top: 22px;
  display: grid;
  grid-template-columns: 1fr;
  gap: 12px;
}

@media (min-width: 600px) {
  .pager-nav {
    grid-template-columns: 1fr 1fr;
  }
}

.pager-card {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 15px 17px;
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-card);
  text-decoration: none;
  transition: transform 180ms var(--ease-out-expo), box-shadow 180ms ease;
}

.pager-card:hover {
  transform: translateY(-1px);
  box-shadow: var(--shadow-card-hover);
}

.pager-card.is-next {
  align-items: flex-end;
  text-align: right;
}

.pager-label {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 12px;
  color: var(--ink-muted);
}

.pager-title {
  font-size: 14.5px;
  font-weight: 600;
  color: var(--ink);
}

.docs-toc {
  display: none;
}

@media (min-width: 1120px) {
  .docs-toc {
    display: block;
  }
}

.toc-sticky {
  position: sticky;
  top: 88px;
  padding-left: 16px;
  border-left: 1px solid var(--line);
}

.toc-title {
  margin: 0 0 12px;
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: var(--ink-muted);
}

.toc-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.toc-list .is-sub {
  padding-left: 12px;
}

.toc-link {
  display: block;
  font-size: 13px;
  line-height: 1.45;
  color: var(--ink-muted);
  text-decoration: none;
  transition: color 140ms ease;
}

.toc-link:hover {
  color: var(--ink);
}

.toc-link.is-active {
  color: var(--brand-text);
  font-weight: 600;
}
</style>
