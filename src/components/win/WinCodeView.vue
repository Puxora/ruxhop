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
  clock: number
  busy?: boolean
  ensureLanCode: () => Promise<boolean>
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
let grantRequestSeq = 0

const isLoggedIn = computed(() => Boolean(props.center))
const isTemporary = computed(() => Boolean(props.center?.temporary))

const secondsLeft = computed(() => {
  const until = isLoggedIn.value ? grantExpires.value : props.invite?.until || 0
  if (!until) return 0
  return Math.max(0, Math.ceil(until - props.clock))
})

const countdownText = computed(() => {
  const s = secondsLeft.value
  if (!s) return ''
  const mm = String(Math.floor(s / 60)).padStart(2, '0')
  const ss = String(s % 60).padStart(2, '0')
  return `${mm}:${ss}`
})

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
  qrUrl.value = await QRCode.toDataURL(payload, {
    width: 320,
    margin: 2,
    color: { dark, light },
  })
}

async function generateCode() {
  errorText.value = ''
  if (isLoggedIn.value) {
    if (isTemporary.value || !props.center) {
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
      errorText.value = t(te('error.' + e) ? 'error.' + e : 'error.failed')
    } finally {
      if (seq === grantRequestSeq) loading.value = false
    }
    return
  }

  loading.value = true
  try {
    const ok = await props.ensureLanCode()
    if (!ok) {
      errorText.value = t('error.failed')
    }
  } catch (e) {
    errorText.value = t(te('error.' + e) ? 'error.' + e : 'error.failed')
  } finally {
    loading.value = false
  }
}

watch(
  () => [isLoggedIn.value, props.invite?.ticket] as const,
  async ([loggedIn, ticket]) => {
    if (!loggedIn) {
      await renderQr(ticket || '')
    }
  },
  { immediate: true },
)

watch(
  () => [props.center?.url, props.center?.account, props.center?.temporary] as const,
  () => {
    void generateCode()
  },
)

onMounted(() => {
  if (isLoggedIn.value) {
    void generateCode()
  } else if (!props.invite || props.invite.until <= props.clock) {
    void generateCode()
  }
})

onBeforeUnmount(() => {
  window.clearTimeout(copyTimer)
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
        <span v-if="countdownText" class="win-code-ttl">{{ countdownText }}</span>
        <button
          v-if="!isTemporary"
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

.win-code-ttl {
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  color: var(--win-ink-3);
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
