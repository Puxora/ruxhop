<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Copy, CheckCircle2, CircleAlert } from 'lucide-vue-next'
import QRCode from 'qrcode'
import { encodeGrant, type Grant, type Provider } from '../account'
import ProviderButtons from './ProviderButtons.vue'
import {
  finishLogin, loginOptions, readDesktopIntent, returnToClient, startLogin, takeIntent,
  type BrowserIntent,
} from './oauth'

const { t } = useI18n()
const screen = new URLSearchParams(location.search).get('login')
const available = ref<Provider[]>([])
const done = screen === 'returned' || screen === 'stopped'
const loading = ref(!done)
const message = ref('')
const grant = ref('')
const qr = ref('')
const copied = ref(false)
let timer: number

onMounted(async () => {
  if (done) return
  let intent: BrowserIntent | undefined
  try {
    if (screen === 'desktop') {
      intent = readDesktopIntent()
      await startLogin(intent)
      return
    }
    if (screen !== 'complete') {
      available.value = await loginOptions(false, location.origin)
      if (!available.value.length) message.value = t('auth.notEnabled')
      return
    }
    intent = takeIntent()
    if (intent.challenge) {
      const reply = await finishLogin<{ ticket: string; challenge: string }>()
      if (reply.challenge !== intent.challenge) throw 'invalid'
      returnToClient(intent, reply.ticket)
      return
    }
    const { token, expires } = await finishLogin<Grant>()
    if (!token) throw 'invalid'
    grant.value = encodeGrant(location.origin, token)
    const theme = getComputedStyle(document.documentElement)
    qr.value = await QRCode.toDataURL(grant.value, {
      width: 240, margin: 3,
      color: { dark: theme.getPropertyValue('--qr-dark').trim(), light: theme.getPropertyValue('--qr-light').trim() },
    })
    timer = window.setTimeout(() => {
      grant.value = qr.value = ''
      message.value = t('pool.expired')
    }, Math.max(0, expires * 1000 - Date.now()))
  } catch (error) {
    if (intent?.challenge) returnToClient(intent, error === 'cancelled' ? 'cancelled' : 'failed')
    message.value = t(error === 'cancelled' ? 'error.cancelled' : 'pool.loginFailed')
  } finally {
    loading.value = false
  }
})
onUnmounted(() => clearTimeout(timer))

async function signIn(provider: Provider) {
  loading.value = true
  try {
    await startLogin({ provider })
  } catch {
    message.value = t('pool.loginFailed')
    loading.value = false
  }
}

async function copy() {
  try {
    await navigator.clipboard.writeText(grant.value)
    copied.value = true
  } catch {
    message.value = t('pool.manualCopy')
  }
}
</script>

<template>
  <main class="centered-view login-portal">
    <section class="centered-card is-text-center">
      <img src="/ruxhop.png" width="44" height="44" alt="" />
      <h1 class="page-title">{{ t(grant ? 'pool.authorize' : 'title') }}</h1>
      <p v-if="done" role="status" class="portal-result">
        <component :is="screen === 'returned' ? CheckCircle2 : CircleAlert" :size="20" />
        {{ t(screen === 'returned' ? 'auth.returned' : 'auth.stopped') }}
      </p>
      <p v-else-if="message" role="alert" class="banner is-warn">{{ message }}</p>
      <p v-else-if="loading" role="status" class="info-sub">{{ t('connecting') }}</p>
      <template v-if="grant">
        <img v-if="qr" :src="qr" :alt="t('pool.authorize')" width="210" />
        <p class="info-sub">{{ t('pool.grantHelp') }}</p>
        <input class="text-input" :aria-label="t('pool.grant')" readonly :value="grant" />
        <button class="btn btn-primary btn-block" type="button" @click="copy">
          <Copy />{{ t(copied ? 'pool.copied' : 'pool.copyGrant') }}
        </button>
      </template>
      <ProviderButtons v-else-if="available.length" :available="available"
        :disabled="loading" @select="signIn" />
      <a v-else-if="message && !done" class="btn btn-secondary" href="/?login">{{ t('retry') }}</a>
    </section>
  </main>
</template>

<style scoped>
.login-portal { width: 100%; height: var(--app-height, 100dvh); background: var(--bg); color: var(--ink); overflow: auto; }
.login-portal img { margin-inline: auto; }
.portal-result { display: flex; align-items: center; justify-content: center; gap: 8px; color: var(--ink-secondary); }
</style>
