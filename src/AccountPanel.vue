<script setup lang="ts">
import { ref, onUnmounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { Copy, LogOut, QrCode, Check, Pencil } from 'lucide-vue-next'
import QRCode from 'qrcode'
import { encodeGrant, type Center, type Grant } from './account'
const props = defineProps<{
  center: Center
  me: string
  issue: () => Promise<Grant>
  rename: (v: string) => Promise<void>
  logout: () => Promise<void>
  busy?: boolean
  initialGrant?: boolean
}>()
const { t, te } = useI18n()
const name = ref(props.me),
  qr = ref(''),
  code = ref(''),
  problem = ref(''),
  copied = ref(false),
  pending = ref(false)
const editing = ref(false),
  confirming = ref(false),
  ttl = ref(0)
let timer = 0
function clear() {
  window.clearInterval(timer)
  code.value = qr.value = ''
  copied.value = false
}
onUnmounted(clear)
async function perform(fn: () => Promise<void>) {
  pending.value = true
  problem.value = ''
  try {
    await fn()
  } catch (e) {
    problem.value = t(te('error.' + e) ? 'error.' + e : 'error.failed')
  } finally {
    pending.value = false
  }
}
async function make() {
  const grant = await props.issue()
  const data = encodeGrant(props.center.url, grant.token)
  const theme = getComputedStyle(document.documentElement)
  qr.value = await QRCode.toDataURL(data, {
    width: 420,
    margin: 3,
    color: {
      dark: theme.getPropertyValue('--qr').trim(),
      light: theme.getPropertyValue('--paper').trim(),
    },
  })
  code.value = data
  const tick = () => {
    ttl.value = Math.max(0, grant.expires - Math.floor(Date.now() / 1000))
    if (!ttl.value) clear()
  }
  timer = window.setInterval(tick, 1000)
  tick()
}
async function save() {
  await props.rename(name.value.trim())
  editing.value = false
}
async function copy() {
  await navigator.clipboard.writeText(code.value)
  copied.value = true
}
if (props.initialGrant) void perform(make)
</script>
<template>
  <div class="stack">
    <template v-if="qr">
      <h2>{{ t('authorize') }}</h2>
      <img class="qr" :alt="t('authorize')" :src="qr" />
      <small>{{ t('grantHint', { n: ttl }) }}</small>
      <button class="primary" @click="perform(copy)">
        <Copy />{{ t(copied ? 'copied' : 'copyGrant') }}
      </button>
      <button class="link" @click="clear">{{ t('back') }}</button>
    </template>
    <template v-else-if="confirming">
      <h2>{{ t('signOutConfirm') }}</h2>
      <button class="secondary danger" :disabled="pending || busy" @click="perform(logout)">
        {{ t('signOut') }}
      </button>
      <button class="link" @click="confirming = false">{{ t('cancel') }}</button>
    </template>
    <template v-else>
      <div class="info">
        <b>{{ center.account }}</b><small>{{ center.url }}</small>
      </div>
      <form v-if="editing" class="flex gap-2 items-center" @submit.prevent="perform(save)">
        <input v-model="name" :aria-label="t('myName')" maxlength="30" required />
        <button class="icon" :title="t('save')" :disabled="pending"><Check /></button>
      </form>
      <button
        v-else
        class="switchrow"
        @click="
          () => {
            name = me
            editing = true
          }
        "
      >
        <b class="grow break">{{ me }}</b><Pencil />
      </button>
      <button v-if="!center.temporary" class="primary" :disabled="pending" @click="perform(make)">
        <QrCode />{{ t('authorize') }}
      </button>
      <button class="link danger" :disabled="busy" @click="confirming = true">
        <LogOut />{{ t('signOut') }}
      </button>
    </template>
    <p v-if="problem" class="danger" role="alert">{{ problem }}</p>
  </div>
</template>
