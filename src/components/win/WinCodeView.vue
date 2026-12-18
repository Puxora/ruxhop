<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowRight, Copy, Link2, Loader2, QrCode, RefreshCw } from 'lucide-vue-next'
import QRCode from 'qrcode'
import { encodeGrant, type Center, type Grant } from '../../account'
import { formatGrantPreview, formatLanCode } from '../../utils/connectionCode'

const props = defineProps<{
  center?: Center
  invite?: { ticket: string; code: string; until: number }
  clock: number
  busy?: boolean
  ensureLanCode: (fresh?: boolean) => Promise<boolean>
  issueGrant: () => Promise<Grant>
}>()

const emit = defineEmits<{
  connect: [code: string]
  notify: [msg: string]
}>()

const { t, te } = useI18n()

const partnerCode = ref('')
const copied = ref(false)
const errorText = ref('')
const lanQr = ref('')
const lanLoading = ref(false)
const grantLoading = ref(false)
const grant = ref<{ token: string; payload: string; qr: string; expires: number }>()

const GRANT_REFRESH_LEAD = 20
const GRANT_RETRY_MIN = 5_000
const GRANT_RETRY_MAX = 30_000

let copyTimer = 0
let keepAliveTimer = 0
let grantTimer = 0
let grantRetryDelay = GRANT_RETRY_MIN
let grantRequestSeq = 0
let unmounted = false

const isLoggedIn = computed(() => Boolean(props.center))
const isTemporary = computed(() => Boolean(props.center?.temporary))
const loading = computed(() => isLoggedIn.value ? grantLoading.value : lanLoading.value)
const invite = computed(() => props.invite && props.invite.until > props.clock ? props.invite : undefined)
const currentGrant = computed(() => {
  if (!isLoggedIn.value || isTemporary.value) return undefined
  return grant.value && grant.value.expires > props.clock ? grant.value : undefined
})
const displayCode = computed(() => {
  if (isLoggedIn.value) return currentGrant.value ? formatGrantPreview(currentGrant.value.token) : ''
  return invite.value?.code ? formatLanCode(invite.value.code) : ''
})
const copyPayload = computed(() => {
  if (isLoggedIn.value) return grantLoading.value ? '' : currentGrant.value?.payload || ''
  return invite.value?.code || ''
})
const qrUrl = computed(() => isLoggedIn.value ? currentGrant.value?.qr : invite.value && lanQr.value)
const ready = computed(() => Boolean(partnerCode.value.trim()) && !props.busy)

function makeQr(payload: string) {
  const style = getComputedStyle(document.documentElement)
  const dark = style.getPropertyValue('--qr-dark').trim()
  const light = style.getPropertyValue('--qr-light').trim()
  return QRCode.toDataURL(payload, {
    width: 320,
    margin: 2,
    color: dark && light ? { dark, light } : undefined,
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

async function refreshGrant() {
  const center = props.center
  if (!center || center.temporary || center.blocked || grantLoading.value || unmounted) return

  clearGrantTimer()
  const seq = ++grantRequestSeq
  grantLoading.value = true
  try {
    const next = await props.issueGrant()
    if (unmounted || seq !== grantRequestSeq) return
    const payload = encodeGrant(center.url, next.token)
    const qr = await makeQr(payload)
    if (unmounted || seq !== grantRequestSeq) return
    const left = next.expires - Date.now() / 1000
    if (left <= 0) throw 'expired'

    grant.value = { token: next.token, payload, qr, expires: next.expires }
    errorText.value = ''
    grantRetryDelay = GRANT_RETRY_MIN
    scheduleGrantRefresh(Math.max(GRANT_RETRY_MIN, (left - GRANT_REFRESH_LEAD) * 1000))
  } catch (error) {
    if (unmounted || seq !== grantRequestSeq) return
    // Keep the previous grant only when the refresh did not reach the center.
    if (error !== 'centerConnect' || (grant.value?.expires ?? 0) <= props.clock) grant.value = undefined
    if (error === 'removed' || error === 'credentials' || error === 'clock') {
      errorText.value = t('codeRefreshFailed')
    } else {
      errorText.value = t('codeRefreshRetrying')
      scheduleGrantRefresh(grantRetryDelay)
      grantRetryDelay = Math.min(grantRetryDelay * 2, GRANT_RETRY_MAX)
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
    grantRetryDelay = GRANT_RETRY_MIN
    void refreshGrant()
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

watch(
  () => isLoggedIn.value ? undefined : invite.value?.ticket,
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
      if (!unmounted && !isLoggedIn.value && invite.value?.ticket === ticket) lanQr.value = qr
    } catch {
      if (!unmounted && !isLoggedIn.value && invite.value?.ticket === ticket) {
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
    grantRetryDelay = GRANT_RETRY_MIN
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
})

onBeforeUnmount(() => {
  unmounted = true
  window.clearTimeout(copyTimer)
  window.clearInterval(keepAliveTimer)
  clearGrantTimer()
  document.removeEventListener('visibilitychange', handleVisibilityChange)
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

function submitPartner() {
  const value = partnerCode.value.trim()
  if (!value || props.busy) return
  emit('connect', value)
  partnerCode.value = ''
}
</script>

<template>
  <section class="win-scroll">
    <div class="win-page-head win-stagger-1">
      <h1 class="win-page-title">{{ t('connectHeading') }}</h1>
      <div class="win-code-head-right">
        <button
          v-if="!isTemporary"
          type="button"
          class="win-icon-ghost is-sm"
          :title="t('refreshCode')"
          :aria-label="t('refreshCode')"
          :disabled="loading"
          @click="regenerateCode"
        >
          <RefreshCw :class="{ 'win-spin': loading }" />
        </button>
      </div>
    </div>

    <div class="win-bento win-code-bento win-stagger-2">
      <div class="win-code-left">
        <p v-if="isTemporary" class="win-code-note">{{ t('temporaryCodeBlocked') }}</p>
        <template v-else>
          <button
            v-if="displayCode"
            type="button"
            class="win-code-value-row"
            :aria-label="t('clipboardCopy')"
            :title="t('clipboardCopy')"
            :disabled="!copyPayload"
            @click="handleCopy"
          >
            <span class="win-code-text">{{ displayCode }}</span>
            <span class="win-icon-ghost" aria-hidden="true">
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
            </span>
          </button>
          <div v-else-if="loading || !errorText" class="win-code-loading" role="status">
            <Loader2 class="win-spin" aria-hidden="true" />
            <span>{{ t('codeRefreshing') }}</span>
          </div>
          <p v-if="errorText && !loading" class="win-code-note is-err" role="status">{{ errorText }}</p>
        </template>
      </div>

      <div v-if="!isTemporary" class="win-qr-wrap" :class="{ 'win-qr-pending': !qrUrl }">
        <img v-if="qrUrl" :src="qrUrl" :alt="t('qr')" draggable="false" />
        <QrCode v-else :size="30" aria-hidden="true" />
      </div>
    </div>

    <form class="win-code-form win-stagger-3" @submit.prevent="submitPartner">
      <div class="win-capsule" :class="{ 'is-filled': Boolean(partnerCode.trim()) }">
        <Link2 class="win-capsule-icon" />
        <input
          v-model="partnerCode"
          type="text"
          class="win-capsule-input"
          :placeholder="t('connectPlaceholder')"
          :aria-label="t('connectPlaceholder')"
          autocomplete="off"
          spellcheck="false"
          maxlength="2048"
          :disabled="busy"
        />
        <button type="submit" class="win-pill-cta" :class="{ 'is-ready': ready }" :disabled="!ready">
          <Loader2 v-if="busy" class="win-spin" />
          <template v-else>
            <span>{{ t('connectAction') }}</span>
            <ArrowRight class="win-arrow" />
          </template>
        </button>
      </div>
    </form>
  </section>
</template>

<style scoped>
.win-code-head-right {
  display: flex;
  align-items: center;
  gap: 6px;
}

.win-code-bento {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  min-height: 144px;
}

.win-code-left {
  display: flex;
  flex-direction: column;
  justify-content: center;
  min-width: 0;
}

.win-code-value-row {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
}

.win-code-value-row:disabled {
  cursor: default;
}

.win-qr-pending {
  background: transparent;
  border: 1px solid var(--win-line);
  box-shadow: none;
  color: var(--win-ink-3);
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

.win-code-form {
  margin-top: 22px;
}
</style>
