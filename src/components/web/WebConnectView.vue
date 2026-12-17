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
  <section class="win-scroll">
    <div class="win-page-head win-stagger-1">
      <h1 class="win-page-title">{{ t('connectHeading') }}</h1>
      <div v-if="isLoggedIn && !isTemporary" class="win-code-head-right">
        <button
          type="button"
          class="win-icon-ghost is-sm"
          :title="t('refreshCode')"
          :aria-label="t('refreshCode')"
          :disabled="loading"
          @click="generateCode({ silent: false })"
        >
          <RefreshCw :class="{ 'win-spin': loading }" />
        </button>
      </div>
    </div>

    <!-- Signed-in Account Connection Code Bento -->
    <div v-if="isLoggedIn" class="win-bento win-code-bento web-code-bento win-stagger-1">
      <div class="win-code-left">
        <p v-if="isTemporary" class="win-code-note">{{ t('temporaryCodeBlocked') }}</p>
        <p v-else-if="errorText" class="win-code-note is-err">{{ errorText }}</p>
        <div v-else-if="displayCode" class="win-code-value-row web-code-value-row">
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

    <!-- Optional Inline QR Scanner -->
    <div v-if="scanning" class="win-bento web-scanner-bento win-stagger-1">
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

    <!-- Unified Connection Code Capsule -->
    <form class="win-code-form win-stagger-1" @submit.prevent="submitPartner">
      <div class="win-capsule" :class="{ 'is-filled': Boolean(partnerCode.trim()) }">
        <Link2 class="win-capsule-icon" />
        <input
          v-model="partnerCode"
          type="text"
          class="win-capsule-input"
          :placeholder="t('connectPeerPlaceholder')"
          :aria-label="t('connectPeerPlaceholder')"
          maxlength="2048"
          autocomplete="off"
          :disabled="busy"
        />
        <button
          type="button"
          class="win-icon-ghost is-sm web-scan-btn"
          :title="t('scan')"
          :aria-label="t('scan')"
          @click="scanning = !scanning"
        >
          <X v-if="scanning" />
          <QrCode v-else />
        </button>
        <button type="submit" class="win-pill-cta web-connect-cta" :class="{ 'is-ready': ready }" :disabled="!ready">
          <Loader2 v-if="busy" class="win-spin" />
          <template v-else>
            <span class="web-cta-text">{{ t('connectAction') }}</span>
            <ArrowRight />
          </template>
        </button>
      </div>
    </form>

    <button
      v-if="!isLoggedIn"
      type="button"
      class="web-mobile-signin-card win-stagger-2"
      @click="emit('signIn')"
    >
      <span class="web-signin-icon-tile" aria-hidden="true">
        <Cloud />
      </span>
      <span class="web-signin-label">{{ t('signIn') }}</span>
      <ChevronRight class="web-signin-chevron" />
    </button>

    <p v-if="errorHint" class="web-connect-err" role="alert">{{ t(errorHint) }}</p>
  </section>
</template>

<style scoped>
.win-code-head-right {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.win-code-bento {
  padding: 20px 24px;
  min-height: 144px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  margin-bottom: 18px;
}

.win-code-left {
  display: flex;
  flex-direction: column;
  gap: 10px;
  min-width: 0;
}

.win-code-value-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.win-code-text {
  padding: 4px 8px;
  margin-left: -8px;
  border: none;
  border-radius: 10px;
  background: transparent;
  font-family: ui-monospace, 'SFMono-Regular', 'Cascadia Mono', Consolas, monospace;
  font-size: 28px;
  font-weight: 600;
  letter-spacing: 0.08em;
  color: var(--win-ink);
  cursor: pointer;
  line-height: 1.15;
  text-align: left;
  transition: background 160ms ease, opacity 140ms ease;
}

.win-code-text:hover {
  background: var(--win-soft-hover);
}

.win-code-loading {
  height: 36px;
  display: flex;
  align-items: center;
  color: var(--win-ink-3);
}

.win-code-loading svg {
  width: 20px;
  height: 20px;
}

.win-code-note {
  margin: 0;
  font-size: 13px;
  color: var(--win-ink-2);
}

.win-code-note.is-err {
  color: var(--win-danger);
}

.win-copy-ok {
  color: var(--win-online);
}

.win-qr-wrap {
  width: 112px;
  height: 112px;
  padding: 8px;
  border-radius: 16px;
  background: var(--qr-light, #ffffff);
  box-shadow: var(--win-qr-shadow);
  flex-shrink: 0;
  display: grid;
  place-items: center;
}

.win-qr-wrap img {
  width: 100%;
  height: 100%;
  border-radius: 8px;
  display: block;
}

.web-scanner-bento {
  padding: 14px;
  margin-bottom: 16px;
  display: flex;
  justify-content: center;
}

.web-scan-btn {
  margin-right: 4px;
}

.win-code-form {
  width: 100%;
}

.web-connect-err {
  margin: 12px 4px 0;
  font-size: 12.5px;
  color: var(--win-danger);
}

@media (max-width: 640px) {
  .win-code-head-right .win-icon-ghost.is-sm {
    width: 36px;
    height: 36px;
    background: var(--win-card);
    border: 1px solid var(--win-line);
    color: var(--win-ink);
  }

  .web-code-bento {
    flex-direction: column-reverse;
    align-items: center;
    text-align: center;
    gap: 22px;
    padding: 26px 22px;
    border-radius: 24px;
  }

  .web-code-value-row {
    justify-content: center;
  }

  .win-code-text {
    margin-left: 0;
    font-size: 24px;
    letter-spacing: 0.08em;
    text-align: center;
  }

  .win-qr-wrap {
    width: 176px;
    height: 176px;
    padding: 14px;
    border-radius: 20px;
  }

  .win-capsule {
    height: 54px;
    border-radius: 18px;
    background: var(--win-card);
    padding: 0 8px 0 16px;
    gap: 10px;
  }

  .web-scan-btn {
    margin-right: 0;
    width: 36px;
    height: 36px;
    background: var(--win-soft);
    color: var(--win-ink);
  }

  .web-scan-btn svg {
    width: 17px;
    height: 17px;
  }

  .web-connect-cta {
    width: 36px;
    height: 36px;
    padding: 0;
    border-radius: 50%;
    background: var(--win-soft);
    color: var(--win-ink-3);
  }

  .web-connect-cta.is-ready {
    background: var(--win-accent);
    color: var(--on-brand);
    box-shadow: none;
  }

  .web-cta-text {
    display: none;
  }
}
</style>
