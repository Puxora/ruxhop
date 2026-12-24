<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowRight, Copy, Link2, Loader2, QrCode, RefreshCw } from 'lucide-vue-next'
import QRCode from 'qrcode'
import type { Center, ConnectionInvite } from '../../account'
import { GRANT_REFRESH_LEAD, grantRetryDelay } from '../../composables/useDesktopGrants'
import { useCameraAvailability } from '../../composables/useCameraAvailability'
import { encodeConnectionCode, formatConnectionCode } from '../../utils/connectionCode'
import ModalSheet from '../ModalSheet.vue'
import Scanner from '../../Scanner.vue'

const props = defineProps<{
  center?: Center
  invite?: { ticket: string; code: string; until: number; url?: string; guest?: boolean }
  clock: number
  busy?: boolean
  ensureLanCode: (fresh?: boolean) => Promise<boolean>
  issueGrant: (fresh?: boolean) => Promise<ConnectionInvite>
  connect: (code: string) => Promise<boolean>
}>()

const emit = defineEmits<{
  leaveBlocked: []
  notify: [msg: string]
}>()

const { t, te } = useI18n()

const partnerCode = ref('')
const scanning = ref(false)
const cameraAvailable = useCameraAvailability()
const copied = ref(false)
const errorText = ref('')
const lanQr = ref('')
const lanLoading = ref(false)
const grantLoading = ref(false)
const grant = ref<ConnectionInvite & { qr: string }>()

let copyTimer = 0
let keepAliveTimer = 0
let grantTimer = 0
let failures = 0
let grantRequestSeq = 0
let unmounted = false

const isLoggedIn = computed(() => Boolean(props.center))
const isTemporary = computed(() => Boolean(props.center?.temporary))
const codeUnavailable = computed(() => Boolean(isTemporary.value || props.center?.blocked))
const loading = computed(() => (isLoggedIn.value ? grantLoading.value : lanLoading.value))
const invite = computed(() => (props.invite && !props.invite.guest && props.invite.until > props.clock ? props.invite : undefined))
const lanPayload = computed(() => {
  const value = invite.value
  return value?.url ? encodeConnectionCode(value.url, value.code) : value?.ticket
})
const currentGrant = computed(() => {
  if (!isLoggedIn.value || codeUnavailable.value) return undefined
  return grant.value && grant.value.expires > props.clock ? grant.value : undefined
})
const displayCode = computed(() => {
  return formatConnectionCode((isLoggedIn.value ? currentGrant.value?.code : invite.value?.code) || '')
})
const copyPayload = computed(() => {
  if (isLoggedIn.value) return grantLoading.value ? '' : currentGrant.value?.code || ''
  return invite.value?.code || ''
})
const qrUrl = computed(() => (isLoggedIn.value ? currentGrant.value?.qr : invite.value && lanQr.value))
const ready = computed(() => Boolean(partnerCode.value.trim()) && !props.busy)

function makeQr(payload: string) {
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
  window.clearTimeout(grantTimer)
  grantTimer = 0
}

function scheduleGrantRefresh(delay: number) {
  clearGrantTimer()
  grantTimer = window.setTimeout(() => {
    grantTimer = 0
    if (!document.hidden) void refreshGrant()
  }, delay)
}

async function refreshGrant(fresh = false) {
  const center = props.center
  if (!center || center.temporary || center.blocked || grantLoading.value || unmounted) return

  clearGrantTimer()
  const seq = ++grantRequestSeq
  grantLoading.value = true
  try {
    const next = await props.issueGrant(fresh)
    if (unmounted || seq !== grantRequestSeq) return
    const payload = encodeConnectionCode(center.url, next.code)
    const qr = await makeQr(payload)
    if (unmounted || seq !== grantRequestSeq) return
    const left = next.expires - Date.now() / 1000
    if (left <= 0) throw 'expired'

    grant.value = { ...next, qr }
    errorText.value = ''
    failures = 0
    scheduleGrantRefresh(Math.max(5_000, (left - GRANT_REFRESH_LEAD) * 1000))
  } catch (error) {
    if (unmounted || seq !== grantRequestSeq) return
    if (error !== 'centerConnect' || (grant.value?.expires ?? 0) <= props.clock) grant.value = undefined
    const delay = grantRetryDelay(error, failures++)
    if (delay === undefined) {
      const key = typeof error === 'string' ? 'error.' + error : ''
      errorText.value = t(key && te(key) ? key : 'codeRefreshFailed')
    } else {
      errorText.value = t('codeRefreshRetrying')
      scheduleGrantRefresh(delay)
    }
  } finally {
    if (seq === grantRequestSeq) grantLoading.value = false
  }
}

async function refreshLanCode(fresh: boolean, silent = false) {
  if (lanLoading.value) return
  lanLoading.value = true
  if (!silent) errorText.value = ''
  try {
    const ok = await props.ensureLanCode(fresh)
    if (unmounted || isLoggedIn.value) return
    if (!ok && (!silent || !invite.value?.code)) errorText.value = t('error.failed')
    else if (ok) errorText.value = ''
  } catch (error) {
    if (!unmounted && !isLoggedIn.value && (!silent || !invite.value?.code)) {
      errorText.value = t(te('error.' + error) ? 'error.' + error : 'error.failed')
    }
  } finally {
    lanLoading.value = false
  }
}

function regenerateCode() {
  if (isLoggedIn.value) {
    failures = 0
    void refreshGrant(true)
  } else {
    void refreshLanCode(true)
  }
}

function handleVisibilityChange() {
  if (document.hidden) return
  if (isLoggedIn.value) {
    if (!currentGrant.value || currentGrant.value.expires <= props.clock + GRANT_REFRESH_LEAD) {
      void refreshGrant()
    }
  } else {
    void refreshLanCode(false, Boolean(invite.value?.code))
  }
}

watch(cameraAvailable, (ok) => {
  if (!ok && scanning.value) scanning.value = false
})

watch(
  () => (isLoggedIn.value ? undefined : lanPayload.value),
  async (ticket) => {
    if (isLoggedIn.value) return
    lanQr.value = ''
    if (!ticket) {
      if (!errorText.value) void refreshLanCode(false)
      return
    }
    errorText.value = ''
    try {
      const qr = await makeQr(ticket)
      if (!unmounted && !isLoggedIn.value && lanPayload.value === ticket) lanQr.value = qr
    } catch {
      if (!unmounted && !isLoggedIn.value && lanPayload.value === ticket) {
        errorText.value = t('codeRefreshFailed')
      }
    }
  },
  { immediate: true },
)

watch(
  [() => props.center?.url, () => props.center?.account, () => props.center?.temporary, () => props.center?.blocked],
  () => {
    ++grantRequestSeq
    clearGrantTimer()
    grant.value = undefined
    grantLoading.value = false
    failures = 0
    errorText.value = ''
    if (isLoggedIn.value) void refreshGrant()
    else void refreshLanCode(false)
  },
)

onMounted(() => {
  if (isLoggedIn.value) void refreshGrant()
  else void refreshLanCode(false, Boolean(invite.value?.code))

  keepAliveTimer = window.setInterval(() => {
    if (!unmounted && !isLoggedIn.value && !document.hidden) void refreshLanCode(false, true)
  }, 120_000)
  document.addEventListener('visibilitychange', handleVisibilityChange)
  window.addEventListener('online', handleVisibilityChange)
})

onBeforeUnmount(() => {
  unmounted = true
  window.clearTimeout(copyTimer)
  window.clearInterval(keepAliveTimer)
  clearGrantTimer()
  document.removeEventListener('visibilitychange', handleVisibilityChange)
  window.removeEventListener('online', handleVisibilityChange)
})

async function handleCopy() {
  if (!copyPayload.value) return
  try {
    await navigator.clipboard.writeText(copyPayload.value)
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

async function submitPartner() {
  const value = partnerCode.value.trim()
  if (!value || props.busy) return
  if (await props.connect(value)) partnerCode.value = ''
}
</script>

<template>
  <section class="win-scroll win-code-page">
    <div class="win-page-head win-stagger-1">
      <h1 class="win-page-title">{{ t('connectHeading') }}</h1>
      <div class="win-code-head-right">
        <button
          v-if="!codeUnavailable"
          type="button"
          class="win-refresh-borderless"
          :title="t('refreshCode')"
          :aria-label="t('refreshCode')"
          :disabled="loading"
          @click="regenerateCode"
        >
          <RefreshCw :class="{ 'win-spin': loading }" />
        </button>
      </div>
    </div>

    <div class="win-code-stage win-stagger-2">
      <div class="win-hero-card">
        <div class="win-hero-top">
          <div class="win-hero-code-block">
            <template v-if="center?.blocked">
              <p class="win-code-note">{{ t('revoked') }}</p>
              <button type="button" class="win-soft-btn" :disabled="busy" @click="emit('leaveBlocked')">
                {{ t('localMode') }}
              </button>
            </template>
            <p v-else-if="isTemporary" class="win-code-note">{{ t('temporaryCodeBlocked') }}</p>
            <template v-else>
              <div v-if="displayCode" class="win-hero-code-row">
                <span class="win-code-text" @click="handleCopy">{{ displayCode }}</span>
                <button
                  type="button"
                  class="win-copy-borderless"
                  :aria-label="t('clipboardCopy')"
                  :title="t('clipboardCopy')"
                  :disabled="!copyPayload"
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
              <div v-else-if="loading || !errorText" class="win-code-loading" role="status">
                <Loader2 class="win-spin" aria-hidden="true" />
                <span>{{ t('codeRefreshing') }}</span>
              </div>
              <p v-if="errorText && !loading" class="win-code-note is-err" role="status">{{ errorText }}</p>
            </template>
          </div>

          <div v-if="!codeUnavailable" class="win-hero-qr" :class="{ 'is-pending': !qrUrl }">
            <template v-if="qrUrl">
              <div class="win-hero-qr-surface">
                <img :src="qrUrl" :alt="t('qr')" draggable="false" class="win-hero-qr-img" />
                <img src="/ruxhop.png" alt="" aria-hidden="true" draggable="false" class="win-hero-qr-mark" />
              </div>
            </template>
            <QrCode v-else :size="30" aria-hidden="true" />
          </div>
        </div>

        <div class="win-hero-divider" aria-hidden="true" />

        <form class="win-hero-form" @submit.prevent="submitPartner">
          <div class="win-hero-input-box" :class="{ 'is-filled': Boolean(partnerCode.trim()) }">
            <Link2 class="win-hero-input-icon" />
            <input
              v-model="partnerCode"
              type="text"
              inputmode="numeric"
              class="win-hero-input"
              :placeholder="t('connectPlaceholder')"
              :aria-label="t('connectPlaceholder')"
              autocomplete="off"
              spellcheck="false"
              maxlength="2048"
              :disabled="busy"
            />
            <button
              v-if="cameraAvailable"
              type="button"
              class="win-icon-ghost"
              :aria-label="t('scan')"
              :title="t('scan')"
              :disabled="busy"
              @click="scanning = true"
            >
              <QrCode aria-hidden="true" />
            </button>
          </div>

          <button
            type="submit"
            class="win-hero-cta"
            :class="{ 'is-ready': ready }"
            :disabled="!ready"
          >
            <Loader2 v-if="busy" class="win-spin" />
            <template v-else>
              <span>{{ t('connectAction') }}</span>
              <ArrowRight class="win-hero-arrow" />
            </template>
          </button>
        </form>
      </div>
    </div>
    <ModalSheet v-if="scanning" :title="t('scan')" @close="scanning = false">
      <Scanner
        class="w-full"
        @result="value => { scanning = false; partnerCode = value; void submitPartner() }"
        @error="() => { scanning = false; emit('notify', t('error.camera')) }"
      />
    </ModalSheet>
  </section>
</template>

<style scoped>
.win-code-page {
  display: flex;
  flex-direction: column;
  min-height: 100%;
  padding-left: clamp(22px, 3.6vw, 36px);
  padding-right: clamp(22px, 3.6vw, 36px);
  background: transparent;
}

.win-code-head-right {
  display: flex;
  align-items: center;
}

.win-refresh-borderless {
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

.win-refresh-borderless:hover:not(:disabled) {
  background: var(--win-soft);
  color: var(--win-ink);
}

.win-refresh-borderless:disabled {
  opacity: 0.45;
  cursor: default;
}

.win-refresh-borderless svg {
  width: 17px;
  height: 17px;
}

.win-code-stage {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 6px 0 34px;
}

.win-hero-card {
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

.win-hero-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: clamp(18px, 3vw, 32px);
  min-width: 0;
}

.win-hero-code-block {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 6px;
}

.win-hero-code-row {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.win-hero-code-row .win-code-text {
  font-size: clamp(22px, 2.9vw, 30px);
  letter-spacing: 0.08em;
  line-height: 1.15;
  padding: 0;
  white-space: nowrap;
  cursor: pointer;
}

.win-copy-borderless {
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

.win-copy-borderless:hover:not(:disabled) {
  background: var(--win-soft);
  color: var(--win-ink);
}

.win-copy-borderless:disabled {
  opacity: 0.4;
  cursor: default;
}

.win-copy-borderless svg {
  width: 17px;
  height: 17px;
}

.win-hero-divider {
  width: 100%;
  height: 1px;
  background: var(--win-line);
}

.win-hero-form {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
}

.win-hero-input-box {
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

.win-hero-input-box:focus-within {
  background: var(--win-input-focus);
  border-color: var(--win-line-strong);
  box-shadow: var(--win-focus-shadow);
}

.win-hero-input-icon {
  width: 16px;
  height: 16px;
  color: var(--win-ink-3);
  flex-shrink: 0;
}

.win-hero-input {
  flex: 1;
  min-width: 0;
  border: 0;
  background: transparent;
  color: var(--win-ink);
  font-size: 13.5px;
  outline: none;
}

.win-hero-input::placeholder {
  color: var(--win-ink-3);
}

.win-hero-cta {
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

.win-hero-cta.is-ready {
  background: var(--win-accent);
  color: var(--win-on-accent);
  box-shadow: var(--win-cta-accent-shadow);
  cursor: pointer;
}

.win-hero-cta.is-ready:hover {
  filter: brightness(1.04);
}

.win-hero-cta.is-ready:active {
  transform: scale(0.97);
}

.win-hero-cta svg {
  width: 15px;
  height: 15px;
}

.win-hero-qr {
  width: clamp(124px, 16vw, 144px);
  height: clamp(124px, 16vw, 144px);
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
}

.win-hero-qr.is-pending {
  border-radius: 16px;
  border: 1px dashed var(--win-line-strong);
  color: var(--win-ink-3);
}

.win-hero-qr-surface {
  position: relative;
  width: 100%;
  height: 100%;
  border-radius: 10px;
  overflow: hidden;
  display: flex;
  align-items: center;
  justify-content: center;
}

:root[data-theme='dark'] .win-hero-qr-surface {
  padding: 8px;
  background: var(--qr-light, #ffffff);
  border-radius: 16px;
}

.win-hero-qr-img {
  width: 100%;
  height: 100%;
  display: block;
}

.win-hero-qr-mark {
  position: absolute;
  width: 26px;
  height: 26px;
  border-radius: 7px;
  padding: 2px;
  background: var(--qr-light, #ffffff);
  box-shadow: 0 1px 4px rgba(15, 23, 42, 0.14);
}

.win-copy-ok {
  color: var(--win-online);
}

.win-code-loading {
  min-height: 36px;
  display: flex;
  align-items: center;
  gap: 8px;
  color: var(--win-ink-2);
  font-size: 13px;
}

.win-code-loading svg {
  width: 18px;
  height: 18px;
}

.win-code-note {
  margin: 0;
  font-size: 13px;
  color: var(--win-ink-2);
}

.win-code-note.is-err {
  color: var(--win-danger);
}

@media (max-width: 600px) {
  .win-hero-top {
    flex-direction: column-reverse;
    align-items: center;
    gap: 20px;
  }

  .win-hero-code-block {
    align-items: center;
  }
}
</style>
