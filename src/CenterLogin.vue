<script setup lang="ts">
import { ref, computed, watch, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowLeft, ArrowRight, LockKeyhole, QrCode, Server, Wifi } from 'lucide-vue-next'
import AppTooltip from './components/AppTooltip.vue'
import { decodeGrant, type Credentials, type Provider, type Grant } from './account'
import { getBrowserDeviceName } from './deviceName'
import Scanner from './Scanner.vue'
import BrowserLoginWait from './pool/BrowserLoginWait.vue'
import ProviderButtons from './pool/ProviderButtons.vue'
import { finishLogin, loginOptions, startLogin, takeIntent, useBrowserLogin } from './pool/oauth'

const props = defineProps<{
  desktop?: boolean
  hideBack?: boolean
  allowLocal?: boolean
  initialName?: string
  initialCode?: string
  submit: (data: Credentials) => Promise<void>
}>()
const emit = defineEmits<{ back: []; local: [] }>()
const { t, te } = useI18n()
type Page = 'connect' | 'options' | 'password' | 'code'
const configured = (import.meta.env.VITE_RUXHOP_PUBLIC_URL || '').trim()
const username = ref('')
const password = ref('')
const server = ref(props.desktop ? configured : location.origin)
const name = ref(props.initialName || (props.desktop ? t('defaultName') : getBrowserDeviceName()))
const nameTouched = ref(false)
const token = ref(props.initialCode || '')
const page = ref<Page>(token.value ? 'code' : server.value ? 'options' : 'connect')
const available = ref<Provider[]>([])
const remember = ref(true)
const pending = ref(false)
const problem = ref('')
const scan = ref(false)
const browser = useBrowserLogin()
const title = computed(() => t(page.value === 'code' ? 'fromCode' : 'signIn'))
const host = computed(() => {
  try { return new URL(server.value).host } catch { return '' }
})
const parsed = computed(() => {
  try { return decodeGrant(token.value.trim()) } catch { return undefined }
})
watch(() => props.initialName, next => {
  if (next && !nameTouched.value) name.value = next
})

function show(next: Page) {
  if (next === 'connect') available.value = []
  password.value = ''
  scan.value = false
  problem.value = ''
  page.value = next
}

function report(e: unknown) {
  problem.value = t(te('error.' + e) ? 'error.' + e : 'pool.loginFailed')
}

async function discover() {
  available.value = []
  if (props.desktop) {
    let url: URL
    try { url = new URL(server.value.trim()) } catch { throw 'address' }
    const loopback = url.protocol === 'http:' && ['localhost', '127.0.0.1', '[::1]'].includes(url.hostname)
    if ((!loopback && url.protocol !== 'https:') || url.pathname !== '/' || url.search || url.hash ||
        url.username || url.password || url.port === '0') throw 'address'
    server.value = url.origin
    // Local development centers can still use passwords. OAuth requires HTTPS.
    if (loopback) return show('password')
  }
  try {
    available.value = await loginOptions(!!props.desktop, server.value)
  } catch (e) {
    if (props.desktop) throw e
  }
  show(available.value.length ? 'options' : 'password')
}

async function redeem(url: string, token: string) {
  if (!props.desktop && url !== location.origin) throw 'wrongServer'
  await props.submit({ op: 'redeem', url, token, name: name.value.trim(), remember: remember.value })
}

onMounted(async () => {
  if (page.value !== 'options') return
  pending.value = true
  try {
    if (!props.desktop && new URLSearchParams(location.search).get('login') === 'web') {
      try {
        const intent = takeIntent()
        if (!intent.name || intent.link || intent.challenge) throw 'invalid'
        name.value = intent.name
        remember.value = intent.remember === true
        const result = await finishLogin<Grant & { provider: Provider }>()
        if (result.provider !== intent.provider || !result.token) throw 'invalid'
        await redeem(location.origin, result.token)
        return
      } catch (e) {
        history.replaceState(null, '', '/')
        await discover()
        report(e)
        return
      }
    }
    await discover()
  } catch (e) {
    show('connect')
    report(e)
  } finally {
    pending.value = false
  }
})

async function loginWith(provider: Provider) {
  if (pending.value) return
  if (!name.value.trim()) return report('name')
  pending.value = true
  problem.value = ''
  try {
    if (!props.desktop) {
      await startLogin({ provider, name: name.value.trim(), remember: remember.value })
      return
    }
    const result = await browser.authorize<Grant>(server.value, provider)
    await redeem(server.value, result.token)
  } catch (e) {
    if (e !== 'cancelled') report(e)
  } finally {
    pending.value = false
  }
}

async function go() {
  if (pending.value || page.value === 'options') return
  pending.value = true
  problem.value = ''
  try {
    if (page.value === 'connect') return await discover()
    if (page.value === 'code') {
      if (!parsed.value) throw 'invite'
      await redeem(parsed.value.url, parsed.value.token)
    } else {
      await props.submit({ op: 'login', url: server.value, name: name.value.trim(),
        remember: remember.value, username: username.value.trim(), password: password.value })
    }
    password.value = token.value = ''
  } catch (e) {
    report(e)
  } finally {
    pending.value = false
  }
}

function previous() {
  if (available.value.length) show('options')
  else if (props.desktop) show('connect')
  else if (page.value === 'code') {
    show('options')
    void discover().catch(report)
  } else show('password')
}
</script>

<template>
  <section class="centered-view">
    <form class="centered-card" @submit.prevent="go">
      <header class="login-head">
        <AppTooltip v-if="!hideBack" :content="t('back')">
          <button type="button" class="icon-btn" :aria-label="t('back')" @click="emit('back')">
            <ArrowLeft />
          </button>
        </AppTooltip>
        <img v-else src="/ruxhop.png" width="38" height="38" alt="" />
        <h1 class="page-title">{{ title }}</h1>
      </header>

      <BrowserLoginWait v-if="browser.state.waiting" :login="browser" />
      <template v-else>
        <label v-if="page === 'connect'" class="field-label">
          {{ t('server') }}
          <input v-model="server" class="text-input" type="url" :placeholder="t('serverExample')"
            autocomplete="url" required :disabled="pending" />
        </label>
        <button v-else-if="desktop && page !== 'code'" type="button" class="center-host"
          :disabled="pending" @click="show('connect')">
          <Server :size="16" /><span>{{ host }}</span>{{ t('auth.change') }}
        </button>
        <label v-if="page !== 'connect'" class="field-label">
          {{ t('myName') }}
          <input v-model="name" class="text-input" maxlength="30" required
            :disabled="pending" @input="nameTouched = true" />
        </label>
        <template v-if="page === 'code'">
          <Scanner
            v-if="scan"
            @result="
              ($event) => {
                token = $event
                scan = false
              }
            "
            @error="
              () => {
                problem = t('error.camera')
                scan = false
              }
            "
          />
          <div class="input-with-btn">
            <input
              v-model="token"
              class="text-input"
              :placeholder="t('grantPaste')"
              required
              maxlength="2048"
              autocomplete="off"
            />
            <AppTooltip v-if="!desktop" :content="t('scan')">
              <button
                type="button"
                class="icon-btn"
                :aria-label="t('scan')"
                @click="scan = !scan"
              >
                <QrCode />
              </button>
            </AppTooltip>
          </div>
          <div v-if="parsed" class="banner is-brand break">{{ parsed.url }}</div>
        </template>
        <template v-else-if="page === 'password'">
          <label class="field-label">
            {{ t('username') }}
            <input
              v-model="username"
              class="text-input"
              autocomplete="username"
              maxlength="64"
              autocapitalize="none"
              required
            />
          </label>
          <label class="field-label">
            {{ t('password') }}
            <input
              v-model="password"
              class="text-input"
              type="password"
              required
              autocomplete="current-password"
              minlength="12"
              maxlength="256"
            />
          </label>
        </template>

        <button
          v-if="!desktop"
          type="button"
          class="switch-row"
          role="switch"
          :aria-checked="remember"
          @click="remember = !remember"
        >
          <span>{{ t('remember') }}</span>
          <span class="toggle-track" :class="{ 'is-on': remember }" />
        </button>

        <div v-if="problem" role="alert" class="banner is-danger">{{ problem }}</div>
        <ProviderButtons v-if="page === 'options' && available.length" :available="available"
          :disabled="pending" @select="loginWith" />
        <p v-else-if="page === 'options'" role="status">{{ t('connecting') }}</p>
        <button v-else type="submit" class="btn btn-primary btn-block" :disabled="pending">
          <component :is="page === 'connect' ? ArrowRight : LockKeyhole" />
          {{ t(pending ? 'connecting' : page === 'connect' ? 'auth.continue' : 'signIn') }}
        </button>
        <div class="login-other">
          <button v-if="page === 'options' && available.length" type="button"
            class="btn btn-ghost" :disabled="pending" @click="show('password')">
            {{ t('passwordLogin') }}
          </button>
          <button v-if="page !== 'code'" type="button" class="btn btn-ghost"
            :disabled="pending" @click="show('code')"><QrCode />{{ t('fromCode') }}</button>
          <button v-if="page === 'code' || (page === 'password' && available.length)"
            type="button" class="btn btn-ghost" :disabled="pending" @click="previous">
            {{ t('auth.other') }}
          </button>
          <button v-if="desktop && allowLocal && ['connect','options'].includes(page)"
            type="button" class="btn btn-ghost" :disabled="pending" @click="emit('local')">
            <Wifi />{{ t('auth.lan') }}
          </button>
        </div>
      </template>
    </form>
  </section>
</template>

<style scoped>
.login-head, .center-host { display: flex; align-items: center; gap: 10px; }
.login-head { margin-bottom: 6px; }
.center-host { color: var(--brand-text); font-size: 13px; text-align: start; }
.center-host span { flex: 1; text-overflow: ellipsis; overflow: hidden; white-space: nowrap; color: var(--ink-secondary); }
.login-other { display: grid; gap: 4px; padding-top: 10px; border-top: 1px solid var(--line); }
</style>
