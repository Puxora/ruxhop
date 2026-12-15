<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ChevronRight,
  Download,
  FolderOpen,
  Globe2,
  Languages,
  Monitor,
  MousePointerClick,
  Palette,
  Power,
} from 'lucide-vue-next'
import AccountPanel from '../AccountPanel.vue'
import AppTooltip from './AppTooltip.vue'
import SmoothSwitch, { type SwitchOption } from './SmoothSwitch.vue'
import type { Center, Grant } from '../account'
import { useTheme, type ThemeMode } from '../theme'
import { formatMiddleEllipsis } from '../utils/format'

const props = defineProps<{
  center?: Center
  me?: string
  id?: string
  host?: boolean
  internet?: boolean
  autoAll?: boolean
  autostart?: boolean
  contextMenu?: boolean
  canContextMenu?: boolean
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
  toggleAutostart: []
  toggleContextMenu: []
  openInbox: []
}>()

const { t, locale } = useI18n()
const { mode, setTheme } = useTheme()

const shortLocalId = computed(() => (props.id ? formatMiddleEllipsis(props.id, 6, 6) : ''))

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

    <template v-if="desktop && (autostart !== undefined || canContextMenu)">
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
      </div>
    </template>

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
  </div>
</template>

<style scoped>
.settings-icon {
  color: var(--brand-text);
}

.settings-chevron {
  color: var(--muted);
}

.group-card :deep(.tooltip-trigger + .group-row),
.group-card :deep(.group-row + .tooltip-trigger),
.group-card :deep(.tooltip-trigger + .tooltip-trigger) {
  border-top: 1px solid var(--line);
}
</style>
