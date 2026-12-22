<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { ArrowLeft } from 'lucide-vue-next'

const { t } = useI18n()
</script>

<template>
  <section class="not-found">
    <div class="site-container not-found-inner">
      <span class="nf-code">{{ t('notFound.code') }}</span>
      <h1 class="nf-title">{{ t('notFound.title') }}</h1>
      <p class="nf-body">{{ t('notFound.body') }}</p>
      <RouterLink to="/" class="btn-primary nf-btn">
        <ArrowLeft class="h-4 w-4" />
        <span>{{ t('notFound.action') }}</span>
      </RouterLink>
    </div>
  </section>
</template>

<style scoped>
.not-found {
  padding: clamp(72px, 12vw, 140px) 0;
}

.not-found-inner {
  max-width: 520px;
}

.nf-code {
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 700;
  color: var(--brand-text);
}

.nf-title {
  margin: 12px 0 0;
  font-family: var(--font-display);
  font-size: 2rem;
  font-weight: 800;
  letter-spacing: -0.03em;
  color: var(--ink);
}

.nf-body {
  margin: 10px 0 0;
  color: var(--ink-secondary);
}

.nf-btn {
  margin-top: 24px;
}
</style>
