<script setup lang="ts">
import { ref, computed, onUnmounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { Copy, LogOut, QrCode, Check, Pencil, X } from 'lucide-vue-next'
import QRCode from 'qrcode'
import AppTooltip from './components/AppTooltip.vue'
import { encodeGrant, type Center, type Grant } from './account'
import { formatMiddleEllipsis } from './utils/format'

const props = defineProps<{
  center: Center
  me: string
  deviceId?: string
  issue: () => Promise<Grant>
  rename: (v: string) => Promise<void>
  logout: () => Promise<void>
  busy?: boolean
  initialGrant?: boolean
}>()

const { t, te } = useI18n()
const name = ref(props.me)
const qr = ref('')
const code = ref('')
const problem = ref('')
const copied = ref(false)
const idCopied = ref(false)
const pending = ref(false)
const editing = ref(false)
const confirming = ref(false)
const ttl = ref(0)
let timer = 0
let idCopyTimer = 0

const shortDeviceId = computed(() => (props.deviceId ? formatMiddleEllipsis(props.deviceId, 8, 8) : ''))

function clear() {
  window.clearInterval(timer)
  window.clearTimeout(idCopyTimer)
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
    margin: 2,
    color: {
      dark: theme.getPropertyValue('--qr-dark').trim(),
      light: theme.getPropertyValue('--qr-light').trim(),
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

async function copyDeviceId() {
  if (!props.deviceId) return
  try {
    await navigator.clipboard.writeText(props.deviceId)
    idCopied.value = true
    window.clearTimeout(idCopyTimer)
    idCopyTimer = window.setTimeout(() => {
      idCopied.value = false
    }, 1800)
  } catch {
    // Ignore clipboard rejection
  }
}

if (props.initialGrant) void perform(make)
</script>

<template>
  <div class="stack">
    <template v-if="qr">
      <div class="qr-frame">
        <img :alt="t('authorize')" :src="qr" />
      </div>
      <div class="grant-meta">{{ t('grantHint', { n: ttl }) }}</div>
      <button type="button" class="btn btn-primary btn-block" @click="perform(copy)">
        <Copy />{{ t(copied ? 'copied' : 'copyGrant') }}
      </button>
      <button type="button" class="btn btn-ghost btn-block" @click="clear">
        {{ t('back') }}
      </button>
    </template>

    <template v-else-if="confirming">
      <div class="confirm-text">{{ t('signOutConfirm') }}</div>
      <div class="btn-row">
        <button type="button" class="btn btn-secondary" @click="confirming = false">
          {{ t('cancel') }}
        </button>
        <button
          type="button"
          class="btn btn-danger"
          :disabled="pending || busy"
          @click="perform(logout)"
        >
          {{ t('signOut') }}
        </button>
      </div>
    </template>

    <template v-else>
      <div class="group-card">
        <div class="group-row">
          <div class="info">
            <span class="info-title">{{ center.account }}</span>
            <AppTooltip :content="center.url" only-when-truncated block>
              <span class="info-sub">{{ center.url }}</span>
            </AppTooltip>
          </div>
        </div>

        <form v-if="editing" class="group-row edit-row" @submit.prevent="perform(save)">
          <input
            v-model="name"
            class="text-input"
            :aria-label="t('myName')"
            maxlength="30"
            required
          />
          <AppTooltip :content="t('save')">
            <button
              type="submit"
              class="icon-btn is-primary"
              :aria-label="t('save')"
              :disabled="pending"
            >
              <Check />
            </button>
          </AppTooltip>
          <AppTooltip :content="t('cancel')">
            <button
              type="button"
              class="icon-btn"
              :aria-label="t('cancel')"
              :disabled="pending"
              @click="editing = false"
            >
              <X />
            </button>
          </AppTooltip>
        </form>

        <button
          v-else
          type="button"
          class="group-row"
          @click="
            () => {
              name = me
              editing = true
            }
          "
        >
          <div class="info">
            <span class="info-sub">{{ t('myName') }}</span>
            <span class="info-title">{{ me }}</span>
          </div>
          <Pencil class="row-trailing" />
        </button>

        <div v-if="deviceId" class="group-row device-id-row">
          <div class="info">
            <span class="info-sub">{{ t('deviceId') }}</span>
            <AppTooltip :content="deviceId" break-all>
              <span class="device-id-code">{{ shortDeviceId }}</span>
            </AppTooltip>
          </div>
          <AppTooltip :content="t(idCopied ? 'copied' : 'copyId')">
            <button
              type="button"
              class="icon-btn id-copy-btn"
              :class="{ 'is-copied': idCopied }"
              :aria-label="t('copyId')"
              @click="copyDeviceId"
            >
              <component :is="idCopied ? Check : Copy" />
            </button>
          </AppTooltip>
        </div>
      </div>

      <button
        v-if="!center.temporary"
        type="button"
        class="btn btn-primary btn-block"
        :disabled="pending"
        @click="perform(make)"
      >
        <QrCode />{{ t('authorize') }}
      </button>

      <button
        type="button"
        class="btn btn-ghost is-danger btn-block"
        :disabled="busy"
        @click="confirming = true"
      >
        <LogOut />{{ t('signOut') }}
      </button>
    </template>

    <p v-if="problem" class="banner is-danger" role="alert">{{ problem }}</p>
  </div>
</template>

<style scoped>
.grant-meta {
  text-align: center;
  font-size: 12.5px;
  color: var(--muted);
}

.confirm-text {
  text-align: center;
  font-size: 14.5px;
  font-weight: 560;
  color: var(--ink);
  padding: 6px 0;
}

.edit-row {
  gap: 6px;
}

.row-trailing {
  color: var(--muted);
}

.device-id-code {
  font-family: ui-monospace, 'Cascadia Mono', 'SF Mono', Menlo, Consolas, monospace;
  font-size: 12.5px;
  font-weight: 520;
  color: var(--ink-secondary);
  letter-spacing: 0.01em;
}
</style>
