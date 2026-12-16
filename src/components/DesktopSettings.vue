<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ChevronRight,
  Clipboard,
  Download,
  ExternalLink,
  FolderOpen,
  Globe2,
  Info,
  Keyboard,
  Languages,
  Monitor,
  MousePointerClick,
  Palette,
  Power,
  RefreshCw,
} from 'lucide-vue-next'
import AutomationSettings from './AutomationSettings.vue'
import AccountPanel from '../AccountPanel.vue'
import AppTooltip from './AppTooltip.vue'
import ShortcutRecorder from './ShortcutRecorder.vue'
import SmoothSwitch, { type SwitchOption } from './SmoothSwitch.vue'
import PoolPreference from '../pool/PoolPreference.vue'
import IdentityLinks from '../pool/IdentityLinks.vue'
import type { Center, Grant, LinkProof } from '../account'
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
  inbox?: string
  busy?: boolean
  desktop?: boolean
  issue?: () => Promise<Grant>
  rename?: (v: string) => Promise<void>
  logout?: () => Promise<void>
}>()

defineEmits<{
  login: []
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

const { t, locale } = useI18n()
const { mode, setTheme } = useTheme()

const shortLocalId = computed(() => (props.id ? formatMiddleEllipsis(props.id, 6, 6) : ''))
const displayVersion = computed(() => {
  const raw = props.version || __APP_VERSION__
  return raw.startsWith('v') ? raw : `v${raw}`
})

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
</script>

<template>
  <div class="content-wrap">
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
      />
      <IdentityLinks
        v-if="id && linkIdentity && !center.temporary && !center.blocked && Object.keys(center.providers || {}).length"
        :key="id + center.account + center.url"
        :center="center" :device="id" :desktop="desktop" :busy="busy" :confirm="linkIdentity"
      />
    </template>

    <template v-else-if="desktop && me && id">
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
        <Download class="settings-icon" />
        <div class="info">
          <span class="info-title">{{ t('autoReceiveAll') }}</span>
        </div>
        <span class="toggle-track" :class="{ 'is-on': autoAll }" />
      </button>

      <AppTooltip v-if="desktop && clipboardSync !== undefined" :content="t('clipboardSyncInfo')" block>
        <button
          type="button"
          class="group-row"
          role="switch"
          :aria-checked="clipboardSync"
          @click="$emit('toggleClipboardSync')"
        >
          <Clipboard class="settings-icon" />
          <div class="info">
            <span class="info-title">{{ t('clipboardSync') }}</span>
          </div>
          <span class="toggle-track" :class="{ 'is-on': clipboardSync }" />
        </button>
      </AppTooltip>

      <AppTooltip v-if="desktop && internet !== undefined" :content="t('networkInfo')" block>
        <button
          type="button"
          class="group-row"
          role="switch"
          :aria-checked="internet"
          @click="$emit('toggleNetwork')"
        >
          <Globe2 class="settings-icon" />
          <div class="info">
            <span class="info-title">{{ t('network') }}</span>
          </div>
          <span class="toggle-track" :class="{ 'is-on': internet }" />
        </button>
      </AppTooltip>

      <div class="group-row">
        <Palette class="settings-icon" />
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
        <Languages class="settings-icon" />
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
        <AppTooltip v-if="autostart !== undefined" :content="t('autostartInfo')" block>
          <button
            type="button"
            class="group-row"
            role="switch"
            :aria-checked="autostart"
            @click="$emit('toggleAutostart')"
          >
            <Power class="settings-icon" />
            <div class="info">
              <span class="info-title">{{ t('autostart') }}</span>
            </div>
            <span class="toggle-track" :class="{ 'is-on': autostart }" />
          </button>
        </AppTooltip>

        <AppTooltip v-if="canContextMenu" :content="t('contextMenuInfo')" block>
          <button
            type="button"
            class="group-row"
            role="switch"
            :aria-checked="Boolean(contextMenu)"
            @click="$emit('toggleContextMenu')"
          >
            <MousePointerClick class="settings-icon" />
            <div class="info">
              <span class="info-title">{{ t('contextMenu') }}</span>
            </div>
            <span class="toggle-track" :class="{ 'is-on': Boolean(contextMenu) }" />
          </button>
        </AppTooltip>

        <AppTooltip v-if="wakeShortcut !== undefined" :content="t('wakeShortcutInfo')" block>
          <div class="group-row">
            <Keyboard class="settings-icon" />
            <div class="info">
              <span class="info-title">{{ t('wakeShortcut') }}</span>
            </div>
            <ShortcutRecorder
              :model-value="wakeShortcut"
              :active="wakeShortcutActive"
              @change="$emit('updateShortcut', $event)"
              @recording-change="$emit('pauseShortcut', $event)"
            />
          </div>
        </AppTooltip>
      </div>
    </template>

    <AutomationSettings v-if="desktop" />

    <template v-if="desktop && inbox">
      <div class="section-bar">
        <span class="section-label">{{ t('storageSection') }}</span>
      </div>

      <div class="group-card">
        <AppTooltip :content="inbox" only-when-truncated block>
          <button type="button" class="group-row" @click="$emit('openInbox')">
            <FolderOpen class="settings-icon" />
            <div class="info">
              <span class="info-title">{{ t('inbox') }}</span>
              <span class="info-sub">{{ inbox }}</span>
            </div>
            <ChevronRight class="settings-chevron" />
          </button>
        </AppTooltip>
      </div>
    </template>

    <div class="section-bar">
      <span class="section-label">{{ t('aboutSection') }}</span>
    </div>

    <div class="group-card">
      <div class="group-row">
        <Info class="settings-icon" />
        <div class="info">
          <div class="version-line">
            <span class="info-title">{{ t('versionLabel') }}</span>
            <span class="version-badge">{{ displayVersion }}</span>
          </div>
          <span v-if="updateState === 'available' && updateInfo" class="info-sub is-update">
            {{ t('updateAvailable', { v: updateInfo.latest }) }}
          </span>
          <span v-else-if="updateState === 'latest'" class="info-sub">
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
                : updateState === 'available'
                  ? t('viewUpdate')
                  : t('checkUpdate')
            }}
          </span>
        </button>
      </div>

      <AppTooltip v-if="desktop && autoUpdate !== undefined" :content="t('autoUpdateInfo')" block>
        <button
          type="button"
          class="group-row"
          role="switch"
          :aria-checked="autoUpdate"
          @click="$emit('toggleAutoUpdate')"
        >
          <RefreshCw class="settings-icon" />
          <div class="info">
            <span class="info-title">{{ t('autoUpdate') }}</span>
          </div>
          <span class="toggle-track" :class="{ 'is-on': autoUpdate }" />
        </button>
      </AppTooltip>

      <AppTooltip :content="t('openGithub')" block>
        <button type="button" class="group-row" @click="$emit('openRepo')">
          <svg
            class="github-mark"
            viewBox="0 0 24 24"
            fill="currentColor"
            aria-hidden="true"
          >
            <path
              d="M12 1.5C6.2 1.5 1.5 6.2 1.5 12c0 4.64 3.01 8.58 7.18 9.97.53.1.72-.23.72-.51 0-.25-.01-1.08-.01-1.96-2.92.63-3.54-1.24-3.54-1.24-.48-1.22-1.17-1.54-1.17-1.54-.95-.65.07-.64.07-.64 1.06.07 1.61 1.09 1.61 1.09.94 1.61 2.46 1.14 3.06.87.09-.68.37-1.14.67-1.41-2.33-.26-4.78-1.17-4.78-5.19 0-1.15.41-2.08 1.08-2.82-.11-.26-.47-1.33.1-2.78 0 0 .88-.28 2.89 1.08a10.05 10.05 0 0 1 5.26 0c2-1.36 2.89-1.08 2.89-1.08.57 1.45.21 2.52.1 2.78.67.74 1.08 1.67 1.08 2.82 0 4.03-2.46 4.92-4.8 5.18.38.33.71.97.71 1.96 0 1.42-.01 2.56-.01 2.91 0 .28.19.62.73.51A10.51 10.51 0 0 0 22.5 12c0-5.8-4.7-10.5-10.5-10.5Z"
            />
          </svg>
          <div class="info">
            <span class="info-title">{{ t('githubRepo') }}</span>
          </div>
          <ExternalLink class="settings-chevron" />
        </button>
      </AppTooltip>
    </div>
  </div>
</template>

<style scoped>
.settings-icon {
  color: var(--brand-text);
}

.settings-chevron {
  color: var(--muted);
}

.github-mark {
  width: 17px;
  height: 17px;
  color: var(--ink);
  flex-shrink: 0;
}

.version-line {
  display: inline-flex;
  align-items: center;
  gap: 7px;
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

.info-sub.is-update {
  color: var(--brand-text);
  font-weight: 540;
}

.update-action-btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 28px;
  padding: 0 11px;
  border-radius: 999px;
  background: var(--surface-subtle);
  color: var(--ink-secondary);
  font-size: 12px;
  font-weight: 560;
  flex-shrink: 0;
  white-space: nowrap;
}

.update-action-btn .lucide {
  width: 13px;
  height: 13px;
}

.update-action-btn:hover:not(:disabled) {
  background: var(--surface-active);
  color: var(--ink);
}

.update-action-btn.is-available {
  background: var(--brand-soft);
  color: var(--brand-text);
}

.update-action-btn.is-available:hover:not(:disabled) {
  background: var(--brand-soft-hover);
}

.is-spinning {
  animation: spin 0.9s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

.group-card :deep(.tooltip-trigger + .group-row),
.group-card :deep(.group-row + .tooltip-trigger),
.group-card :deep(.tooltip-trigger + .tooltip-trigger) {
  border-top: 1px solid var(--line);
}
</style>
