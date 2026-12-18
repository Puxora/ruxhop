<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowRight, ChevronRight, Cloud, Copy, Link2, Loader2, QrCode, RefreshCw, X } from 'lucide-vue-next'
import QRCode from 'qrcode'
import { encodeGrant, type Center, type Grant } from '../../account'
import { formatGrantPreview } from '../../utils/connectionCode'
import Scanner from '../../Scanner.vue'

const props = defineProps<{
  center?: Center
  busy?: boolean
  errorHint?: string
  issueGrant: () => Promise<Grant>
}>()

const emit = defineEmits<{
  connect: [code: string]
  signIn: []
  notify: [msg: string]
}>()

const { t, te } = useI18n()

const partnerCode = ref('')
const scanning = ref(false)
const copied = ref(false)
const loading = ref(false)
const errorText = ref('')
const qrUrl = ref('')

const grantFull = ref('')
const grantToken = ref('')
const grantExpires = ref(0)

let copyTimer = 0
let grantRefreshTimer = 0
let grantRequestSeq = 0
let unmounted = false

const isLoggedIn = computed(() => Boolean(props.center))
const isTemporary = computed(() => Boolean(props.center?.temporary))

const displayCode = computed(() => (grantToken.value ? formatGrantPreview(grantToken.value) : ''))
const ready = computed(() => Boolean(partnerCode.value.trim()) && !props.busy)

async function renderQr(payload: string) {
  if (!payload) {
    qrUrl.value = ''
    return
  }
  const style = getComputedStyle(document.documentElement)
  const dark = style.getPropertyValue('--qr-dark').trim() || '#0f1115'
  const light = style.getPropertyValue('--qr-light').trim() || '#ffffff'
  const url = await QRCode.toDataURL(payload, {
    width: 360,
    margin: 1,
    errorCorrectionLevel: 'H',
    color: { dark, light },
  })
  if (!unmounted) qrUrl.value = url
}

function clearGrantTimer() {
  window.clearTimeout(grantRefreshTimer)
  grantRefreshTimer = 0
}

function scheduleGrantRefresh(expires: number) {
  clearGrantTimer()
  if (!expires || !isLoggedIn.value || isTemporary.value) return
  const nowSec = Math.floor(Date.now() / 1000)
  const delayMs = Math.max(5_000, (expires - nowSec - 10) * 1000)
  grantRefreshTimer = window.setTimeout(() => {
    if (unmounted || !isLoggedIn.value || isTemporary.value) return
    if (document.visibilityState === 'hidden') return
    void generateCode({ silent: true })
  }, delayMs)
}

async function generateCode(options: { silent?: boolean } = {}) {
  const silent = options.silent ?? false
  clearGrantTimer()
  if (!isLoggedIn.value || isTemporary.value || !props.center) {
    grantFull.value = ''
    grantToken.value = ''
    grantExpires.value = 0
    qrUrl.value = ''
    errorText.value = ''
    return
  }
  const seq = ++grantRequestSeq
  if (!silent) {
    errorText.value = ''
    loading.value = true
  }
  try {
    const g = await props.issueGrant()
    if (unmounted || seq !== grantRequestSeq) return
    const encoded = encodeGrant(props.center.url, g.token)
    grantFull.value = encoded
    grantToken.value = g.token
    grantExpires.value = g.expires
    errorText.value = ''
    await renderQr(encoded)
    scheduleGrantRefresh(g.expires)
  } catch (e) {
    if (unmounted || seq !== grantRequestSeq) return
    const expiredNow = !grantExpires.value || grantExpires.value <= Math.floor(Date.now() / 1000)
    if (!silent || expiredNow) {
      if (expiredNow) {
        grantFull.value = ''
        grantToken.value = ''
        grantExpires.value = 0
        qrUrl.value = ''
      }
      errorText.value = t(typeof e === 'string' && te('error.' + e) ? 'error.' + e : 'error.failed')
    }
  } finally {
    if (seq === grantRequestSeq) loading.value = false
  }
}

function handleVisibilityChange() {
  if (document.visibilityState !== 'visible' || !isLoggedIn.value || isTemporary.value) return
  const nowSec = Math.floor(Date.now() / 1000)
  if (!grantToken.value || grantExpires.value <= nowSec + 10) {
    void generateCode({ silent: Boolean(grantToken.value) })
  }
}

watch(
  [() => props.center?.url, () => props.center?.account, () => props.center?.temporary],
  () => {
    void generateCode({ silent: false })
  },
)

onMounted(() => {
  if (isLoggedIn.value) {
    void generateCode({ silent: false })
  }
  document.addEventListener('visibilitychange', handleVisibilityChange)
})

onBeforeUnmount(() => {
  unmounted = true
  window.clearTimeout(copyTimer)
  clearGrantTimer()
  document.removeEventListener('visibilitychange', handleVisibilityChange)
})

async function handleCopy() {
  if (!grantFull.value) return
  try {
    await navigator.clipboard.writeText(grantFull.value)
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
  <section class="win-scroll web-connect-page" :class="{ 'has-code': isLoggedIn && !isTemporary }">
    <div class="win-page-head win-stagger-1">
      <h1 class="win-page-title">{{ t('connectHeading') }}</h1>
      <div v-if="isLoggedIn && !isTemporary" class="web-code-head-right">
        <button
          type="button"
          class="web-refresh-borderless"
          :title="t('refreshCode')"
          :aria-label="t('refreshCode')"
          :disabled="loading"
          @click="generateCode({ silent: false })"
        >
          <RefreshCw :class="{ 'win-spin': loading }" />
        </button>
      </div>
    </div>

    <div v-if="scanning" class="web-scanner-card win-stagger-1">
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

    <div class="web-connect-stage win-stagger-2">
      <div class="web-hero-card" :class="{ 'is-guest-only': !isLoggedIn }">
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
            <div class="web-input-capsule" :class="{ 'is-filled': Boolean(partnerCode.trim()) }">
              <Link2 class="web-input-icon" />
              <input
                v-model="partnerCode"
                type="text"
                class="web-input-field"
                :placeholder="t('connectPeerPlaceholder')"
                :aria-label="t('connectPeerPlaceholder')"
                maxlength="2048"
                autocomplete="off"
                :disabled="busy"
              />
              <button
                type="submit"
                class="web-inline-submit"
                :class="{ 'is-ready': ready }"
                :aria-label="t('connectAction')"
                :disabled="!ready"
              >
                <Loader2 v-if="busy" class="win-spin" />
                <ArrowRight v-else />
              </button>
            </div>

            <button
              type="button"
              class="web-scan-square"
              :class="{ 'is-active': scanning }"
              :title="t('scan')"
              :aria-label="t('scan')"
              @click="scanning = !scanning"
            >
              <X v-if="scanning" />
              <QrCode v-else />
            </button>

            <button
              type="submit"
              class="web-desktop-cta"
              :class="{ 'is-ready': ready }"
              :disabled="!ready"
            >
              <Loader2 v-if="busy" class="win-spin" />
              <template v-else>
                <span>{{ t('connectAction') }}</span>
                <ArrowRight />
              </template>
            </button>
          </form>

          <button
            v-if="!isLoggedIn"
            type="button"
            class="web-signin-entry"
            @click="emit('signIn')"
          >
            <span class="web-signin-icon-tile" aria-hidden="true">
              <Cloud />
            </span>
            <span class="web-signin-label">{{ t('signIn') }}</span>
            <ChevronRight class="web-signin-chevron" />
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
  padding: 14px;
  margin-bottom: 16px;
  border-radius: 20px;
  background: var(--win-hero-card);
  border: 1px solid var(--win-line);
  display: flex;
  justify-content: center;
}

.web-connect-stage {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 6px 0 32px;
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

.web-hero-card.is-guest-only {
  max-width: 540px;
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
  gap: 14px;
  width: 100%;
}

.web-action-row {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
}

.web-input-capsule {
  flex: 1;
  min-width: 0;
  height: 46px;
  padding: 0 16px;
  border-radius: 999px;
  background: var(--win-input);
  border: 1px solid var(--win-line);
  display: flex;
  align-items: center;
  gap: 10px;
  transition: background 150ms ease, border-color 150ms ease, box-shadow 150ms ease;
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
}

.web-input-field {
  flex: 1;
  min-width: 0;
  border: 0;
  background: transparent;
  color: var(--win-ink);
  font-size: 13.5px;
  outline: none;
}

.web-input-field::placeholder {
  color: var(--win-ink-3);
}

.web-inline-submit {
  display: none;
}

.web-scan-square {
  width: 46px;
  height: 46px;
  border-radius: 14px;
  border: 1px solid var(--win-line);
  background: var(--win-input);
  color: var(--win-ink-2);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  cursor: pointer;
  transition: background 140ms ease, color 140ms ease;
}

.web-scan-square:hover,
.web-scan-square.is-active {
  background: var(--win-soft);
  color: var(--win-ink);
}

.web-scan-square svg {
  width: 18px;
  height: 18px;
}

.web-desktop-cta {
  height: 46px;
  padding: 0 22px;
  border-radius: 999px;
  border: 0;
  background: var(--win-soft);
  color: var(--win-ink-3);
  font-size: 13.5px;
  font-weight: 600;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  flex-shrink: 0;
  cursor: default;
  white-space: nowrap;
  transition: background 160ms ease, color 160ms ease, box-shadow 160ms ease, transform 120ms ease;
}

.web-desktop-cta.is-ready {
  background: var(--win-accent);
  color: var(--win-on-accent);
  box-shadow: var(--win-cta-accent-shadow);
  cursor: pointer;
}

.web-desktop-cta.is-ready:hover {
  filter: brightness(1.04);
}

.web-desktop-cta svg {
  width: 15px;
  height: 15px;
}

.web-signin-entry {
  width: 100%;
  padding: 12px 14px;
  border-radius: 16px;
  border: 1px solid var(--win-line);
  background: var(--win-input);
  color: var(--win-ink);
  display: flex;
  align-items: center;
  gap: 12px;
  cursor: pointer;
  text-align: left;
  transition: background 140ms ease;
}

.web-signin-entry:hover {
  background: var(--win-card-hover);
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

/* Mobile PWA (< 760px): v4 borderless upper QR + thumb-zone connect row */
@media (max-width: 759px) {
  .web-connect-page {
    background:
      radial-gradient(circle at 50% 34%, var(--win-accent-glow) 0%, transparent 56%),
      var(--win-canvas-bg);
  }

  .web-connect-stage {
    flex: 1;
    width: 100%;
    padding: 0 0 6px;
    justify-content: stretch;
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

  .web-hero-card.is-guest-only {
    justify-content: flex-end;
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
    gap: 12px;
  }

  .web-action-row {
    gap: 10px;
  }

  .web-input-capsule {
    height: 52px;
    border-radius: 18px;
    padding: 0 8px 0 16px;
    background: var(--win-card);
  }

  .web-inline-submit {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    border: 0;
    background: var(--win-soft);
    color: var(--win-ink-3);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    cursor: default;
    transition: background 150ms ease, color 150ms ease;
  }

  .web-inline-submit.is-ready {
    background: var(--win-accent);
    color: var(--win-on-accent);
    cursor: pointer;
  }

  .web-inline-submit svg {
    width: 16px;
    height: 16px;
  }

  .web-scan-square {
    width: 52px;
    height: 52px;
    border-radius: 18px;
    background: var(--win-card);
    color: var(--win-ink);
  }

  .web-desktop-cta {
    display: none;
  }

  .web-signin-entry {
    border-radius: 18px;
    background: var(--win-card);
  }
}
</style>
