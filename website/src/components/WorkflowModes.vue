<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, QrCode, Server, Wifi } from 'lucide-vue-next'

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
  <section class="modes-section">
    <div class="site-container">
      <div v-reveal class="modes-header">
        <h2 class="section-title">{{ t('modes.title') }}</h2>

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

      <div v-reveal class="mode-panel">
        <div class="mode-left">
          <h3 class="mode-title">{{ t(`modes.${activeMode}.title`) }}</h3>
          <p class="mode-body">{{ t(`modes.${activeMode}.body`) }}</p>

          <ul class="mode-points">
            <li v-for="(point, idx) in currentPoints" :key="idx" class="mode-point">
              <span class="point-check">
                <Check class="h-3.5 w-3.5" />
              </span>
              <span>{{ point }}</span>
            </li>
          </ul>
        </div>

        <div class="mode-visual">
          <div class="visual-icon">
            <Wifi v-if="activeMode === 'local'" class="h-5 w-5" />
            <Server v-else-if="activeMode === 'center'" class="h-5 w-5" />
            <QrCode v-else class="h-5 w-5" />
          </div>
          <span class="visual-badge">{{ t(`modes.${activeMode}.visualBadge`) }}</span>
          <div class="visual-code">{{ t(`modes.${activeMode}.visualCode`) }}</div>
          <p class="visual-caption">{{ t(`modes.${activeMode}.visualCaption`) }}</p>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.modes-section {
  padding: clamp(68px, 8vw, 112px) 0;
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

.section-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: clamp(1.75rem, 3.1vw, 2.45rem);
  font-weight: 800;
  letter-spacing: -0.03em;
  line-height: 1.15;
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
  font-weight: 600;
  box-shadow: var(--shadow-xs);
}

.mode-panel {
  margin-top: 34px;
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
  .mode-panel {
    grid-template-columns: 1.25fr 0.85fr;
    gap: 44px;
  }
}

.mode-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 1.38rem;
  font-weight: 700;
  letter-spacing: -0.02em;
  color: var(--ink);
}

.mode-body {
  margin: 10px 0 0;
  color: var(--ink-secondary);
  line-height: 1.7;
}

.mode-points {
  list-style: none;
  margin: 22px 0 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.mode-point {
  display: flex;
  align-items: flex-start;
  gap: 11px;
  font-size: 14.5px;
  line-height: 1.58;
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
  margin-top: 1px;
}

.mode-visual {
  padding: 28px 22px;
  border-radius: var(--radius-lg);
  background: var(--surface-muted);
  border: 1px solid var(--line);
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
}

.visual-icon {
  width: 44px;
  height: 44px;
  border-radius: 12px;
  background: var(--surface-elevated);
  border: 1px solid var(--line-strong);
  color: var(--brand-text);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.visual-badge {
  margin-top: 14px;
  font-family: var(--font-mono);
  font-size: 11.5px;
  font-weight: 600;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: var(--ink-muted);
}

.visual-code {
  margin-top: 10px;
  padding: 10px 18px;
  border-radius: 12px;
  background: var(--surface-elevated);
  border: 1px solid var(--brand-line);
  font-family: var(--font-mono);
  font-size: clamp(1rem, 1.8vw, 1.35rem);
  font-weight: 700;
  letter-spacing: 0.04em;
  color: var(--ink);
}

.visual-caption {
  margin: 12px 0 0;
  font-size: 12.5px;
  color: var(--ink-muted);
}
</style>
