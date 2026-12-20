<script setup lang="ts">
import { ref, computed, watch, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowLeft,
  CheckCircle2,
  Eye,
  EyeOff,
  Globe,
  KeyRound,
  Laptop,
  Lock,
  QrCode,
  Server,
  User,
  Wifi,
  X,
} from 'lucide-vue-next'
import AppTooltip from './components/AppTooltip.vue'
import ProviderIcon from './components/ProviderIcon.vue'
import { decodeGrant, type Credentials, type Provider, type Grant } from './account'
import { getBrowserDeviceName } from './deviceName'
import { preferences } from './preferences'
import Scanner from './Scanner.vue'
import BrowserLoginWait from './pool/BrowserLoginWait.vue'
import { finishLogin, loginOptions, startLogin, takeIntent, useBrowserLogin } from './pool/oauth'
import { legacyProviders } from './pool/providers'

const props = defineProps<{
  desktop?: boolean
  hideBack?: boolean
  allowLocal?: boolean
  allowGuest?: boolean
  initialName?: string
  initialCode?: string
  submit: (data: Credentials) => Promise<void>
}>()
const emit = defineEmits<{ back: []; local: []; guest: [] }>()
const { t, te } = useI18n()

type Page = 'main' | 'code'

const configured = (import.meta.env.VITE_RUXHOP_PUBLIC_URL || '').trim()
const savedUrl =
  typeof localStorage !== 'undefined' ? (localStorage.getItem(preferences.centerUrl) || '').trim() : ''

const serverInput = ref<HTMLInputElement | null>(null)
const username = ref('')
const password = ref('')
const showPassword = ref(false)
const server = ref(props.desktop ? savedUrl || configured : location.origin)
const name = ref(props.initialName || (props.desktop ? t('defaultName') : getBrowserDeviceName()))
const nameTouched = ref(false)
const token = ref(props.initialCode || '')
const page = ref<Page>(token.value ? 'code' : 'main')
const displayedProviders = ref<Provider[]>(props.desktop ? [...legacyProviders] : [])
const remember = ref(true)
const pending = ref(false)
const problem = ref('')
const scan = ref(false)
const browser = useBrowserLogin()

const title = computed(() => t(page.value === 'code' ? 'fromCode' : 'signIn'))
const parsed = computed(() => {
  try {
    return decodeGrant(token.value.trim())
  } catch {
    return undefined
  }
})
const canSubmit = computed(() => {
  if (pending.value) return false
  if (page.value === 'code') return Boolean(token.value.trim())
  const hasServerOrName = props.desktop ? Boolean(server.value.trim()) : Boolean(name.value.trim())
  return hasServerOrName && Boolean(username.value.trim()) && Boolean(password.value)
})

watch(
  () => props.initialName,
  (next) => {
    if (next && !nameTouched.value) name.value = next
  },
)

function show(next: Page) {
  password.value = ''
  showPassword.value = false
  scan.value = false
  problem.value = ''
  page.value = next
}

function report(e: unknown) {
  problem.value = t(te('error.' + e) ? 'error.' + e : 'pool.loginFailed')
}

function normalizeServerUrl(raw: string): string {
  let url: URL
  try {
    url = new URL(raw.trim())
  } catch {
    throw 'address'
  }
  if (
    !['http:', 'https:'].includes(url.protocol) ||
    url.pathname !== '/' ||
    url.search ||
    url.hash ||
    url.username ||
    url.password ||
    url.port === '0'
  ) {
    throw 'address'
  }
  return url.origin
}

function rememberServer(origin: string) {
  if (!props.desktop || typeof localStorage === 'undefined') return
  localStorage.setItem(preferences.centerUrl, origin)
}

function resolvedDeviceName(): string {
  const value = name.value.trim() || props.initialName?.trim() || t('defaultName')
  if (!value) throw 'name'
  return value
}

async function redeem(url: string, grantToken: string) {
  if (!props.desktop && url !== location.origin) throw 'wrongServer'
  await props.submit({
    op: 'redeem',
    url,
    token: grantToken,
    name: resolvedDeviceName(),
    remember: remember.value,
  })
  rememberServer(url)
}

async function probeDesktopProviders() {
  if (!props.desktop || !server.value.trim()) return
  const address = server.value
  try {
    const enabled = await loginOptions(true, normalizeServerUrl(address))
    if (server.value === address) displayedProviders.value = enabled
  } catch {
    // Entering a new server must not retain options from the previous one.
    if (server.value === address) displayedProviders.value = [...legacyProviders]
  }
}

onMounted(async () => {
  if (props.desktop) return probeDesktopProviders()
  pending.value = true
  try {
    if (new URLSearchParams(location.search).get('login') === 'web') {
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
        report(e)
      }
    }
    displayedProviders.value = await loginOptions(false, location.origin).catch(() => [])
  } finally {
    pending.value = false
  }
})

async function loginWith(provider: Provider) {
  if (pending.value) return
  problem.value = ''
  if (props.desktop && !server.value.trim()) {
    report('address')
    serverInput.value?.focus()
    return
  }
  pending.value = true
  try {
    const deviceName = resolvedDeviceName()
    if (!props.desktop) {
      await startLogin({ provider, name: deviceName, remember: remember.value })
      return
    }
    const origin = normalizeServerUrl(server.value)
    server.value = origin
    rememberServer(origin)
    const enabled = await loginOptions(true, origin)
    if (!enabled.includes(provider)) {
      problem.value = t('auth.notEnabled')
      return
    }
    const result = await browser.authorize<Grant>(origin, provider)
    await redeem(origin, result.token)
  } catch (e) {
    if (e === 'address') serverInput.value?.focus()
    if (e !== 'cancelled') report(e)
  } finally {
    pending.value = false
  }
}

async function go() {
  if (pending.value) return
  pending.value = true
  problem.value = ''
  try {
    if (page.value === 'code') {
      if (!parsed.value) throw 'invite'
      await redeem(parsed.value.url, parsed.value.token)
    } else {
      const origin = props.desktop ? normalizeServerUrl(server.value) : location.origin
      if (props.desktop) {
        server.value = origin
        rememberServer(origin)
      }
      await props.submit({
        op: 'login',
        url: origin,
        name: resolvedDeviceName(),
        remember: remember.value,
        username: username.value.trim(),
        password: password.value,
      })
    }
    password.value = token.value = ''
  } catch (e) {
    if (e === 'address') serverInput.value?.focus()
    report(e)
  } finally {
    pending.value = false
  }
}
</script>

<template>
  <section class="login-canvas">
    <div class="login-stage">
      <div v-if="!hideBack" class="login-topbar">
        <AppTooltip :content="t('back')">
          <button type="button" class="icon-btn" :aria-label="t('back')" @click="emit('back')">
            <ArrowLeft />
          </button>
        </AppTooltip>
      </div>

      <form class="login-main" @submit.prevent="go">
        <header class="login-brand">
          <div class="login-logo-wrap">
            <img src="/ruxhop.png" width="56" height="56" alt="" class="login-logo" draggable="false" />
          </div>
          <div class="login-brand-copy">
            <h1 class="login-title">{{ title }}</h1>
            <p v-if="page === 'main'" class="login-tagline">{{ t('tagline') }}</p>
          </div>
        </header>

        <BrowserLoginWait v-if="browser.state.waiting" :login="browser" />
        <template v-else>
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
            <div class="login-group">
              <div v-if="!desktop" class="login-row">
                <Laptop class="login-row-icon" :size="15" />
                <input
                  v-model="name"
                  class="login-input"
                  :placeholder="t('myName')"
                  :aria-label="t('myName')"
                  maxlength="30"
                  required
                  :disabled="pending"
                  @input="nameTouched = true"
                />
              </div>
              <div class="login-row">
                <KeyRound class="login-row-icon" :size="15" />
                <input
                  v-model="token"
                  class="login-input"
                  :placeholder="t('grantPaste')"
                  :aria-label="t('grantPaste')"
                  required
                  maxlength="2048"
                  autocomplete="off"
                  :disabled="pending"
                />
                <button
                  v-if="token"
                  type="button"
                  class="login-row-action"
                  :aria-label="t('clearInput')"
                  @click="token = ''; problem = ''"
                >
                  <X :size="14" />
                </button>
                <AppTooltip v-if="!desktop" :content="t('scan')">
                  <button
                    type="button"
                    class="login-row-action"
                    :aria-label="t('scan')"
                    @click="scan = !scan"
                  >
                    <QrCode :size="15" />
                  </button>
                </AppTooltip>
              </div>
            </div>
            <div v-if="parsed" class="login-parsed">
              <CheckCircle2 :size="14" />
              <span class="break">{{ parsed.url }}</span>
            </div>
          </template>

          <template v-else>
            <div class="login-group">
              <div v-if="desktop" class="login-row">
                <Server class="login-row-icon" :size="15" />
                <input
                  ref="serverInput"
                  v-model="server"
                  @blur="probeDesktopProviders"
                  class="login-input"
                  type="url"
                  :placeholder="t('serverExample')"
                  :aria-label="t('server')"
                  autocomplete="url"
                  required
                  :disabled="pending"
                />
                <button
                  v-if="server && !pending"
                  type="button"
                  class="login-row-action"
                  :aria-label="t('clearInput')"
                  @click="server = ''; problem = ''"
                >
                  <X :size="14" />
                </button>
              </div>
              <div v-else class="login-row">
                <Laptop class="login-row-icon" :size="15" />
                <input
                  v-model="name"
                  class="login-input"
                  :placeholder="t('myName')"
                  :aria-label="t('myName')"
                  maxlength="30"
                  required
                  :disabled="pending"
                  @input="nameTouched = true"
                />
              </div>

              <div class="login-row">
                <User class="login-row-icon" :size="15" />
                <input
                  v-model="username"
                  class="login-input"
                  :placeholder="t('username')"
                  :aria-label="t('username')"
                  autocomplete="username"
                  maxlength="64"
                  autocapitalize="none"
                  required
                  :disabled="pending"
                />
              </div>

              <div class="login-row">
                <Lock class="login-row-icon" :size="15" />
                <input
                  v-model="password"
                  class="login-input"
                  :type="showPassword ? 'text' : 'password'"
                  :placeholder="t('password')"
                  :aria-label="t('password')"
                  required
                  autocomplete="current-password"
                  minlength="12"
                  maxlength="256"
                  :disabled="pending"
                />
                <button
                  type="button"
                  class="login-row-action"
                  :aria-label="t(showPassword ? 'hidePassword' : 'showPassword')"
                  @click="showPassword = !showPassword"
                >
                  <EyeOff v-if="showPassword" :size="15" />
                  <Eye v-else :size="15" />
                </button>
              </div>
            </div>
          </template>

          <button
            v-if="!desktop"
            type="button"
            class="switch-row login-remember"
            role="switch"
            :aria-checked="remember"
            @click="remember = !remember"
          >
            <span>{{ t('remember') }}</span>
            <span class="toggle-track" :class="{ 'is-on': remember }" />
          </button>

          <div v-if="problem" role="alert" class="banner is-danger">{{ problem }}</div>

          <button
            type="submit"
            class="btn btn-primary btn-block login-submit"
            :class="{ 'is-ready': canSubmit }"
            :disabled="pending"
          >
            <span>{{ t(pending ? 'connecting' : 'signIn') }}</span>
          </button>

          <template v-if="page === 'main' && displayedProviders.length">
            <div class="login-divider" aria-hidden="true">
              <span>{{ t('auth.orThirdParty') }}</span>
            </div>

            <div class="login-oauth-row">
              <button
                v-for="id in displayedProviders"
                :key="id"
                type="button"
                class="login-oauth-btn"
                :disabled="pending"
                @click="loginWith(id)"
              >
                <ProviderIcon :provider="id" :size="18" />
                <span>{{ t('auth.' + id) }}</span>
              </button>
            </div>
          </template>
        </template>
      </form>

      <div v-if="!browser.state.waiting" class="login-foot-links">
        <button
          type="button"
          class="login-foot-btn"
          :disabled="pending"
          @click="show(page === 'code' ? 'main' : 'code')"
        >
          <Lock v-if="page === 'code'" :size="13.5" />
          <QrCode v-else :size="13.5" />
          <span>{{ t(page === 'code' ? 'passwordLogin' : 'fromCode') }}</span>
        </button>

        <button
          v-if="desktop && allowLocal"
          type="button"
          class="login-foot-btn"
          :disabled="pending"
          @click="emit('local')"
        >
          <Wifi :size="13.5" />
          <span>{{ t('auth.lan') }}</span>
        </button>

        <button
          v-else-if="!desktop && allowGuest"
          type="button"
          class="login-foot-btn"
          :disabled="pending"
          @click="emit('guest')"
        >
          <Globe :size="13.5" />
          <span>{{ t('guestTitle') }}</span>
        </button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.login-canvas {
  position: relative;
  flex: 1 1 auto;
  min-height: 0;
  width: 100%;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  padding: 16px 24px 18px;
}

.login-stage {
  position: relative;
  z-index: 1;
  width: 100%;
  max-width: 356px;
  min-height: 100%;
  margin: 0 auto;
  display: flex;
  flex-direction: column;
  align-items: stretch;
}

.login-topbar {
  display: flex;
  align-items: center;
  margin-bottom: 4px;
}

.login-main {
  width: 100%;
  margin-top: auto;
  margin-bottom: auto;
  padding: 8px 0 12px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.login-brand {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  gap: 11px;
  margin-bottom: 6px;
}

.login-logo-wrap {
  position: relative;
  display: grid;
  place-items: center;
}

.login-logo-wrap::before {
  content: '';
  position: absolute;
  width: 184px;
  height: 184px;
  border-radius: 50%;
  pointer-events: none;
  background: radial-gradient(
    circle,
    rgba(var(--brand-rgb), 0.1) 0%,
    rgba(var(--brand-rgb), 0.03) 44%,
    transparent 70%
  );
}

.login-logo {
  position: relative;
  z-index: 1;
  border-radius: 15px;
  box-shadow: 0 8px 22px rgba(var(--brand-rgb), 0.22);
  flex-shrink: 0;
}

.login-brand-copy {
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.login-title {
  margin: 0;
  font-size: 21px;
  font-weight: 700;
  letter-spacing: -0.025em;
  line-height: 1.24;
  color: var(--ink);
}

.login-tagline {
  margin: 0;
  font-size: 12.5px;
  color: var(--muted);
}

.login-group {
  width: 100%;
  border-radius: 15px;
  background: var(--surface-elevated);
  box-shadow: var(--shadow-card);
  border: 1px solid var(--line);
  overflow: hidden;
  transition: border-color 160ms ease, box-shadow 160ms ease;
}

.login-group:focus-within {
  border-color: var(--line-strong);
}

.login-row {
  position: relative;
  display: flex;
  align-items: center;
  gap: 11px;
  height: 46px;
  padding: 0 13px;
}

.login-row + .login-row::before {
  content: '';
  position: absolute;
  top: 0;
  left: 40px;
  right: 0;
  height: 1px;
  background: var(--line);
}

.login-row-icon {
  color: var(--muted);
  flex-shrink: 0;
}

.login-input {
  flex: 1 1 auto;
  min-width: 0;
  height: 100%;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--ink);
  font-size: 13.5px;
  font-family: inherit;
}

.login-input::placeholder {
  color: var(--muted);
  opacity: 0.72;
}

.login-row-action {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 26px;
  height: 26px;
  border-radius: 8px;
  color: var(--muted);
  flex-shrink: 0;
  transition: background-color 140ms ease, color 140ms ease;
}

.login-row-action:hover {
  background: var(--surface-hover);
  color: var(--ink);
}

.login-parsed {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 4px;
  font-size: 12px;
  color: var(--success);
}

.login-remember {
  padding: 8px 13px;
  border-radius: 13px;
  background: var(--surface-elevated);
  border: 1px solid var(--line);
}

.login-submit {
  height: 45px;
  border-radius: 13px;
  font-size: 14.5px;
  font-weight: 600;
  letter-spacing: -0.01em;
  opacity: 0.72;
  transition: opacity 160ms ease, transform 160ms ease, background-color 160ms ease, box-shadow 160ms ease;
}

.login-submit.is-ready {
  opacity: 1;
}

.login-divider {
  display: flex;
  align-items: center;
  gap: 10px;
  color: var(--muted);
  font-size: 11.5px;
  font-weight: 500;
  margin: 2px 0;
}

.login-divider::before,
.login-divider::after {
  content: '';
  flex: 1 1 0;
  height: 1px;
  background: var(--line);
}

.login-oauth-row {
  display: grid;
  grid-auto-flow: column;
  grid-auto-columns: minmax(0, 1fr);
  gap: 10px;
}

.login-oauth-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  height: 44px;
  padding: 0 4px;
  border-radius: 13px;
  background: var(--surface-elevated);
  border: 1px solid var(--line-strong);
  box-shadow: var(--shadow-xs);
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 600;
  transition: background-color 150ms ease, border-color 150ms ease, transform 150ms ease;
}

.login-oauth-btn:hover:not(:disabled) {
  background: var(--surface-subtle);
  transform: translateY(-0.5px);
}

.login-oauth-btn:disabled {
  opacity: 0.55;
  cursor: default;
}

.login-foot-links {
  display: flex;
  align-items: center;
  justify-content: center;
  flex-wrap: wrap;
  gap: 4px 16px;
  padding-top: 6px;
}

.login-foot-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  height: 30px;
  padding: 0 10px;
  border-radius: 999px;
  font-size: 12.5px;
  font-weight: 500;
  color: var(--muted);
  transition: background-color 140ms ease, color 140ms ease;
}

.login-foot-btn:hover:not(:disabled) {
  background: var(--surface-hover);
  color: var(--ink-secondary);
}
</style>
