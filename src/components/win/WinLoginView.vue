<script lang="ts">
import type { Provider } from '../../account'
import { createDesktopLoginOptions } from '../../pool/desktopLoginOptions'
import { loginOptions } from '../../pool/oauth'
import { providers } from '../../pool/providers'

const providerOptions = createDesktopLoginOptions(providers, origin => loginOptions(true, origin))
</script>

<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Eye, EyeOff, Loader2, Lock, User } from 'lucide-vue-next'
import type { Credentials, Grant } from '../../account'
import { normalizeCenterUrl, useServiceConfig } from '../../composables/useServiceConfig'
import { useBrowserLogin } from '../../pool/oauth'
import BrowserLoginWait from '../../pool/BrowserLoginWait.vue'
import ProviderIcon from '../ProviderIcon.vue'

const props = defineProps<{
  deviceName: string
  submit: (data: Credentials) => Promise<void>
}>()

const emit = defineEmits<{
  openSettings: []
}>()

const { t, te } = useI18n()
const { serviceMode, activeCenterUrl } = useServiceConfig()
const browser = useBrowserLogin()
const REGISTRATION_RECOVERY_SECONDS = 120

const username = ref('')
const password = ref('')
const showPassword = ref(false)
const pending = ref<Provider | 'password' | null>(null)
const registering = ref(false)
const retryGrant = ref<{ provider: Provider; url: string; grant: Grant; until: number }>()
const problem = ref('')
const availableProviders = ref<Provider[]>([])

const isOfficial = computed(() => serviceMode.value === 'official')
const hasCustomServer = computed(() => Boolean(activeCenterUrl.value.trim()))
const canSubmitPassword = computed(
  () =>
    !pending.value &&
    hasCustomServer.value &&
    Boolean(username.value.trim()) &&
    Boolean(password.value),
)

let probeSeq = 0

async function probeProviders() {
  const seq = ++probeSeq
  if (!hasCustomServer.value) {
    availableProviders.value = []
    return
  }
  let origin: string
  try {
    origin = normalizeCenterUrl(activeCenterUrl.value)
  } catch {
    availableProviders.value = []
    return
  }
  availableProviders.value = providerOptions.initial(origin, isOfficial.value)
  try {
    const enabled = await providerOptions.refresh(origin)
    if (seq === probeSeq) availableProviders.value = enabled
  } catch {
    // Keep the last known options for this origin on transient network errors.
  }
}

watch(
  () => [serviceMode.value, activeCenterUrl.value] as const,
  () => {
    problem.value = ''
    retryGrant.value = undefined
    void probeProviders()
  },
  { immediate: true },
)

function report(e: unknown) {
  if (e === 'expired') {
    problem.value = t('pool.expired')
    return
  }
  const key = typeof e === 'string' && e !== 'failed' ? `error.${e}` : 'pool.loginFailed'
  problem.value = t(te(key) ? key : 'pool.loginFailed')
}

async function registerDevice(provider: Provider, url: string, grant: Grant) {
  registering.value = true
  retryGrant.value = undefined
  try {
    await props.submit({
      op: 'redeem',
      url,
      name: props.deviceName,
      remember: true,
      token: grant.token,
    })
  } catch (error) {
    if (error === 'registrationPending' || error === 'centerConnect') {
      const until = error === 'registrationPending' ? grant.expires + REGISTRATION_RECOVERY_SECONDS : grant.expires
      if (until > Date.now() / 1000) {
        retryGrant.value = { provider, url, grant, until }
        problem.value = t(error === 'registrationPending' ? 'error.registrationPending' : 'auth.registrationUnreachable')
      } else {
        problem.value = t('pool.expired')
      }
    } else if (error === 'centerTimeout') {
      problem.value = t('auth.registrationTimeout')
    } else if (error === 'credentials' || error === 'expired') {
      problem.value = t('pool.expired')
    } else if (error === 'centerOffline' || error === 'failed') {
      problem.value = t('auth.registrationFailed')
    } else {
      report(error)
    }
  } finally {
    registering.value = false
  }
}

async function retryRegistration() {
  const attempt = retryGrant.value
  if (pending.value || !attempt) return
  if (attempt.until <= Date.now() / 1000) {
    retryGrant.value = undefined
    problem.value = t('pool.expired')
    return
  }
  pending.value = attempt.provider
  problem.value = ''
  try {
    await registerDevice(attempt.provider, attempt.url, attempt.grant)
  } finally {
    pending.value = null
  }
}

async function loginWithProvider(provider: Provider) {
  if (pending.value) return
  retryGrant.value = undefined
  problem.value = ''
  if (!hasCustomServer.value) {
    problem.value = t('service.needServerUrl')
    return
  }
  pending.value = provider
  try {
    const origin = normalizeCenterUrl(activeCenterUrl.value)
    // The official portal checks the provider when it starts authorization.
    if (!isOfficial.value) {
      const enabled = await providerOptions.refresh(origin)
      if (!enabled.includes(provider)) {
        problem.value = t('auth.notEnabled')
        return
      }
    }
    const grant = await browser.authorize<Grant>(origin, provider)
    await registerDevice(provider, origin, grant)
  } catch (e) {
    if (e !== 'cancelled') report(e)
  } finally {
    pending.value = null
  }
}

async function loginWithPassword() {
  if (!canSubmitPassword.value) return
  pending.value = 'password'
  retryGrant.value = undefined
  problem.value = ''
  try {
    const origin = normalizeCenterUrl(activeCenterUrl.value)
    await props.submit({
      op: 'login',
      url: origin,
      name: props.deviceName,
      remember: true,
      username: username.value.trim(),
      password: password.value,
    })
    password.value = ''
  } catch (e) {
    report(e)
  } finally {
    pending.value = null
  }
}
</script>

<template>
  <section class="win-center-stage">
    <div class="win-login-inner win-stagger-1">
      <img src="/ruxhop.png" alt="" class="win-hero-logo" draggable="false" />
      <h1 class="win-hero-title">
        {{ isOfficial ? t('signInOfficialTitle') : t('signInSelfHostedTitle') }}
      </h1>

      <div v-if="browser.state.waiting" class="win-login-wait">
        <BrowserLoginWait :login="browser" />
      </div>

      <div v-else-if="isOfficial" class="win-login-stack">
        <p v-if="!availableProviders.length" class="win-login-err">{{ t('auth.notEnabled') }}</p>
        <button
          v-for="provider in availableProviders"
          :key="provider"
          type="button"
          class="win-soft-btn is-oauth"
          :class="{ 'is-pending': pending === provider }"
          :disabled="pending !== null"
          @click="loginWithProvider(provider)"
        >
          <Loader2 v-if="pending === provider" :size="18" class="win-spin" aria-hidden="true" />
          <ProviderIcon v-else :provider="provider" :size="18" />
          <span aria-live="polite">{{
            pending === provider
              ? t(registering ? 'auth.registeringDevice' : 'auth.connectingCenter')
              : t('continueWithProvider', { name: t(`auth.${provider}`) })
          }}</span>
        </button>
      </div>

      <div v-else-if="!hasCustomServer" class="win-login-missing">
        <p class="win-login-note">{{ t('service.needServerUrl') }}</p>
        <button type="button" class="win-pill-cta is-ready" @click="emit('openSettings')">
          {{ t('navSettings') }}
        </button>
      </div>

      <form v-else class="win-login-stack" @submit.prevent="loginWithPassword">
        <div class="win-soft-input">
          <User />
          <input
            v-model="username"
            type="text"
            :placeholder="t('username')"
            :aria-label="t('username')"
            autocomplete="username"
            :disabled="pending !== null"
          />
        </div>

        <div class="win-soft-input">
          <Lock />
          <input
            v-model="password"
            :type="showPassword ? 'text' : 'password'"
            :placeholder="t('password')"
            :aria-label="t('password')"
            autocomplete="current-password"
            :disabled="pending !== null"
          />
          <button
            type="button"
            class="win-icon-ghost is-sm"
            :aria-label="showPassword ? t('hidePassword') : t('showPassword')"
            @click="showPassword = !showPassword"
          >
            <EyeOff v-if="showPassword" />
            <Eye v-else />
          </button>
        </div>

        <button
          type="submit"
          class="win-pill-cta is-block"
          :class="{ 'is-ready': canSubmitPassword }"
          :disabled="!canSubmitPassword"
        >
          <Loader2 v-if="pending === 'password'" class="win-spin" />
          <span v-else>{{ t('signIn') }}</span>
        </button>

        <div class="win-login-oauth-slot">
          <Transition name="win-oauth-fade">
            <div v-if="availableProviders.length" class="win-login-oauth-row">
              <button
                v-for="provider in availableProviders"
                :key="provider"
                type="button"
                class="win-soft-btn win-login-oauth-mini"
                :aria-label="t('continueWithProvider', { name: t('auth.' + provider) })"
                :class="{ 'is-pending': pending === provider }"
                :disabled="pending !== null"
                @click="loginWithProvider(provider)"
              >
                <Loader2 v-if="pending === provider" :size="16" class="win-spin" aria-hidden="true" />
                <ProviderIcon v-else :provider="provider" :size="16" />
                <span>{{ t(`auth.${provider}`) }}</span>
              </button>
            </div>
          </Transition>
        </div>
      </form>

      <p v-if="problem" class="win-login-err" role="alert">{{ problem }}</p>
      <button v-if="retryGrant" class="win-soft-btn win-login-retry" type="button" @click="retryRegistration">
        {{ t('auth.retryRegistration') }}
      </button>
    </div>
  </section>
</template>

<style scoped>
.win-login-inner {
  width: 100%;
  max-width: 316px;
  display: flex;
  flex-direction: column;
  align-items: center;
}

.win-login-stack {
  width: 100%;
  margin-top: 28px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.win-soft-btn.is-pending:disabled {
  opacity: 1;
}

.win-login-wait {
  width: 100%;
  margin-top: 24px;
}

.win-login-missing {
  width: 100%;
  margin-top: 24px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 14px;
}

.win-login-note {
  margin: 0;
  font-size: 13px;
  color: var(--win-ink-2);
  text-align: center;
}

.win-login-oauth-slot {
  min-height: 46px;
  padding-top: 6px;
}

.win-login-oauth-row {
  display: grid;
  grid-auto-flow: column;
  grid-auto-columns: minmax(0, 1fr);
  gap: 10px;
}

.win-oauth-fade-enter-active,
.win-oauth-fade-leave-active {
  transition: opacity 150ms ease;
}

.win-oauth-fade-enter-from,
.win-oauth-fade-leave-to {
  opacity: 0;
}

.win-login-oauth-mini {
  padding-inline: 4px;
  gap: 5px;
  height: 40px;
  font-size: 12.5px;
}

.win-login-retry {
  margin-top: 12px;
}

.win-login-err {
  margin: 14px 0 0;
  font-size: 12.5px;
  color: var(--win-danger);
  text-align: center;
}
</style>
