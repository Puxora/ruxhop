<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowRight, Copy, Link2, Loader2, QrCode, RefreshCw, X } from 'lucide-vue-next'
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
  notify: [msg: string]
}>()

const { t, te } = useI18n()

const partnerCode = ref('')
const scanning = ref(false)
const copied = ref(false)
const loading = ref(false)
const errorText = ref('')
const qrUrl = ref('')
const nowSec = ref(Math.floor(Date.now() / 1000))

const grantFull = ref('')
const grantToken = ref('')
const grantExpires = ref(0)

let copyTimer = 0
let clockTimer = 0
let grantRequestSeq = 0

const isLoggedIn = computed(() => Boolean(props.center))
const isTemporary = computed(() => Boolean(props.center?.temporary))

const secondsLeft = computed(() => {
  if (!isLoggedIn.value || !grantExpires.value) return 0
  return Math.max(0, Math.ceil(grantExpires.value - nowSec.value))
})

const countdownText = computed(() => {
  const s = secondsLeft.value
  if (!s) return ''
  const mm = String(Math.floor(s / 60)).padStart(2, '0')
  const ss = String(s % 60).padStart(2, '0')
  return `${mm}:${ss}`
})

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
  qrUrl.value = await QRCode.toDataURL(payload, {
    width: 320,
    margin: 2,
    color: { dark, light },
  })
}

async function generateCode() {
  errorText.value = ''
  if (!isLoggedIn.value || isTemporary.value || !props.center) {
    grantFull.value = ''
    grantToken.value = ''
    grantExpires.value = 0
    qrUrl.value = ''
    return
  }
  const seq = ++grantRequestSeq
  loading.value = true
  try {
    const g = await props.issueGrant()
    if (seq !== grantRequestSeq) return
    const encoded = encodeGrant(props.center.url, g.token)
    grantFull.value = encoded
    grantToken.value = g.token
    grantExpires.value = g.expires
    await renderQr(encoded)
  } catch (e) {
    if (seq !== grantRequestSeq) return
    errorText.value = t(typeof e === 'string' && te('error.' + e) ? 'error.' + e : 'error.failed')
  } finally {
    if (seq === grantRequestSeq) loading.value = false
  }
}

watch(
  () => [props.center?.url, props.center?.account, props.center?.temporary] as const,
  () => {
    void generateCode()
  },
)

onMounted(() => {
  clockTimer = window.setInterval(() => {
    nowSec.value = Math.floor(Date.now() / 1000)
  }, 1000)
  if (isLoggedIn.value) {
    void generateCode()
  }
})

onBeforeUnmount(() => {
  window.clearTimeout(copyTimer)
  window.clearInterval(clockTimer)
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
        <span v-if="countdownText" class="win-code-ttl">{{ countdownText }}</span>
        <button
          type="button"
          class="win-icon-ghost is-sm"
          :title="t('refreshCode')"
          :aria-label="t('refreshCode')"
          :disabled="loading"
          @click="generateCode"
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
        <button type="submit" class="win-pill-cta" :class="{ 'is-ready': ready }" :disabled="!ready">
          <Loader2 v-if="busy" class="win-spin" />
          <template v-else>
            <span>{{ t('connectAction') }}</span>
            <ArrowRight />
          </template>
        </button>
      </div>
    </form>

    <p v-if="errorHint" class="web-connect-err" role="alert">{{ t(errorHint) }}</p>
  </section>
</template>

<style scoped>
.win-code-head-right {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.win-code-ttl {
  font-size: 12.5px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
  color: var(--win-ink-3);
}

.win-code-bento {
  padding: 26px 28px;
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
  gap: 10px;
}

.win-code-text {
  padding: 0;
  border: none;
  background: transparent;
  font-family: ui-monospace, 'SFMono-Regular', 'Cascadia Mono', Consolas, monospace;
  font-size: 30px;
  font-weight: 600;
  letter-spacing: 0.08em;
  color: var(--win-ink);
  cursor: pointer;
  line-height: 1.15;
  text-align: left;
  transition: opacity 140ms ease;
}

.win-code-text:hover {
  opacity: 0.72;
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
  color: var(--win-ok);
}

.win-qr-wrap {
  width: 112px;
  height: 112px;
  padding: 8px;
  border-radius: 16px;
  background: var(--qr-light, #ffffff);
  box-shadow: var(--win-card-shadow);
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
</style>
