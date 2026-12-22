<script lang="ts">
import type { Provider } from '../../account'

let cachedWebProviders: Provider[] | null = null
</script>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Eye, EyeOff, Loader2, Lock, User } from 'lucide-vue-next'
import type { Credentials } from '../../account'
import { isOfficialCenterUrl } from '../../composables/useServiceConfig'
import { loginOptions, startLogin } from '../../pool/oauth'
import { legacyProviders } from '../../pool/providers'
import ProviderIcon from '../ProviderIcon.vue'

const props = defineProps<{
  deviceName: string
  submit: (data: Credentials) => Promise<void>
  retryRegistration?: () => Promise<void>
}>()

const { t, te } = useI18n()

const origin = typeof location !== 'undefined' ? location.origin : ''
const isOfficial = computed(() => isOfficialCenterUrl(origin))

const username = ref('')
const password = ref('')
const showPassword = ref(false)
const pending = ref(false)
const problem = ref('')
const availableProviders = ref<Provider[]>(
  cachedWebProviders ?? (isOfficial.value ? [...legacyProviders] : []),
)

const canSubmitPassword = computed(
  () => !pending.value && Boolean(username.value.trim()) && Boolean(password.value),
)

onMounted(async () => {
  try {
    const enabled = await loginOptions(false, origin)
    cachedWebProviders = [...enabled]
    availableProviders.value = enabled
  } catch {
    if (!cachedWebProviders && !isOfficial.value) {
      availableProviders.value = []
    }
  }
})

function report(e: unknown) {
  problem.value = t(typeof e === 'string' && te('error.' + e) ? 'error.' + e : 'pool.loginFailed')
}

async function retry() {
  if (pending.value || !props.retryRegistration) return
  pending.value = true
  problem.value = ''
  try {
    await props.retryRegistration()
  } catch (e) {
    report(e)
  } finally {
    pending.value = false
  }
}

async function loginWithProvider(provider: Provider) {
  if (pending.value) return
  problem.value = ''
  pending.value = true
  try {
    await startLogin({
      provider,
      name: props.deviceName.trim() || t('defaultName'),
      remember: true,
    })
  } catch (e) {
    if (e !== 'cancelled') report(e)
    pending.value = false
  }
}

async function loginWithPassword() {
  if (!canSubmitPassword.value) return
  pending.value = true
  problem.value = ''
  try {
    await props.submit({
      op: 'login',
      url: origin,
      name: props.deviceName.trim() || t('defaultName'),
      remember: true,
      username: username.value.trim(),
      password: password.value,
    })
    password.value = ''
  } catch (e) {
    report(e)
  } finally {
    pending.value = false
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

      <div v-if="isOfficial" class="win-login-stack">
        <p v-if="!availableProviders.length" class="win-login-err">{{ t('auth.notEnabled') }}</p>
        <button
          v-for="provider in availableProviders"
          :key="provider"
          type="button"
          class="win-soft-btn is-oauth"
          :disabled="pending"
          @click="loginWithProvider(provider)"
        >
          <ProviderIcon :provider="provider" :size="18" />
          <span>{{ t('continueWithProvider', { name: t(`auth.${provider}`) }) }}</span>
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
            :disabled="pending"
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
            :disabled="pending"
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
          <Loader2 v-if="pending" class="win-spin" />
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
                :disabled="pending"
                @click="loginWithProvider(provider)"
              >
                <ProviderIcon :provider="provider" :size="16" />
                <span>{{ t(`auth.${provider}`) }}</span>
              </button>
            </div>
          </Transition>
        </div>
      </form>

      <button
        v-if="retryRegistration"
        type="button"
        class="win-soft-btn is-oauth win-retry-registration"
        :disabled="pending"
        @click="retry"
      >
        {{ t('retry') }}
      </button>
      <p v-if="problem" class="win-login-err" role="alert">{{ problem }}</p>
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

.win-retry-registration {
  margin-top: 12px;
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

.win-login-err {
  margin: 14px 0 0;
  font-size: 12.5px;
  color: var(--win-danger);
  text-align: center;
}
</style>
