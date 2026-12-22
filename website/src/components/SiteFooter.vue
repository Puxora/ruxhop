<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { ArrowUpRight } from 'lucide-vue-next'
import { FOOTER_COLUMNS, SITE } from '@/data/site'

const { t } = useI18n()
const currentYear = new Date().getFullYear()
</script>

<template>
  <footer class="site-footer section-rule">
    <div class="site-container footer-grid">
      <div class="footer-brand">
        <RouterLink to="/" class="footer-logo-row">
          <img src="/app-192.png" :alt="t('brand.name')" width="26" height="26" class="footer-logo" />
          <span class="footer-wordmark">{{ t('brand.name') }}</span>
        </RouterLink>
        <p class="footer-blurb">{{ t('footer.blurb') }}</p>
      </div>

      <div v-for="col in FOOTER_COLUMNS" :key="col.titleKey" class="footer-col">
        <h3 class="footer-col-title">{{ t(col.titleKey) }}</h3>
        <ul class="footer-list">
          <li v-for="link in col.links" :key="link.labelKey">
            <RouterLink v-if="'to' in link && link.to" :to="link.to" class="footer-link">
              {{ t(link.labelKey) }}
            </RouterLink>
            <a
              v-else-if="'href' in link && link.href"
              :href="link.href"
              target="_blank"
              rel="noopener noreferrer"
              class="footer-link is-ext"
            >
              <span>{{ t(link.labelKey) }}</span>
              <ArrowUpRight class="h-3.5 w-3.5" />
            </a>
          </li>
        </ul>
      </div>
    </div>

    <div class="site-container footer-bottom">
      <div class="footer-legal">
        <span>{{ t('footer.copyright', { year: currentYear }) }}</span>
        <span class="footer-sep" aria-hidden="true">·</span>
        <a
          :href="SITE.irohLicenseUrl"
          target="_blank"
          rel="noopener noreferrer"
          class="footer-ack-link"
        >
          {{ t('footer.irohAck') }}
        </a>
      </div>
      <span class="footer-version">v{{ SITE.version }}</span>
    </div>
  </footer>
</template>

<style scoped>
.site-footer {
  margin-top: clamp(64px, 9vw, 112px);
  padding: 56px 0 36px;
  background: var(--bg-subtle);
}

.footer-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 36px;
}

@media (min-width: 768px) {
  .footer-grid {
    grid-template-columns: 1.6fr 1fr 1fr 1fr;
    gap: 40px;
  }
}

.footer-logo-row {
  display: inline-flex;
  align-items: center;
  gap: 9px;
  color: var(--ink);
  text-decoration: none;
}

.footer-logo {
  border-radius: 7px;
}

.footer-wordmark {
  font-family: var(--font-display);
  font-weight: 700;
  font-size: 16px;
  letter-spacing: -0.02em;
}

.footer-blurb {
  margin: 12px 0 0;
  max-width: 30ch;
  font-size: 13.5px;
  line-height: 1.6;
  color: var(--ink-muted);
}

.footer-col-title {
  margin: 0 0 12px;
  font-size: 12px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--ink-muted);
}

.footer-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 9px;
}

.footer-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 14px;
  color: var(--ink-secondary);
  text-decoration: none;
  transition: color 150ms ease;
}

.footer-link:hover {
  color: var(--ink);
}

.footer-bottom {
  margin-top: 44px;
  padding-top: 22px;
  border-top: 1px solid var(--line);
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px 18px;
  font-size: 13px;
  color: var(--ink-muted);
}

.footer-legal {
  display: inline-flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.footer-sep {
  opacity: 0.5;
}

.footer-ack-link {
  color: var(--ink-muted);
  text-decoration: none;
  transition: color 150ms ease;
}

.footer-ack-link:hover {
  color: var(--ink);
}

.footer-version {
  font-family: var(--font-mono);
  font-size: 12px;
}
</style>
