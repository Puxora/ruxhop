<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ChevronRight,
  Clipboard,
  Download,
  ExternalLink,
  FolderOpen,
  Globe,
  Info,
  Keyboard,
  Languages,
  LogOut,
  Monitor,
  MousePointerClick,
  Palette,
  Power,
  RefreshCw,
} from 'lucide-vue-next'
import AutomationSettings from './AutomationSettings.vue'
import AccountPanel from '../AccountPanel.vue'
import AppTooltip from './AppTooltip.vue'
import HelpHint from './HelpHint.vue'
import ProviderIcon from './ProviderIcon.vue'
import ShortcutRecorder from './ShortcutRecorder.vue'
import SmoothSwitch, { type SwitchOption } from './SmoothSwitch.vue'
import PoolPreference from '../pool/PoolPreference.vue'
import IdentityLinks from '../pool/IdentityLinks.vue'
import { linkedProviders } from '../pool/providers'
import type { Center, ConnectionInvite, LinkProof } from '../account'
import type { UpdateInfo, UpdateState } from '../desktop'
import { useTheme, type ThemeMode } from '../theme'
import { formatMiddleEllipsis } from '../utils/format'

const props = defineProps<{
  center?: Center
  linkIdentity?: (proof: LinkProof) => Promise<void>
  updatePool?: (community: boolean) => Promise<void>
  me?: string
  id?: string
  host?: boolean
  internet?: boolean
  autoAll?: boolean
  clipboardSync?: boolean
  autostart?: boolean
  contextMenu?: boolean
  canContextMenu?: boolean
  wakeShortcut?: string
  wakeShortcutActive?: boolean
  autoUpdate?: boolean
  version?: string
  updateState?: UpdateState
  updateInfo?: UpdateInfo
  updateReady?: boolean
  inbox?: string
  busy?: boolean
  desktop?: boolean
  modalActions?: boolean
  hideGuestAccountCard?: boolean
  canLeaveGroup?: boolean
  issue?: () => Promise<ConnectionInvite>
  rename?: (v: string) => Promise<void>
  logout?: () => Promise<void>
}>()

const emit = defineEmits<{
  login: []
  authorize: []
  requestLogout: []
  requestLeaveGroup: []
  toggleNetwork: []
  toggleAutoAll: []
  toggleClipboardSync: []
  toggleAutostart: []
  toggleContextMenu: []
  updateShortcut: [value: string]
  pauseShortcut: [paused: boolean]
  toggleAutoUpdate: []
  checkUpdate: []
  openUpdate: []
  openRepo: []
  openInbox: []
}>()

const { t, te, locale } = useI18n()
const { mode, setTheme } = useTheme()
const confirmingLogout = ref(false)
const loggingOut = ref(false)
const logoutError = ref('')

const shortLocalId = computed(() => (props.id ? formatMiddleEllipsis(props.id, 6, 6) : ''))
const displayVersion = computed(() => {
  const raw = props.version || __APP_VERSION__
  return raw.startsWith('v') ? raw : `v${raw}`
})
const hasProviders = computed(
  () =>
    Boolean(
      props.center &&
        props.id &&
        props.linkIdentity &&
        !props.center.temporary &&
        !props.center.blocked &&
        linkedProviders(props.center.providers).length,
    ),
)

const themeOptions = computed<SwitchOption<ThemeMode>[]>(() => [
  { value: 'system', label: t('themeSystem') },
  { value: 'light', label: t('themeLight') },
  { value: 'dark', label: t('themeDark') },
])

const languageOptions = computed<SwitchOption[]>(() => [
  { value: 'zh-CN', label: t('langZh') },
  { value: 'en-US', label: t('langEn') },
])

function onThemeChange(value: string) {
  if (value === 'system' || value === 'light' || value === 'dark') {
    setTheme(value)
  }
}

function onLocaleChange(value: string) {
  if (value === 'zh-CN' || value === 'en-US') {
    locale.value = value
  }
}

function handleLogoutClick() {
  if (props.desktop || props.modalActions) {
    emit('requestLogout')
    return
  }
  confirmingLogout.value = true
}

async function performLogout() {
  if (!props.logout || loggingOut.value) return
  loggingOut.value = true
  logoutError.value = ''
  try {
    await props.logout()
    confirmingLogout.value = false
  } catch (e) {
    logoutError.value = t(te('error.' + e) ? 'error.' + e : 'error.failed')
  } finally {
    loggingOut.value = false
  }
}
</script>

<template>
  <div class="content-wrap settings-wrap">
    <template v-if="center && me && issue && rename && logout">
      <div class="section-bar">
        <span class="section-label">{{ t('accountSection') }}</span>
      </div>
      <AccountPanel
        :center="center"
        :me="me"
        :device-id="id"
        :issue="issue"
        :busy="busy"
        :rename="rename"
        :logout="logout"
        :use-modal-authorize="desktop || modalActions"
        hide-logout
        @authorize="$emit('authorize')"
      >
        <template v-if="hasProviders && id && linkIdentity" #extra-rows>
          <IdentityLinks
            :key="id + center.account + center.url"
            embedded
            :center="center"
            :device="id"
            :desktop="desktop"
            :busy="busy"
            :confirm="linkIdentity"
          />
        </template>
      </AccountPanel>
    </template>

    <template v-else-if="desktop && !hideGuestAccountCard && me && id">
      <div class="section-bar">
        <span class="section-label">{{ t('accountSection') }}</span>
      </div>
      <div class="group-card">
        <button type="button" class="group-row" @click="$emit('login')">
          <div class="device-avatar is-online">
            <Monitor />
          </div>
          <div class="info">
            <span class="info-title">{{ me }}</span>
            <AppTooltip :content="id" break-all>
              <span class="info-sub">{{ t(host ? 'groupOwner' : 'member') }} · {{ shortLocalId }}</span>
            </AppTooltip>
          </div>
          <span class="pill is-active">{{ t('signIn') }}</span>
          <ChevronRight class="settings-chevron" />
        </button>
      </div>
    </template>

    <div class="section-bar">
      <span class="section-label">{{ t('preferencesSection') }}</span>
    </div>

    <div class="group-card">
      <PoolPreference
        v-if="center?.pool && !center.temporary && updatePool"
        :pool="center.pool"
        :update="updatePool"
        :busy="busy"
      />
      <button
        v-if="autoAll !== undefined"
        type="button"
        class="group-row"
        role="switch"
        :aria-checked="autoAll"
        @click="$emit('toggleAutoAll')"
      >
        <span class="settings-icon-tile" aria-hidden="true">
          <Download />
        </span>
        <div class="info">
          <span class="info-title">{{ t('autoReceiveAll') }}</span>
        </div>
        <span class="toggle-track" :class="{ 'is-on': autoAll }" />
      </button>

      <button
        v-if="desktop && clipboardSync !== undefined"
        type="button"
        class="group-row"
        role="switch"
        :aria-checked="clipboardSync"
        :aria-description="t('clipboardSyncInfo')"
        @click="$emit('toggleClipboardSync')"
      >
        <span class="settings-icon-tile" aria-hidden="true">
          <Clipboard />
        </span>
        <div class="info">
          <div class="title-line">
            <span class="info-title">{{ t('clipboardSync') }}</span>
            <HelpHint :content="t('clipboardSyncInfo')" />
          </div>
        </div>
        <span class="toggle-track" :class="{ 'is-on': clipboardSync }" />
      </button>

      <button
        v-if="desktop && internet !== undefined"
        type="button"
        class="group-row"
        role="switch"
        :aria-checked="internet"
        :aria-description="t('networkInfo')"
        @click="$emit('toggleNetwork')"
      >
        <span class="settings-icon-tile" aria-hidden="true">
          <Globe />
        </span>
        <div class="info">
          <div class="title-line">
            <span class="info-title">{{ t('network') }}</span>
            <HelpHint :content="t('networkInfo')" />
          </div>
        </div>
        <span class="toggle-track" :class="{ 'is-on': internet }" />
      </button>

      <div class="group-row">
        <span class="settings-icon-tile" aria-hidden="true">
          <Palette />
        </span>
        <div class="info">
          <span class="info-title">{{ t('theme') }}</span>
        </div>
        <SmoothSwitch
          :model-value="mode"
          :options="themeOptions"
          :label="t('theme')"
          @update:model-value="onThemeChange"
        />
      </div>

      <div class="group-row">
        <span class="settings-icon-tile" aria-hidden="true">
          <Languages />
        </span>
        <div class="info">
          <span class="info-title">{{ t('language') }}</span>
        </div>
        <SmoothSwitch
          :model-value="locale"
          :options="languageOptions"
          :label="t('language')"
          @update:model-value="onLocaleChange"
        />
      </div>
    </div>

    <template v-if="desktop && (autostart !== undefined || canContextMenu || wakeShortcut !== undefined)">
      <div class="section-bar">
        <span class="section-label">{{ t('systemSection') }}</span>
      </div>

      <div class="group-card">
        <button
          v-if="autostart !== undefined"
          type="button"
          class="group-row"
          role="switch"
          :aria-checked="autostart"
          :aria-description="t('autostartInfo')"
          @click="$emit('toggleAutostart')"
        >
          <span class="settings-icon-tile" aria-hidden="true">
            <Power />
          </span>
          <div class="info">
            <div class="title-line">
              <span class="info-title">{{ t('autostart') }}</span>
              <HelpHint :content="t('autostartInfo')" />
            </div>
          </div>
          <span class="toggle-track" :class="{ 'is-on': autostart }" />
        </button>

        <button
          v-if="canContextMenu"
          type="button"
          class="group-row"
          role="switch"
          :aria-checked="Boolean(contextMenu)"
          :aria-description="t('contextMenuInfo')"
          @click="$emit('toggleContextMenu')"
        >
          <span class="settings-icon-tile" aria-hidden="true">
            <MousePointerClick />
          </span>
          <div class="info">
            <div class="title-line">
              <span class="info-title">{{ t('contextMenu') }}</span>
              <HelpHint :content="t('contextMenuInfo')" />
            </div>
          </div>
          <span class="toggle-track" :class="{ 'is-on': Boolean(contextMenu) }" />
        </button>

        <div v-if="wakeShortcut !== undefined" class="group-row">
          <span class="settings-icon-tile" aria-hidden="true">
            <Keyboard />
          </span>
          <div class="info">
            <div class="title-line">
              <span class="info-title">{{ t('wakeShortcut') }}</span>
              <HelpHint :content="t('wakeShortcutInfo')" />
            </div>
          </div>
          <ShortcutRecorder
            :model-value="wakeShortcut"
            :active="wakeShortcutActive"
            @change="$emit('updateShortcut', $event)"
            @recording-change="$emit('pauseShortcut', $event)"
          />
        </div>
      </div>
    </template>

    <AutomationSettings v-if="desktop" />

    <template v-if="desktop && inbox">
      <div class="section-bar">
        <span class="section-label">{{ t('storageSection') }}</span>
      </div>

      <div class="group-card">
        <button type="button" class="group-row" @click="$emit('openInbox')">
          <span class="settings-icon-tile" aria-hidden="true">
            <FolderOpen />
          </span>
          <div class="info">
            <span class="info-title">{{ t('inbox') }}</span>
            <AppTooltip :content="inbox" only-when-truncated align="start" class="info-sub-tip">
              <span class="info-sub">{{ inbox }}</span>
            </AppTooltip>
          </div>
          <ChevronRight class="settings-chevron" />
        </button>
      </div>
    </template>

    <div class="section-bar">
      <span class="section-label">{{ t('aboutSection') }}</span>
    </div>

    <div class="group-card">
      <div class="group-row" :class="{ 'is-update-row': updateState === 'available' }">
        <span
          class="settings-icon-tile"
          :class="{ 'is-update-tile': updateState === 'available' }"
          aria-hidden="true"
        >
          <Info />
          <span v-if="updateState === 'available'" class="tile-update-dot" />
        </span>
        <div class="info">
          <div class="version-line">
            <span class="info-title">{{ t('versionLabel') }}</span>
            <span class="version-badge">{{ displayVersion }}</span>
          </div>
          <span v-if="updateState === 'latest'" class="info-sub">
            {{ t('upToDate') }}
          </span>
        </div>

        <button
          v-if="desktop"
          type="button"
          class="update-action-btn"
          :class="{ 'is-available': updateState === 'available' }"
          :disabled="updateState === 'checking'"
          @click="updateState === 'available' ? $emit('openUpdate') : $emit('checkUpdate')"
        >
          <RefreshCw v-if="updateState !== 'available'" :class="{ 'is-spinning': updateState === 'checking' }" />
          <span>
            {{
              updateState === 'checking'
                ? t('checkingUpdate')
                : updateState === 'available' && updateInfo
                  ? t(updateReady ? 'updateReadyButton' : 'updateAvailable', { v: updateInfo.latest })
                  : t('checkUpdate')
            }}
          </span>
          <ChevronRight v-if="updateState === 'available'" class="update-btn-chevron" />
        </button>
      </div>

      <button
        v-if="desktop && autoUpdate !== undefined"
        type="button"
        class="group-row"
        role="switch"
        :aria-checked="autoUpdate"
        :aria-description="t('autoUpdateInfo')"
        @click="$emit('toggleAutoUpdate')"
      >
        <span class="settings-icon-tile" aria-hidden="true">
          <RefreshCw />
        </span>
        <div class="info">
          <div class="title-line">
            <span class="info-title">{{ t('autoUpdate') }}</span>
            <HelpHint :content="t('autoUpdateInfo')" />
          </div>
        </div>
        <span class="toggle-track" :class="{ 'is-on': autoUpdate }" />
      </button>

      <button type="button" class="group-row" @click="$emit('openRepo')">
        <span class="settings-icon-tile" aria-hidden="true">
          <ProviderIcon provider="github" :size="15" />
        </span>
        <div class="info">
          <span class="info-title">{{ t('githubRepo') }}</span>
        </div>
        <ExternalLink class="settings-chevron" />
      </button>
    </div>

    <div v-if="center && me && logout" class="group-card logout-card">
      <div v-if="confirmingLogout" class="logout-confirm">
        <span class="logout-confirm-text">{{ t('signOutConfirm') }}</span>
        <div class="btn-row">
          <button
            type="button"
            class="btn btn-secondary"
            :disabled="loggingOut"
            @click="confirmingLogout = false"
          >
            {{ t('cancel') }}
          </button>
          <button
            type="button"
            class="btn btn-danger"
            :disabled="loggingOut || busy"
            @click="performLogout"
          >
            {{ t(loggingOut ? 'signingOut' : 'signOut') }}
          </button>
        </div>
        <p v-if="logoutError" class="banner is-danger" role="alert">{{ logoutError }}</p>
      </div>

      <button
        v-else
        type="button"
        class="group-row logout-row"
        :disabled="busy"
        @click="handleLogoutClick"
      >
        <span class="settings-icon-tile is-danger" aria-hidden="true">
          <LogOut />
        </span>
        <span class="info">
          <span class="info-title danger-text">{{ t('signOut') }}</span>
        </span>
      </button>
    </div>

    <div v-else-if="canLeaveGroup" class="group-card logout-card">
      <button
        type="button"
        class="group-row logout-row"
        :disabled="busy"
        @click="emit('requestLeaveGroup')"
      >
        <span class="settings-icon-tile is-danger" aria-hidden="true">
          <LogOut />
        </span>
        <span class="info">
          <span class="info-title danger-text">{{ t('leaveGroup') }}</span>
        </span>
      </button>
    </div>
  </div>
</template>

<style scoped>
.settings-wrap {
  gap: 8px;
}

.settings-chevron {
  width: 15px;
  height: 15px;
  color: var(--muted);
  flex-shrink: 0;
}

.version-line,
.title-line {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  max-width: 100%;
}

.version-line {
  gap: 7px;
}

.info-sub-tip {
  align-self: flex-start;
  max-width: 100%;
}

.info-sub-tip :deep(.info-sub) {
  min-width: 0;
  max-width: 100%;
}

.version-badge {
  display: inline-flex;
  align-items: center;
  padding: 1px 7px;
  border-radius: 999px;
  background: var(--surface-subtle);
  color: var(--ink-secondary);
  font-size: 11px;
  font-weight: 580;
  font-variant-numeric: tabular-nums;
  line-height: 1.45;
}

.settings-icon-tile.is-update-tile {
  position: relative;
  background: var(--brand-soft);
  color: var(--brand-text);
}

.tile-update-dot {
  position: absolute;
  top: -2px;
  right: -2px;
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--brand);
  box-shadow: 0 0 0 2px var(--surface-elevated);
}

.update-action-btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 30px;
  padding: 0 12px;
  border-radius: 999px;
  background: var(--surface-subtle);
  color: var(--ink-secondary);
  font-size: 12.5px;
  font-weight: 560;
  font-variant-numeric: tabular-nums;
  flex-shrink: 0;
  white-space: nowrap;
  transition: background-color 150ms ease, color 150ms ease, transform 150ms ease, box-shadow 150ms ease;
}

.update-action-btn .lucide {
  width: 13px;
  height: 13px;
}

.update-btn-chevron {
  margin-right: -3px;
  opacity: 0.85;
}

.update-action-btn:hover:not(:disabled) {
  background: var(--surface-active);
  color: var(--ink);
}

.update-action-btn.is-available {
  background: var(--brand);
  color: var(--on-brand);
  box-shadow: var(--brand-shadow);
}

.update-action-btn.is-available:hover:not(:disabled) {
  background: var(--brand-hover);
  box-shadow: var(--brand-shadow-hover);
  transform: translateY(-0.5px);
}

.logout-card {
  margin-top: 6px;
}

.logout-row:hover:not(:disabled) {
  background: var(--danger-soft);
}

.logout-confirm {
  padding: 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.logout-confirm-text {
  font-size: 13.5px;
  font-weight: 560;
  color: var(--ink);
  text-align: center;
}

.logout-confirm .banner {
  margin: 0;
}

.is-spinning {
  animation: spin 0.9s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
