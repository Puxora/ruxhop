<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check } from 'lucide-vue-next'

type ModeId = 'local' | 'center' | 'guest'

const { t, tm } = useI18n()
const activeMode = ref<ModeId>('center')

const modes: Array<{ id: ModeId; labelKey: string }> = [
  { id: 'local', labelKey: 'modes.local.label' },
  { id: 'center', labelKey: 'modes.center.label' },
  { id: 'guest', labelKey: 'modes.guest.label' },
]

const currentPoints = computed(() => tm(`modes.${activeMode.value}.points`) as string[])
</script>

<template>
  <section class="modes-section section-rule">
    <div class="site-container">
      <div class="modes-header">
        <div>
          <span class="eyebrow">{{ t('modes.eyebrow') }}</span>
          <h2 class="section-title">{{ t('modes.title') }}</h2>
        </div>

        <div class="mode-switcher" role="tablist">
          <button
            v-for="mode in modes"
            :key="mode.id"
            type="button"
            role="tab"
            :aria-selected="activeMode === mode.id"
            class="mode-btn"
            :class="{ 'is-active': activeMode === mode.id }"
            @click="activeMode = mode.id"
          >
            {{ t(mode.labelKey) }}
          </button>
        </div>
      </div>

      <div class="mode-panel">
        <div class="mode-left">
          <h3 class="mode-title">{{ t(`modes.${activeMode}.title`) }}</h3>
          <p class="mode-body">{{ t(`modes.${activeMode}.body`) }}</p>
        </div>

        <ul class="mode-points">
          <li v-for="(point, idx) in currentPoints" :key="idx" class="mode-point">
            <span class="point-check">
              <Check class="h-3.5 w-3.5" />
            </span>
            <span>{{ point }}</span>
          </li>
        </ul>
      </div>
    </div>
  </section>
</template>

<style scoped>
.modes-section {
  padding: clamp(64px, 8vw, 108px) 0;
}

.modes-header {
  display: flex;
  flex-direction: column;
  gap: 24px;
}

@media (min-width: 860px) {
  .modes-header {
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
  max-width: 24ch;
}

.mode-switcher {
  display: inline-flex;
  padding: 4px;
  border-radius: 999px;
  background: var(--surface-muted);
  border: 1px solid var(--line);
  gap: 4px;
  align-self: flex-start;
}

.mode-btn {
  padding: 8px 16px;
  border-radius: 999px;
  border: none;
  background: transparent;
  color: var(--ink-secondary);
  font-size: 13.5px;
  font-weight: 500;
  cursor: pointer;
  transition: background-color 180ms ease, color 180ms ease;
}

.mode-btn.is-active {
  background: var(--surface-elevated);
  color: var(--ink);
  box-shadow: var(--shadow-xs);
}

.mode-panel {
  margin-top: 32px;
  padding: clamp(24px, 4vw, 40px);
  border-radius: var(--radius-xl);
  background: var(--surface);
  box-shadow: var(--shadow-card);
  display: grid;
  grid-template-columns: 1fr;
  gap: 28px;
}

@media (min-width: 820px) {
  .mode-panel {
    grid-template-columns: 1.05fr 1fr;
    gap: 48px;
    align-items: start;
  }
}

.mode-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 1.35rem;
  font-weight: 700;
  letter-spacing: -0.02em;
  color: var(--ink);
}

.mode-body {
  margin: 12px 0 0;
  color: var(--ink-secondary);
  line-height: 1.7;
}

.mode-points {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.mode-point {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  font-size: 14.5px;
  line-height: 1.6;
  color: var(--ink);
}

.point-check {
  width: 22px;
  height: 22px;
  border-radius: 999px;
  background: var(--brand-soft);
  color: var(--brand-text);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  margin-top: 2px;
}
</style>
