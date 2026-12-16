<script setup lang="ts">
import { ref, computed, watch, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowLeft, LockKeyhole, QrCode, Wifi } from 'lucide-vue-next'
import AppTooltip from './components/AppTooltip.vue'
import ProviderIcon from './components/ProviderIcon.vue'
import { decodeGrant, type Credentials, type Provider, type Grant } from './account'
import { getBrowserDeviceName } from './deviceName'
import { preferences } from './preferences'
import Scanner from './Scanner.vue'
import BrowserLoginWait from './pool/BrowserLoginWait.vue'
import { finishLogin, loginOptions, providers as ALL_PROVIDERS, startLogin, takeIntent, useBrowserLogin } from './pool/oauth'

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

type Page = 'main' | 'code'

const configured = (import.meta.env.VITE_RUXHOP_PUBLIC_URL || '').trim()
const savedUrl =
  typeof localStorage !== 'undefined' ? (localStorage.getItem(preferences.centerUrl) || '').trim() : ''

const username = ref('')
const password = ref('')
const server = ref(props.desktop ? savedUrl || configured : location.origin)
const name = ref(props.initialName || (props.desktop ? t('defaultName') : getBrowserDeviceName()))
const nameTouched = ref(false)
const token = ref(props.initialCode || '')
const page = ref<Page>(token.value ? 'code' : 'main')
const webAvailable = ref<Provider[]>([])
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
const displayedProviders = computed<Provider[]>(() =>
  props.desktop ? [...ALL_PROVIDERS] : webAvailable.value,
)

watch(
  () => props.initialName,
  (next) => {
    if (next && !nameTouched.value) name.value = next
  },
)

function show(next: Page) {
  password.value = ''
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

onMounted(async () => {
  if (props.desktop) return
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
    webAvailable.value = await loginOptions(false, location.origin).catch(() => [])
  } finally {
    pending.value = false
  }
})

async function loginWith(provider: Provider) {
  if (pending.value) return
  pending.value = true
  problem.value = ''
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
    report(e)
  } finally {
    pending.value = false
  }
}
</script>

<template>
  <section class="centered-view login-view">
    <div class="login-shell">
      <form class="login-card" @submit.prevent="go">
        <header class="login-head" :class="{ 'is-centered': hideBack }">
          <AppTooltip v-if="!hideBack" :content="t('back')">
            <button type="button" class="icon-btn" :aria-label="t('back')" @click="emit('back')">
              <ArrowLeft />
            </button>
          </AppTooltip>
          <img v-else src="/ruxhop.png" width="38" height="38" alt="" class="login-logo" />
          <h1 class="login-title">{{ title }}</h1>
        </header>

        <BrowserLoginWait v-if="browser.state.waiting" :login="browser" />
        <template v-else>
          <template v-if="page === 'code'">
            <label v-if="!desktop" class="field-label">
              {{ t('myName') }}
              <input
                v-model="name"
                class="text-input"
                maxlength="30"
                required
                :disabled="pending"
                @input="nameTouched = true"
              />
            </label>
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

          <template v-else>
            <label v-if="desktop" class="field-label">
              {{ t('server') }}
              <input
                v-model="server"
                class="text-input"
                type="url"
                :placeholder="t('serverExample')"
                autocomplete="url"
                required
                :disabled="pending"
              />
            </label>
            <label v-else class="field-label">
              {{ t('myName') }}
              <input
                v-model="name"
                class="text-input"
                maxlength="30"
                required
                :disabled="pending"
                @input="nameTouched = true"
              />
            </label>
            <label class="field-label">
              {{ t('username') }}
              <input
                v-model="username"
                class="text-input"
                autocomplete="username"
                maxlength="64"
                autocapitalize="none"
                required
                :disabled="pending"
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
                :disabled="pending"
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

          <button type="submit" class="btn btn-primary btn-block" :disabled="pending">
            <LockKeyhole />
            <span>{{ t(pending ? 'connecting' : 'signIn') }}</span>
          </button>

          <template v-if="page === 'main' && displayedProviders.length">
            <div class="login-divider" aria-hidden="true">
              <span>{{ t('auth.orThirdParty') }}</span>
            </div>

            <div class="btn-row">
              <button
                v-for="id in displayedProviders"
                :key="id"
                type="button"
                class="btn btn-secondary oauth-btn"
                :disabled="pending"
                @click="loginWith(id)"
              >
                <ProviderIcon :provider="id" :size="17" />
                <span>{{ t('auth.' + id) }}</span>
              </button>
            </div>
          </template>

          <div v-if="page === 'code'" class="login-code-back">
            <button
              type="button"
              class="btn btn-secondary btn-block"
              :disabled="pending"
              @click="show('main')"
            >
              {{ t('auth.other') }}
            </button>
          </div>
        </template>
      </form>

      <div v-if="!browser.state.waiting" class="login-foot-links">
        <button
          v-if="page !== 'code'"
          type="button"
          class="login-foot-btn"
          :disabled="pending"
          @click="show('code')"
        >
          <QrCode :size="14" />
          <span>{{ t('fromCode') }}</span>
        </button>

        <button
          v-if="desktop && allowLocal"
          type="button"
          class="login-foot-btn"
          :disabled="pending"
          @click="emit('local')"
        >
          <Wifi :size="14" />
          <span>{{ t('auth.lan') }}</span>
        </button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.login-view {
  padding-top: 10px;
  padding-bottom: 20px;
}

.login-shell {
  width: 100%;
  max-width: 396px;
  margin: auto;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
}

.login-card {
  width: 100%;
  padding: 20px 20px 18px;
  border-radius: var(--radius-lg);
  background: var(--surface-elevated);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.login-head {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 2px;
}

.login-head.is-centered {
  flex-direction: column;
  text-align: center;
  gap: 8px;
  margin-bottom: 2px;
}

.login-logo {
  border-radius: 10px;
  flex-shrink: 0;
}

.login-title {
  margin: 0;
  font-size: 18px;
  font-weight: 620;
  letter-spacing: -0.02em;
  line-height: 1.3;
  color: var(--ink);
}

.login-divider {
  display: flex;
  align-items: center;
  gap: 10px;
  color: var(--muted);
  font-size: 11.5px;
  font-weight: 500;
  margin-top: 2px;
}

.login-divider::before,
.login-divider::after {
  content: '';
  flex: 1 1 0;
  height: 1px;
  background: var(--line);
}

.oauth-btn {
  min-height: 38px;
  font-size: 13px;
  font-weight: 550;
}

.login-code-back {
  padding-top: 4px;
}

.login-foot-links {
  display: flex;
  align-items: center;
  justify-content: center;
  flex-wrap: wrap;
  gap: 6px 12px;
}

.login-foot-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  height: 30px;
  padding: 0 11px;
  border-radius: 999px;
  font-size: 12.5px;
  font-weight: 520;
  color: var(--muted);
}

.login-foot-btn:hover:not(:disabled) {
  background: var(--surface-hover);
  color: var(--ink-secondary);
}
</style>
