<script setup lang="ts">
import { ref, computed, onUnmounted } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  Check,
  ChevronRight,
  Copy,
  Cpu,
  Monitor,
  Pencil,
  QrCode,
  Server,
  UserRound,
  X,
} from 'lucide-vue-next'
import QRCode from 'qrcode'
import AppTooltip from './components/AppTooltip.vue'
import { encodeGrant, type Center, type Grant } from './account'
import { isOfficialCenterUrl } from './composables/useServiceConfig'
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
  inModal?: boolean
  useModalAuthorize?: boolean
  hideLogout?: boolean
}>()

const emit = defineEmits<{
  authorize: []
  close: []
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

const GENERATED_ACCOUNT_RE = /^user-[0-9a-f]{20}$/i

const shortDeviceId = computed(() => (props.deviceId ? formatMiddleEllipsis(props.deviceId, 6, 6) : ''))
const displayAccount = computed(() => {
  const handles = props.center.identities
  const primary = handles?.linuxdo?.trim() || handles?.github?.trim()
  if (primary) return primary
  if (GENERATED_ACCOUNT_RE.test(props.center.account)) {
    if (props.center.providers?.linuxdo) {
      return t('auth.providerAccount', { name: t('auth.linuxdo') })
    }
    if (props.center.providers?.github) {
      return t('auth.providerAccount', { name: t('auth.github') })
    }
  }
  return props.center.account
})
const displayHost = computed(() => {
  if (isOfficialCenterUrl(props.center.url)) {
    return t('service.official')
  }
  try {
    return new URL(props.center.url).host
  } catch {
    return props.center.url
  }
})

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

function handleAuthorize() {
  if (props.useModalAuthorize) {
    emit('authorize')
    return
  }
  void perform(make)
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
      <div class="grant-box" :class="{ 'is-card': !inModal }">
        <div class="qr-frame">
          <img :alt="t('authorize')" :src="qr" />
        </div>
        <div class="grant-meta">{{ t('grantHint', { n: ttl }) }}</div>
        <button
          v-if="inModal"
          type="button"
          class="btn btn-primary btn-block"
          @click="perform(copy)"
        >
          <Copy />{{ t(copied ? 'copied' : 'copyGrant') }}
        </button>
        <div v-else class="btn-row">
          <button type="button" class="btn btn-secondary" @click="clear">
            {{ t('back') }}
          </button>
          <button type="button" class="btn btn-primary" @click="perform(copy)">
            <Copy />{{ t(copied ? 'copied' : 'copyGrant') }}
          </button>
        </div>
      </div>
    </template>

    <template v-else-if="confirming">
      <div class="group-card confirm-card">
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
      </div>
    </template>

    <template v-else>
      <div class="group-card">
        <div class="group-row">
          <span class="settings-icon-tile is-brand" aria-hidden="true">
            <UserRound />
          </span>
          <div class="info">
            <span class="info-title">{{ t('accountLabel') }}</span>
          </div>
          <AppTooltip :content="displayAccount" only-when-truncated>
            <span class="row-value is-strong">{{ displayAccount }}</span>
          </AppTooltip>
        </div>

        <div class="group-row">
          <span class="settings-icon-tile" aria-hidden="true">
            <Server />
          </span>
          <div class="info">
            <span class="info-title">{{ t('centerServer') }}</span>
          </div>
          <AppTooltip :content="center.url">
            <span class="row-value is-host">{{ displayHost }}</span>
          </AppTooltip>
        </div>

        <form v-if="editing" class="group-row edit-row" @submit.prevent="perform(save)">
          <span class="settings-icon-tile" aria-hidden="true">
            <Monitor />
          </span>
          <input
            v-model="name"
            class="text-input edit-input"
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
          <span class="settings-icon-tile" aria-hidden="true">
            <Monitor />
          </span>
          <span class="info">
            <span class="info-title">{{ t('myName') }}</span>
          </span>
          <span class="row-value">{{ me }}</span>
          <Pencil class="row-trailing" :size="15" />
        </button>

        <div v-if="deviceId" class="group-row device-id-row">
          <span class="settings-icon-tile" aria-hidden="true">
            <Cpu />
          </span>
          <div class="info">
            <span class="info-title">{{ t('deviceId') }}</span>
          </div>
          <AppTooltip :content="deviceId" break-all>
            <span class="device-id-code">{{ shortDeviceId }}</span>
          </AppTooltip>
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

        <slot name="extra-rows" />

        <button
          v-if="!center.temporary"
          type="button"
          class="group-row authorize-row"
          :disabled="pending"
          @click="handleAuthorize"
        >
          <span class="settings-icon-tile" aria-hidden="true">
            <QrCode />
          </span>
          <span class="info">
            <span class="info-title">{{ t('authorize') }}</span>
          </span>
          <ChevronRight class="row-trailing" :size="16" />
        </button>
      </div>

      <button
        v-if="!hideLogout"
        type="button"
        class="btn btn-danger-soft btn-block"
        :disabled="busy"
        @click="confirming = true"
      >
        {{ t('signOut') }}
      </button>
    </template>

    <p v-if="problem" class="banner is-danger" role="alert">{{ problem }}</p>
  </div>
</template>

<style scoped>
.grant-box {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.grant-box.is-card {
  padding: 18px 16px 16px;
  border-radius: var(--radius);
  background: var(--surface-elevated);
  box-shadow: var(--shadow-card);
}

.grant-meta {
  text-align: center;
  font-size: 12.5px;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}

.confirm-card {
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.confirm-text {
  text-align: center;
  font-size: 14px;
  font-weight: 560;
  color: var(--ink);
}

.edit-row {
  gap: 8px;
}

.edit-input {
  flex: 1 1 0;
  min-width: 0;
  padding: 6px 10px;
  font-size: 13.5px;
}

.row-value {
  max-width: 210px;
  font-size: 13px;
  color: var(--ink-secondary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  flex-shrink: 0;
}

.row-value.is-strong {
  color: var(--ink);
  font-weight: 580;
}

.row-value.is-host {
  font-size: 12.5px;
  font-variant-numeric: tabular-nums;
}

.row-trailing {
  color: var(--muted);
  flex-shrink: 0;
}

.device-id-code {
  font-family: ui-monospace, 'Cascadia Mono', 'SF Mono', Menlo, Consolas, monospace;
  font-size: 12px;
  font-weight: 520;
  color: var(--ink-secondary);
  letter-spacing: 0.01em;
}

.authorize-row {
  border-top: 1px solid var(--line);
}
</style>
