<script setup lang="ts">
import { ref, computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowLeft, LockKeyhole, QrCode } from 'lucide-vue-next'
import { decodeGrant, type Credentials } from './account'
import Scanner from './Scanner.vue'
const props = defineProps<{
  desktop?: boolean
  initialName?: string
  initialCode?: string
  submit: (data: Credentials) => Promise<void>
}>()
const emit = defineEmits<{ back: [] }>()
const { t, te } = useI18n()
const username = ref(''),
  password = ref(''),
  server = ref(''),
  name = ref(props.initialName || t(props.desktop ? 'defaultName' : 'phone'))
const token = ref(props.initialCode || ''),
  useCode = ref(!!props.initialCode),
  remember = ref(!!props.desktop)
const pending = ref(false),
  problem = ref(''),
  scan = ref(false)
const parsed = computed(() => {
  try {
    return decodeGrant(token.value.trim())
  } catch {
    return undefined
  }
})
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
    } else
      await props.submit({
        ...base,
        op: 'login',
        username: username.value.trim(),
        password: password.value,
      })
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
  <section class="setup scroll">
    <form class="stack" @submit.prevent="go">
      <div class="flex items-center gap-2">
        <button
          type="button"
          class="icon"
          :disabled="pending"
          :title="t('back')"
          @click="emit('back')"
        >
          <ArrowLeft />
        </button>
        <h2>{{ t(useCode ? 'fromCode' : 'signIn') }}</h2>
      </div>
      <label>{{ t('myName') }}<input v-model="name" maxlength="30" required /></label>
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
        <div class="field">
          <input
            v-model="token"
            :placeholder="t('grantPaste')"
            required
            maxlength="2048"
            autocomplete="off"
          />
          <button
            v-if="!desktop"
            type="button"
            class="icon"
            :title="t('scan')"
            @click="scan = !scan"
          >
            <QrCode />
          </button>
        </div>
        <b v-if="parsed" class="break">{{ parsed.url }}</b>
      </template>
      <template v-else>
        <label v-if="desktop"
          >{{ t('server')
          }}<input v-model="server" type="url" :placeholder="t('serverExample')" required
        /></label>
        <label
          >{{ t('username')
          }}<input
            v-model="username"
            autocomplete="username"
            maxlength="64"
            autocapitalize="none"
            required
        /></label>
        <label
          >{{ t('password')
          }}<input
            v-model="password"
            type="password"
            required
            autocomplete="current-password"
            minlength="12"
            maxlength="256"
        /></label>
      </template>
      <button
        v-if="!desktop"
        type="button"
        class="switchrow"
        role="switch"
        :aria-checked="remember"
        @click="remember = !remember"
      >
        {{ t('remember') }}<span class="toggle" :class="{ on: remember }" />
      </button>
      <small v-if="!desktop && !remember">{{ t('oneHour') }}</small>
      <p v-if="problem" role="alert" class="danger">{{ problem }}</p>
      <button class="primary" :disabled="pending">
        <LockKeyhole />{{ t(pending ? 'connecting' : 'signIn') }}
      </button>
      <button
        type="button"
        class="link"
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
