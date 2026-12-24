<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowRight, ChevronRight, Cloud, Copy, Link2, Loader2, QrCode, RefreshCw, X } from 'lucide-vue-next'
import QRCode from 'qrcode'
import type { Center, ConnectionInvite } from '../../account'
import { encodeConnectionCode, formatConnectionCode } from '../../utils/connectionCode'
import { useCameraAvailability } from '../../composables/useCameraAvailability'
import { grantRetryDelay } from '../../composables/useDesktopGrants'
import Scanner from '../../Scanner.vue'

const props = defineProps<{
  center?: Center
  busy?: boolean
  errorHint?: string
  issueGrant: () => Promise<ConnectionInvite>
}>()

const emit = defineEmits<{
  connect: [code: string]
  signIn: []
  notify: [msg: string]
}>()

const { t, te } = useI18n()

const partnerCode = ref('')
const scanning = ref(false)
const cameraAvailable = useCameraAvailability()
const copied = ref(false)
const loading = ref(false)
const errorText = ref('')
const qrUrl = ref('')

const code = ref('')
const grantExpires = ref(0)

let copyTimer = 0
let grantRefreshTimer = 0
let grantRequestSeq = 0
let failures = 0
let unmounted = false

const isLoggedIn = computed(() => Boolean(props.center))
const isTemporary = computed(() => Boolean(props.center?.temporary))

const displayCode = computed(() => formatConnectionCode(code.value))
const ready = computed(() => Boolean(partnerCode.value.trim()) && !props.busy)
const isNumericCode = computed(() => {
  const value = partnerCode.value.trim()
  return Boolean(value) && /^[0-9\s-]+$/.test(value)
})
const haloRings = [1, 2, 3] as const

async function renderQr(payload: string) {
  const style = getComputedStyle(document.documentElement)
  const dark = style.getPropertyValue('--qr-dark').trim() || '#0f1115'
  const light = style.getPropertyValue('--qr-light').trim() || '#ffffff'
  return QRCode.toDataURL(payload, {
    width: 360,
    margin: 1,
    errorCorrectionLevel: 'H',
    color: { dark, light },
  })
}

function clearGrantTimer() {
  window.clearTimeout(grantRefreshTimer)
  grantRefreshTimer = 0
}

function scheduleGrantRefresh(delayMs: number) {
  clearGrantTimer()
  grantRefreshTimer = window.setTimeout(() => {
    if (unmounted || !isLoggedIn.value || isTemporary.value) return
    if (document.visibilityState === 'hidden') return
    void generateCode()
  }, delayMs)
}

async function generateCode() {
  if (loading.value || unmounted) return
  clearGrantTimer()
  if (!isLoggedIn.value || isTemporary.value || !props.center) {
    code.value = ''
    grantExpires.value = 0
    qrUrl.value = ''
    errorText.value = ''
    return
  }
  const seq = ++grantRequestSeq
  errorText.value = ''
  loading.value = true
  try {
    const g = await props.issueGrant()
    if (unmounted || seq !== grantRequestSeq) return
    const encoded = encodeConnectionCode(props.center.url, g.code)
    const qr = await renderQr(encoded)
    if (unmounted || seq !== grantRequestSeq) return
    if (g.expires * 1000 <= Date.now()) throw 'expired'
    failures = 0
    qrUrl.value = qr
    code.value = g.code
    grantExpires.value = g.expires
    errorText.value = ''
    scheduleGrantRefresh(Math.max(5_000, g.expires * 1000 - Date.now() - 10_000))
  } catch (e) {
    if (unmounted || seq !== grantRequestSeq) return
    code.value = ''
    grantExpires.value = 0
    qrUrl.value = ''
    const delay = grantRetryDelay(e, failures++)
    errorText.value = delay === undefined
      ? t(typeof e === 'string' && te('error.' + e) ? 'error.' + e : 'error.failed')
      : t('codeRefreshRetrying')
    if (delay !== undefined) scheduleGrantRefresh(delay)
  } finally {
    if (seq === grantRequestSeq) loading.value = false
  }
}

function handleVisibilityChange() {
  if (document.visibilityState !== 'visible' || !isLoggedIn.value || isTemporary.value) return
  const nowSec = Math.floor(Date.now() / 1000)
  if (!code.value || grantExpires.value <= nowSec + 10) {
    void generateCode()
  }
}

watch(cameraAvailable, (ok) => {
  if (!ok && scanning.value) scanning.value = false
})

watch(
  [() => props.center?.url, () => props.center?.account, () => props.center?.temporary],
  () => {
    ++grantRequestSeq
    failures = 0
    loading.value = false
    code.value = ''
    qrUrl.value = ''
    grantExpires.value = 0
    void generateCode()
  },
)

onMounted(() => {
  if (isLoggedIn.value) {
    void generateCode()
  }
  document.addEventListener('visibilitychange', handleVisibilityChange)
  window.addEventListener('online', handleVisibilityChange)
})

onBeforeUnmount(() => {
  unmounted = true
  window.clearTimeout(copyTimer)
  clearGrantTimer()
  document.removeEventListener('visibilitychange', handleVisibilityChange)
  window.removeEventListener('online', handleVisibilityChange)
})

async function handleCopy() {
  if (!code.value) return
  try {
    await navigator.clipboard.writeText(code.value)
    copied.value = true
    window.clearTimeout(copyTimer)
    copyTimer = window.setTimeout(() => {
      copied.value = false
    }, 1500)
    emit('notify', t('copied'))
  } catch {
    emit('notify', t('error.failed'))
  }
}

function submitPartner() {
  const value = partnerCode.value.trim()
  if (!value || props.busy) return
  scanning.value = false
  emit('connect', value)
  partnerCode.value = ''
}

function onScanned(value: string) {
  scanning.value = false
  emit('connect', value.trim())
}
</script>

<template>
  <section
    class="win-scroll web-connect-page"
    :class="{ 'has-code': isLoggedIn && !isTemporary, 'is-guest': !isLoggedIn }"
  >
    <div v-if="isLoggedIn" class="win-page-head win-stagger-1">
      <h1 class="win-page-title">{{ t('connectHeading') }}</h1>
      <div v-if="!isTemporary" class="web-code-head-right">
        <button
          type="button"
          class="web-refresh-borderless"
          :title="t('refreshCode')"
          :aria-label="t('refreshCode')"
          :disabled="loading"
          @click="generateCode()"
        >
          <RefreshCw :class="{ 'win-spin': loading }" />
        </button>
      </div>
    </div>

    <div class="web-connect-stage win-stagger-1">
      <div v-if="scanning" class="web-scanner-card" :class="{ 'is-guest': !isLoggedIn }">
        <Scanner
          @result="onScanned"
          @error="
            () => {
              scanning = false
              emit('notify', t('error.camera'))
            }
          "
        />
      </div>

      <div class="web-hero-card" :class="{ 'is-guest-only': !isLoggedIn }">
        <template v-if="!isLoggedIn">
          <div v-if="!scanning" class="web-guest-hero">
            <div class="web-guest-halo" aria-hidden="true">
              <span class="web-halo-glow" />
              <span
                v-for="wave in haloRings"
                :key="wave"
                class="web-halo-ring"
                :class="`is-wave-${wave}`"
              />
              <img src="/ruxhop.png" alt="" draggable="false" class="web-halo-logo" />
            </div>
          </div>

          <h1 class="web-guest-title">{{ t('connectHeading') }}</h1>
        </template>

        <div v-if="isLoggedIn" class="web-hero-top">
          <div class="web-hero-code-row">
            <p v-if="isTemporary" class="web-code-note">{{ t('temporaryCodeBlocked') }}</p>
            <p v-else-if="errorText" class="web-code-note is-err">{{ errorText }}</p>
            <div v-else-if="displayCode" class="web-code-axis">
              <span class="web-code-spacer" aria-hidden="true" />
              <span class="win-code-text" @click="handleCopy">{{ displayCode }}</span>
              <button
                type="button"
                class="web-copy-borderless"
                :title="t('clipboardCopy')"
                :aria-label="t('clipboardCopy')"
                @click="handleCopy"
              >
                <svg
                  v-if="copied"
                  class="win-copy-ok"
                  viewBox="0 0 24 24"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="2.5"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                >
                  <path class="win-check-path" d="M20 6 9 17l-5-5" />
                </svg>
                <Copy v-else />
              </button>
            </div>
            <div v-else class="web-code-loading">
              <Loader2 class="win-spin" />
            </div>
          </div>

          <div v-if="!isTemporary" class="web-hero-qr" :class="{ 'is-pending': !qrUrl }">
            <template v-if="qrUrl">
              <div class="web-hero-qr-surface">
                <img :src="qrUrl" :alt="t('qr')" draggable="false" class="web-hero-qr-img" />
                <img src="/ruxhop.png" alt="" aria-hidden="true" draggable="false" class="web-hero-qr-mark" />
              </div>
            </template>
            <QrCode v-else :size="30" aria-hidden="true" />
          </div>
        </div>

        <div v-if="isLoggedIn" class="web-hero-divider" aria-hidden="true" />

        <div class="web-hero-bottom">
          <form class="web-action-row" @submit.prevent="submitPartner">
            <div
              class="web-input-capsule"
              :class="{ 'is-filled': Boolean(partnerCode.trim()), 'is-numeric': isNumericCode }"
            >
              <Link2 class="web-input-icon" />
              <input
                v-model="partnerCode"
                type="text"
                inputmode="numeric"
                class="web-input-field"
                :placeholder="t('connectPeerPlaceholder')"
                :aria-label="t('connectPeerPlaceholder')"
                maxlength="2048"
                autocomplete="off"
                :disabled="busy"
              />
              <template v-if="cameraAvailable">
                <button
                  type="button"
                  class="web-inline-scan"
                  :class="{ 'is-active': scanning }"
                  :title="t('scan')"
                  :aria-label="t('scan')"
                  @click="scanning = !scanning"
                >
                  <X v-if="scanning" />
                  <QrCode v-else />
                </button>
                <span class="web-capsule-sep" aria-hidden="true" />
              </template>
              <button
                type="submit"
                class="web-capsule-submit"
                :class="{ 'is-ready': ready }"
                :aria-label="t('connectAction')"
                :disabled="!ready"
              >
                <Loader2 v-if="busy" class="win-spin" />
                <template v-else>
                  <span class="web-submit-label">{{ t('connectAction') }}</span>
                  <ArrowRight class="web-submit-arrow" />
                </template>
              </button>
            </div>
          </form>

          <button
            v-if="!isLoggedIn"
            type="button"
            class="web-signin-link"
            @click="emit('signIn')"
          >
            <Cloud class="web-signin-link-icon" aria-hidden="true" />
            <span>{{ t('signIn') }}</span>
            <ChevronRight class="web-signin-link-chevron" aria-hidden="true" />
          </button>
        </div>
      </div>

      <p v-if="errorHint" class="web-connect-err" role="alert">{{ t(errorHint) }}</p>
    </div>
  </section>
</template>

<style scoped>
.web-connect-page {
  display: flex;
  flex-direction: column;
  min-height: 100%;
  background: transparent;
}

.web-code-head-right {
  display: inline-flex;
  align-items: center;
}

.web-refresh-borderless {
  width: 34px;
  height: 34px;
  border-radius: 50%;
  border: 0;
  background: transparent;
  color: var(--win-ink-2);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  transition: background 140ms ease, color 140ms ease;
}

.web-refresh-borderless:hover:not(:disabled) {
  background: var(--win-soft);
  color: var(--win-ink);
}

.web-refresh-borderless svg {
  width: 17px;
  height: 17px;
}

.web-scanner-card {
  width: 100%;
  max-width: 620px;
  padding: 14px;
  margin-bottom: 18px;
  border-radius: 20px;
  background: var(--win-hero-card);
  border: 1px solid var(--win-line);
  display: flex;
  justify-content: center;
}

.web-scanner-card.is-guest {
  max-width: 440px;
}

.web-connect-stage {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 6px 0 32px;
}

.web-connect-page.is-guest .web-connect-stage {
  padding: 0 0 18px;
}

.web-hero-card {
  width: 100%;
  max-width: 620px;
  display: flex;
  flex-direction: column;
  gap: 24px;
  padding: clamp(24px, 3.2vw, 34px) clamp(24px, 3.6vw, 36px);
  border-radius: 26px;
  background: var(--win-hero-card);
  border: 1px solid var(--win-line-strong);
  box-shadow: var(--win-hero-shadow);
}

/* Borderless guest canvas on Desktop & iPad */
.web-hero-card.is-guest-only {
  max-width: 440px;
  padding: 0;
  gap: 0;
  border-radius: 0;
  background: transparent;
  border: 0;
  box-shadow: none;
  align-items: center;
}

.web-guest-hero {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
}

.web-guest-halo {
  position: relative;
  width: 212px;
  height: 212px;
  display: grid;
  place-items: center;
  flex-shrink: 0;
  pointer-events: none;
  user-select: none;
}

.web-halo-glow {
  position: absolute;
  width: 196px;
  height: 196px;
  border-radius: 50%;
  background: radial-gradient(circle, var(--win-halo-glow) 0%, transparent 72%);
  animation: web-halo-breathe 6s ease-in-out infinite;
}

.web-halo-ring {
  position: absolute;
  width: 208px;
  height: 208px;
  border-radius: 50%;
  border: 1.25px solid var(--win-halo-ring-inner);
  opacity: 0;
  transform: scale(0.32);
  will-change: transform, opacity;
  animation: web-radar-ripple 4.2s cubic-bezier(0.18, 0.82, 0.3, 1) infinite;
}

.web-halo-ring.is-wave-1 {
  animation-delay: 0s;
}

.web-halo-ring.is-wave-2 {
  animation-delay: -1.4s;
}

.web-halo-ring.is-wave-3 {
  animation-delay: -2.8s;
}

.web-halo-logo {
  position: relative;
  z-index: 1;
  width: 58px;
  height: 58px;
  border-radius: 16px;
  box-shadow: var(--win-logo-shadow);
  display: block;
}

.web-guest-title {
  margin: 12px 0 24px;
  font-size: 21px;
  font-weight: 600;
  letter-spacing: -0.02em;
  line-height: 1.3;
  color: var(--win-ink);
  text-align: center;
}

@keyframes web-halo-breathe {
  0%,
  100% {
    transform: scale(0.95);
    opacity: 0.82;
  }
  50% {
    transform: scale(1.05);
    opacity: 1;
  }
}

@keyframes web-radar-ripple {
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

.web-hero-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: clamp(18px, 3vw, 32px);
  min-width: 0;
}

.web-hero-code-row {
  flex: 1;
  min-width: 0;
  min-height: 40px;
  display: flex;
  align-items: center;
}

.web-code-axis {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.web-code-spacer {
  display: none;
}

.web-code-axis .win-code-text {
  font-size: clamp(22px, 2.9vw, 30px);
  letter-spacing: 0.08em;
  line-height: 1.15;
  padding: 0;
  white-space: nowrap;
  cursor: pointer;
}

.web-copy-borderless {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  border: 0;
  background: transparent;
  color: var(--win-ink-2);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  cursor: pointer;
  transition: background 140ms ease, color 140ms ease;
}

.web-copy-borderless:hover {
  background: var(--win-soft);
  color: var(--win-ink);
}

.web-copy-borderless svg {
  width: 17px;
  height: 17px;
}

.web-hero-divider {
  width: 100%;
  height: 1px;
  background: var(--win-line);
}

.web-hero-bottom {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 14px;
  width: 100%;
}

.web-action-row {
  display: flex;
  align-items: center;
  width: 100%;
}

.web-input-capsule {
  flex: 1;
  min-width: 0;
  height: 50px;
  padding: 0 6px 0 18px;
  border-radius: 999px;
  background: var(--win-input);
  border: 1px solid var(--win-line);
  display: flex;
  align-items: center;
  gap: 8px;
  transition: background 160ms ease, border-color 160ms ease, box-shadow 180ms ease;
}

.web-input-capsule:focus-within {
  background: var(--win-input-focus);
  border-color: var(--win-line-strong);
  box-shadow: var(--win-focus-shadow);
}

.web-input-icon {
  width: 16px;
  height: 16px;
  color: var(--win-ink-3);
  flex-shrink: 0;
  transition: color 150ms ease;
}

.web-input-capsule.is-filled .web-input-icon {
  color: var(--win-ink);
}

.web-input-field {
  flex: 1;
  min-width: 0;
  border: 0;
  background: transparent;
  color: var(--win-ink);
  font-size: 14px;
  outline: none;
}

.web-input-capsule.is-numeric .web-input-field {
  font-family: var(--mono);
  font-variant-numeric: tabular-nums;
  font-weight: 500;
  letter-spacing: 0.06em;
}

.web-input-field::placeholder {
  color: var(--win-ink-3);
}

.web-inline-scan {
  width: 34px;
  height: 34px;
  border-radius: 50%;
  border: 0;
  background: transparent;
  color: var(--win-ink-2);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  cursor: pointer;
  transition: background 140ms ease, color 140ms ease;
  -webkit-tap-highlight-color: transparent;
}

.web-inline-scan:hover,
.web-inline-scan.is-active {
  background: var(--win-soft-hover);
  color: var(--win-ink);
}

.web-inline-scan svg {
  width: 17px;
  height: 17px;
}

.web-capsule-sep {
  width: 1px;
  height: 16px;
  background: var(--win-line-strong);
  flex-shrink: 0;
}

.web-capsule-submit {
  height: 38px;
  padding: 0 15px;
  border-radius: 999px;
  border: 0;
  background: transparent;
  color: var(--win-ink-2);
  opacity: 0.72;
  font-size: 13.5px;
  font-weight: 560;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  flex-shrink: 0;
  cursor: default;
  white-space: nowrap;
  transition:
    background 160ms ease,
    color 160ms ease,
    opacity 160ms ease,
    box-shadow 180ms ease,
    transform 120ms ease;
  -webkit-tap-highlight-color: transparent;
}

.web-capsule-submit.is-ready {
  opacity: 1;
  background: var(--win-accent);
  color: var(--win-on-accent);
  box-shadow: var(--win-cta-accent-shadow);
  cursor: pointer;
}

.web-capsule-submit.is-ready:hover {
  filter: brightness(1.04);
}

.web-capsule-submit.is-ready:active {
  transform: scale(0.96);
}

.web-capsule-submit svg {
  width: 15px;
  height: 15px;
}

.web-signin-link {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  height: 36px;
  padding: 0 14px;
  border: 0;
  border-radius: 999px;
  background: transparent;
  color: var(--win-ink-2);
  font-size: 13.5px;
  font-weight: 530;
  cursor: pointer;
  transition: background 150ms ease, color 150ms ease, transform 120ms ease;
  -webkit-tap-highlight-color: transparent;
}

.web-signin-link:hover {
  background: var(--win-soft);
  color: var(--win-ink);
}

.web-signin-link:active {
  transform: scale(0.97);
}

.web-signin-link-icon {
  width: 15px;
  height: 15px;
  color: var(--win-accent);
  flex-shrink: 0;
}

.web-signin-link-chevron {
  width: 14px;
  height: 14px;
  color: var(--win-ink-3);
  flex-shrink: 0;
  transition: transform 150ms ease, color 150ms ease;
}

.web-signin-link:hover .web-signin-link-chevron {
  transform: translateX(2px);
  color: var(--win-ink-2);
}

.web-hero-qr {
  width: clamp(124px, 16vw, 144px);
  height: clamp(124px, 16vw, 144px);
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
}

.web-hero-qr.is-pending {
  border-radius: 16px;
  border: 1px dashed var(--win-line-strong);
  color: var(--win-ink-3);
}

.web-hero-qr-surface {
  position: relative;
  width: 100%;
  height: 100%;
  border-radius: 10px;
  overflow: hidden;
  display: flex;
  align-items: center;
  justify-content: center;
}

:root[data-theme='dark'] .web-hero-qr-surface {
  padding: 8px;
  background: var(--qr-light, #ffffff);
  border-radius: 16px;
}

.web-hero-qr-img {
  width: 100%;
  height: 100%;
  display: block;
}

.web-hero-qr-mark {
  position: absolute;
  width: 26px;
  height: 26px;
  border-radius: 7px;
  padding: 2px;
  background: var(--qr-light, #ffffff);
  box-shadow: 0 1px 4px rgba(15, 23, 42, 0.14);
}

.web-code-loading {
  height: 36px;
  display: flex;
  align-items: center;
  color: var(--win-ink-3);
}

.web-code-loading svg {
  width: 20px;
  height: 20px;
}

.web-code-note {
  margin: 0;
  font-size: 13px;
  color: var(--win-ink-2);
}

.web-code-note.is-err {
  color: var(--win-danger);
}

.win-copy-ok {
  color: var(--win-online);
}

.web-connect-err {
  margin: 14px 4px 0;
  font-size: 12.5px;
  color: var(--win-danger);
}

/* Mobile Browser / PWA (< 760px): borderless serene upper stage + thumb-zone action deck */
@media (max-width: 759px) {
  .web-connect-page {
    background:
      radial-gradient(circle at 50% 34%, var(--win-accent-glow) 0%, transparent 56%),
      var(--win-canvas-bg);
  }

  .web-connect-page.is-guest {
    background: var(--win-canvas-bg);
    padding-bottom: 18px;
  }

  .web-connect-stage {
    flex: 1;
    width: 100%;
    padding: 0 0 6px;
    justify-content: stretch;
  }

  .web-connect-page.is-guest .web-connect-stage {
    padding: 0 0 6vh;
    justify-content: center;
  }

  .web-hero-card {
    flex: 1;
    justify-content: space-between;
    gap: 24px;
    padding: 0;
    border-radius: 0;
    background: transparent;
    border: 0;
    box-shadow: none;
    max-width: none;
  }

  .web-scanner-card.is-guest {
    margin: 0 auto 18px;
  }

  .web-hero-card.is-guest-only {
    flex: 0 0 auto;
    max-width: 440px;
    width: 100%;
    margin: 0 auto;
    justify-content: center;
    align-items: center;
    gap: 0;
  }

  .web-guest-hero {
    flex: 0 0 auto;
    min-height: 0;
    padding: 0;
  }

  .web-guest-halo {
    width: 228px;
    height: 228px;
  }

  .web-halo-glow,
  .web-halo-ring {
    width: 222px;
    height: 222px;
  }

  .web-halo-logo {
    width: 62px;
    height: 62px;
    border-radius: 17px;
  }

  .web-guest-title {
    margin: 14px 0 26px;
    font-size: 22px;
    font-weight: 600;
  }

  .web-hero-top {
    flex: 1;
    flex-direction: column-reverse;
    justify-content: center;
    align-items: center;
    gap: 24px;
  }

  .web-hero-code-row {
    flex: none;
    justify-content: center;
  }

  .web-code-axis {
    display: grid;
    grid-template-columns: 36px auto 36px;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }

  .web-code-spacer {
    display: block;
    width: 36px;
  }

  .web-code-axis .win-code-text {
    font-size: 27px;
    letter-spacing: 0.1em;
    text-align: center;
  }

  .web-hero-divider {
    display: none;
  }

  .web-hero-qr {
    width: 196px;
    height: 196px;
  }

  .web-hero-qr-surface {
    padding: 14px;
    background: var(--qr-light, #ffffff);
    border-radius: 22px;
    box-shadow: var(--win-hero-shadow);
  }

  .web-hero-qr-mark {
    width: 34px;
    height: 34px;
    border-radius: 8px;
    padding: 3px;
  }

  .web-hero-bottom {
    gap: 14px;
  }

  .web-input-capsule {
    height: 52px;
    border-radius: 999px;
    padding: 0 7px 0 16px;
    background: var(--win-card);
  }

  .web-input-field {
    font-size: 16px;
  }

  .web-inline-scan {
    width: 36px;
    height: 36px;
  }

  .web-inline-scan svg {
    width: 18px;
    height: 18px;
  }

  .web-capsule-submit {
    width: 38px;
    height: 38px;
    padding: 0;
    opacity: 1;
    background: var(--win-soft-hover);
    color: var(--win-ink-2);
  }

  .web-capsule-submit.is-ready {
    background: var(--win-accent);
    color: var(--win-on-accent);
    box-shadow: none;
  }

  .web-submit-label {
    display: none;
  }

  .web-signin-link {
    height: 40px;
    font-size: 14.5px;
  }

  :global(.web-keyboard-open) .web-connect-page.is-guest .web-connect-stage {
    padding-bottom: 0;
  }

  :global(.web-keyboard-open) .web-guest-hero {
    display: none;
  }

  :global(.web-keyboard-open) .web-hero-card.is-guest-only {
    justify-content: center;
  }
}

@media (max-width: 759px) and (max-height: 660px) {
  .web-connect-page.is-guest .web-connect-stage {
    padding-bottom: 2vh;
  }

  .web-guest-halo {
    width: 184px;
    height: 184px;
  }

  .web-halo-glow,
  .web-halo-ring {
    width: 178px;
    height: 178px;
  }

  .web-halo-logo {
    width: 52px;
    height: 52px;
    border-radius: 15px;
  }

  .web-guest-title {
    margin: 10px 0 18px;
    font-size: 20px;
  }
}

@media (min-width: 760px) and (max-height: 560px) {
  .web-guest-halo {
    width: 168px;
    height: 168px;
  }

  .web-halo-glow,
  .web-halo-ring {
    width: 162px;
    height: 162px;
  }

  .web-halo-logo {
    width: 48px;
    height: 48px;
    border-radius: 14px;
  }

  .web-guest-title {
    margin: 6px 0 18px;
    font-size: 20px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .web-halo-glow {
    animation: none;
  }

  .web-halo-ring {
    animation: none;
    opacity: 1;
  }

  .web-halo-ring.is-wave-1 {
    transform: scale(0.52);
    border-color: var(--win-halo-ring-inner);
  }

  .web-halo-ring.is-wave-2 {
    transform: scale(0.76);
    border-color: var(--win-halo-ring-mid);
  }

  .web-halo-ring.is-wave-3 {
    transform: scale(0.98);
    border-color: var(--win-halo-ring-outer);
  }
}
</style>
