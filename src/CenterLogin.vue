<script setup lang="ts">
import { ref, computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowLeft, LockKeyhole, QrCode } from 'lucide-vue-next'
import AppTooltip from './components/AppTooltip.vue'
import { decodeGrant, type Credentials } from './account'
import { getBrowserDeviceName } from './deviceName'
import Scanner from './Scanner.vue'

const props = defineProps<{
  desktop?: boolean
  hideBack?: boolean
  initialName?: string
  initialCode?: string
  submit: (data: Credentials) => Promise<void>
}>()

const emit = defineEmits<{ back: [] }>()
const { t, te } = useI18n()

const username = ref('')
const password = ref('')
const server = ref('')
const name = ref(
  props.initialName || (props.desktop ? t('defaultName') : getBrowserDeviceName()),
)
const nameTouched = ref(false)
const token = ref(props.initialCode || '')
const useCode = ref(!!props.initialCode)
const remember = ref(true)
const pending = ref(false)
const problem = ref('')
const scan = ref(false)

const parsed = computed(() => {
  try {
    return decodeGrant(token.value.trim())
  } catch {
    return undefined
  }
})

watch(
  () => props.initialName,
  (next) => {
    if (next && !nameTouched.value) {
      name.value = next
    }
  },
)

async function go() {
  if (pending.value) return
  problem.value = ''
  pending.value = true
  try {
    const url = props.desktop ? server.value.trim() : location.origin
    const base = { name: name.value.trim(), remember: remember.value, url }
    if (useCode.value) {
      const grant = decodeGrant(token.value.trim())
      if (!props.desktop && grant.url !== url) throw 'wrongServer'
      await props.submit({ ...base, ...grant, op: 'redeem' })
    } else {
      await props.submit({
        ...base,
        op: 'login',
        username: username.value.trim(),
        password: password.value,
      })
    }
    password.value = ''
    token.value = ''
  } catch (e) {
    problem.value = t(te('error.' + e) ? 'error.' + e : 'error.centerOffline')
  } finally {
    pending.value = false
  }
}
</script>

<template>
  <section class="centered-view">
    <form class="centered-card" @submit.prevent="go">
      <div class="login-head">
        <AppTooltip v-if="!hideBack" :content="t('back')">
          <button
            type="button"
            class="icon-btn"
            :disabled="pending"
            :aria-label="t('back')"
            @click="emit('back')"
          >
            <ArrowLeft />
          </button>
        </AppTooltip>
        <h1 class="page-title">{{ t(useCode ? 'fromCode' : 'signIn') }}</h1>
      </div>

      <label class="field-label">
        {{ t('myName') }}
        <input
          v-model="name"
          class="text-input"
          maxlength="30"
          required
          @input="nameTouched = true"
        />
      </label>

      <template v-if="useCode">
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
            required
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

      <button type="submit" class="btn btn-primary btn-block" :disabled="pending">
        <LockKeyhole />{{ t(pending ? 'connecting' : 'signIn') }}
      </button>

      <button
        type="button"
        class="btn btn-ghost btn-block"
        :disabled="pending"
        @click="
          () => {
            useCode = !useCode
            scan = false
            problem = ''
          }
        "
      >
        {{ t(useCode ? 'passwordLogin' : 'fromCode') }}
      </button>
    </form>
  </section>
</template>

<style scoped>
.login-head {
  display: flex;
  align-items: center;
  gap: 8px;
}
</style>
