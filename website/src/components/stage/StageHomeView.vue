<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowRight, ChevronRight, Cloud, Link2 } from 'lucide-vue-next'

const emit = defineEmits<{
  enterDevices: []
}>()

const { t } = useI18n()
const codeInput = ref('')
const radarWaves = [1, 2, 3] as const
</script>

<template>
  <div class="home-view">
    <div class="brand-halo-wrap">
      <span class="halo-glow" aria-hidden="true" />
      <span
        v-for="wave in radarWaves"
        :key="wave"
        class="halo-wave"
        :class="`is-wave-${wave}`"
        aria-hidden="true"
      />
      <div class="halo-core">
        <img src="/app-192.png" :alt="t('brand.name')" width="48" height="48" class="core-icon" />
      </div>
    </div>

    <h2 class="home-title">{{ t('stage.home.title') }}</h2>

    <form class="code-capsule" @submit.prevent="emit('enterDevices')">
      <Link2 class="h-4 w-4 capsule-ico" />
      <input
        v-model="codeInput"
        type="text"
        class="capsule-input"
        :placeholder="t('stage.home.placeholder')"
        maxlength="12"
      />
      <button type="submit" class="capsule-btn">
        <span>{{ t('stage.home.connect') }}</span>
        <ArrowRight class="h-3.5 w-3.5" />
      </button>
    </form>

    <button type="button" class="center-link" @click="emit('enterDevices')">
      <Cloud class="h-4 w-4" />
      <span>{{ t('stage.home.loginCenter') }}</span>
      <ChevronRight class="h-3.5 w-3.5" />
    </button>
  </div>
</template>

<style scoped>
.home-view {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
  padding: 10px 0;
}

.brand-halo-wrap {
  position: relative;
  width: 196px;
  height: 196px;
  display: grid;
  place-items: center;
  user-select: none;
}

.halo-glow {
  position: absolute;
  width: 184px;
  height: 184px;
  border-radius: 50%;
  background: radial-gradient(circle, rgba(var(--brand-rgb), 0.16) 0%, transparent 72%);
  pointer-events: none;
  animation: radar-breathe 6s ease-in-out infinite;
}

.halo-wave {
  position: absolute;
  width: 192px;
  height: 192px;
  border-radius: 50%;
  border: 1.25px solid rgba(var(--brand-rgb), 0.34);
  opacity: 0;
  transform: scale(0.32);
  pointer-events: none;
  will-change: transform, opacity;
  animation: radar-ripple 4.2s cubic-bezier(0.18, 0.82, 0.3, 1) infinite;
}

.halo-wave.is-wave-1 {
  animation-delay: 0s;
}

.halo-wave.is-wave-2 {
  animation-delay: -1.4s;
}

.halo-wave.is-wave-3 {
  animation-delay: -2.8s;
}

.halo-core {
  position: relative;
  z-index: 1;
  width: 58px;
  height: 58px;
  border-radius: 16px;
  display: flex;
  align-items: center;
  justify-content: center;
  box-shadow: var(--shadow-brand);
}

.core-icon {
  width: 52px;
  height: 52px;
  border-radius: 14px;
  display: block;
}

@keyframes radar-breathe {
  0%,
  100% {
    transform: scale(0.95);
    opacity: 0.82;
  }
  50% {
    transform: scale(1.06);
    opacity: 1;
  }
}

@keyframes radar-ripple {
  0% {
    transform: scale(0.32);
    opacity: 0;
  }
  14% {
    opacity: 0.92;
  }
  72% {
    opacity: 0.28;
  }
  100% {
    transform: scale(1);
    opacity: 0;
  }
}

@media (prefers-reduced-motion: reduce) {
  .halo-glow,
  .halo-wave {
    animation: none;
  }

  .halo-wave.is-wave-1 {
    opacity: 0.45;
    transform: scale(0.56);
  }

  .halo-wave.is-wave-2 {
    opacity: 0.22;
    transform: scale(0.84);
  }

  .halo-wave.is-wave-3 {
    opacity: 0;
  }
}

.home-title {
  margin: 10px 0 0;
  font-family: var(--font-display);
  font-size: 20px;
  font-weight: 700;
  letter-spacing: -0.02em;
  color: var(--ink);
}

.code-capsule {
  margin-top: 18px;
  width: 100%;
  max-width: 390px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 8px 6px 16px;
  border-radius: 999px;
  background: var(--stage-card);
  border: 1px solid var(--line);
  transition: border-color 160ms ease, background-color 160ms ease;
}

.code-capsule:focus-within {
  border-color: var(--line-strong);
  background: var(--stage-canvas);
}

.capsule-ico {
  color: var(--ink-muted);
  flex-shrink: 0;
}

.capsule-input {
  flex: 1;
  min-width: 0;
  border: none;
  background: transparent;
  color: var(--ink);
  font-size: 13.5px;
  outline: none;
}

.capsule-input::placeholder {
  color: var(--ink-muted);
}

.capsule-btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 7px 14px;
  border: none;
  border-radius: 999px;
  background: transparent;
  color: var(--ink-secondary);
  font-size: 13.5px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition: color 150ms ease, background-color 150ms ease;
}

.capsule-btn:hover {
  color: var(--ink);
  background: var(--surface-hover);
}

.center-link {
  margin-top: 16px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 6px 12px;
  border: none;
  border-radius: 999px;
  background: transparent;
  color: var(--brand);
  font-size: 13.5px;
  font-weight: 500;
  cursor: pointer;
  transition: background-color 150ms ease;
}

.center-link:hover {
  background: var(--brand-soft);
}
</style>
