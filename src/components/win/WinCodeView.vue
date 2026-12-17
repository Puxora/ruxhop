<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowRight, Copy, Link2, Loader2, RefreshCw } from 'lucide-vue-next'
import QRCode from 'qrcode'
import { encodeGrant, type Center, type Grant } from '../../account'
import { formatGrantPreview, formatLanCode } from '../../utils/connectionCode'

const props = defineProps<{
  center?: Center
  invite?: { ticket: string; code: string; until: number }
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
const loading = ref(false)
const errorText = ref('')
const qrUrl = ref('')

// Account grant local state
const grantFull = ref('')
const grantToken = ref('')
const grantExpires = ref(0)

let copyTimer = 0
let keepAliveTimer = 0
let grantRefreshTimer = 0
let grantRequestSeq = 0
let lanInFlight = false
let unmounted = false

const isLoggedIn = computed(() => Boolean(props.center))
const isTemporary = computed(() => Boolean(props.center?.temporary))

const displayCode = computed(() => {
  if (isLoggedIn.value) {
    return grantToken.value ? formatGrantPreview(grantToken.value) : ''
  }
  return props.invite?.code ? formatLanCode(props.invite.code) : ''
})

const copyPayload = computed(() => {
  if (isLoggedIn.value) return grantFull.value
  return props.invite?.code || ''
})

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
    width: 320,
    margin: 2,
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
    void generateCode({ fresh: true, silent: true })
  }, delayMs)
}

async function generateCode(options: { fresh?: boolean; silent?: boolean } = {}) {
  const fresh = options.fresh ?? true
  const silent = options.silent ?? false

  if (isLoggedIn.value) {
    clearGrantTimer()
    if (isTemporary.value || !props.center) {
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
        errorText.value = t(te('error.' + e) ? 'error.' + e : 'error.failed')
      }
    } finally {
      if (seq === grantRequestSeq) loading.value = false
    }
    return
  }

  if (lanInFlight) return
  lanInFlight = true
  if (!silent) {
    errorText.value = ''
    loading.value = true
  }
  try {
    const ok = await props.ensureLanCode(fresh)
    if (unmounted) return
    if (!ok && (!silent || !props.invite?.code)) {
      errorText.value = t('error.failed')
    } else if (ok) {
      errorText.value = ''
    }
  } catch (e) {
    if (!unmounted && (!silent || !props.invite?.code)) {
      errorText.value = t(te('error.' + e) ? 'error.' + e : 'error.failed')
    }
  } finally {
    lanInFlight = false
    loading.value = false
  }
}

function handleVisibilityChange() {
  if (document.visibilityState !== 'visible') return
  if (isLoggedIn.value) {
    if (isTemporary.value) return
    const nowSec = Math.floor(Date.now() / 1000)
    if (!grantToken.value || grantExpires.value <= nowSec + 10) {
      void generateCode({ fresh: true, silent: Boolean(grantToken.value) })
    }
    return
  }
  void generateCode({ fresh: false, silent: Boolean(props.invite?.code) })
}

watch(
  [() => isLoggedIn.value, () => props.invite?.ticket],
  async ([loggedIn, ticket]) => {
    if (loggedIn) return
    if (ticket) {
      errorText.value = ''
      await renderQr(ticket)
    } else {
      qrUrl.value = ''
      if (!lanInFlight && !errorText.value) {
        void generateCode({ fresh: false, silent: false })
      }
    }
  },
  { immediate: true },
)

watch(
  [() => props.center?.url, () => props.center?.account, () => props.center?.temporary],
  () => {
    void generateCode({ fresh: !isLoggedIn.value ? false : true, silent: false })
  },
)

onMounted(() => {
  if (isLoggedIn.value) {
    void generateCode({ fresh: true, silent: false })
  } else {
    void generateCode({ fresh: false, silent: Boolean(props.invite?.code) })
  }
  keepAliveTimer = window.setInterval(() => {
    if (unmounted || isLoggedIn.value || loading.value || document.visibilityState === 'hidden') {
      return
    }
    void generateCode({ fresh: false, silent: true })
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
          @click="generateCode({ fresh: true, silent: false })"
        >
          <RefreshCw :class="{ 'win-spin': loading }" />
        </button>
      </div>
    </div>

    <div class="win-bento win-code-bento win-stagger-2">
      <div class="win-code-left">
        <p v-if="isTemporary" class="win-code-note">{{ t('temporaryCodeBlocked') }}</p>
        <p v-else-if="errorText" class="win-code-note is-err">{{ errorText }}</p>
        <div v-else-if="displayCode" class="win-code-value-row">
          <button type="button" class="win-code-text" :title="t('clipboardCopy')" @click="handleCopy">
            {{ displayCode }}
          </button>
          <button
            type="button"
            class="win-icon-ghost"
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
        <div v-else class="win-code-loading">
          <Loader2 class="win-spin" />
        </div>
      </div>

      <div v-if="qrUrl && !isTemporary" class="win-qr-wrap">
        <img :src="qrUrl" :alt="t('qr')" draggable="false" />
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
}

.win-copy-ok {
  color: var(--win-online);
}

.win-code-loading {
  height: 36px;
  display: flex;
  align-items: center;
  color: var(--win-ink-3);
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
