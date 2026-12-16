<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { invoke } from '@tauri-apps/api/core'
import AppTooltip from './AppTooltip.vue'
import { Bot, ChevronRight, Download, ShieldCheck, SquareTerminal } from 'lucide-vue-next'

type Permission = 'enabled' | 'read' | 'send' | 'cancel' | 'manage'
type Policy = Record<Permission, boolean>
const agents = [
  ['global', 'automationGlobal'],
  ['codex', 'automationCodex'],
  ['claude', 'automationClaude'],
] as const
type Agent = typeof agents[number][0]
type Action = Agent | 'retry' | 'export' | 'status' | 'policy'
type Skill = { kind: keyof typeof installLabels, path: string }
type State = Record<Agent, Skill> & {
  policy: Policy
  cliIssue: keyof typeof cliIssues | null
  path: string
}

const { t } = useI18n()
const state = ref<State>()
const pending = ref(false)
const expanded = ref(false)
const message = ref('')
const error = ref(false)
const permissions = [
  ['read', 'automationRead'],
  ['send', 'automationSend'],
  ['cancel', 'automationCancel'],
  ['manage', 'automationManage'],
] as const
const installLabels = {
  current: 'automationCurrent',
  missing: 'automationInstall',
  older: 'automationUpdate',
  conflict: 'automationModified',
  viaGlobal: 'automationViaGlobal',
} as const
const cliIssues = {
  unavailable: 'automationUnavailable',
  conflict: 'automationCliConflict',
  newer: 'automationCliNewer',
  path: 'automationPathError',
  failed: 'automationCliFailed',
} as const

function toggle(key: Permission) {
  const current = state.value?.policy
  if (current) void perform('policy', { ...current, [key]: !current[key] })
}

async function perform(action: Action, policy?: Policy) {
  if (pending.value) return
  pending.value = true
  message.value = ''
  error.value = false
  try {
    const data = await invoke<State & { error?: string, cancelled?: boolean }>('device', {
      args: { op: 'automation', action, policy },
    })
    if (data.cancelled) return
    if (data.error) throw new Error(data.error)
    state.value = data
    if (action === 'retry' && !data.cliIssue) message.value = 'automationCliReady'
    if (action === 'export') message.value = 'automationExported'
    if (agents.some(([key]) => key === action)) message.value = 'automationSkillDone'
  } catch (e) {
    error.value = true
    const key = e instanceof Error ? e.message : ''
    message.value = key === 'conflict' ? 'automationConflict' : 'automationError'
  } finally {
    pending.value = false
  }
}
onMounted(() => perform('status'))
</script>

<template>
  <template v-if="state">
    <div class="section-bar">
      <span class="section-label">{{ t('automationSection') }}</span>
    </div>
    <div class="group-card automation" :aria-busy="pending">
      <button
        type="button" class="group-row" role="switch" :aria-checked="state.policy.enabled"
        :disabled="pending" :title="t('automationInfo')" @click="toggle('enabled')"
      >
        <span class="settings-icon-tile" aria-hidden="true">
          <ShieldCheck />
        </span>
        <span class="info"><span class="info-title">{{ t('automationControl') }}</span></span>
        <span class="toggle-track" :class="{ 'is-on': state.policy.enabled }" />
      </button>
      <template v-if="state.policy.enabled">
        <button
          v-for="[key, label] in permissions" :key="key"
          type="button" class="group-row nested" role="switch"
          :disabled="pending" :aria-checked="state.policy[key]" @click="toggle(key)"
        >
          <span class="info">{{ t(label) }}</span>
          <span class="toggle-track" :class="{ 'is-on': state.policy[key] }" />
        </button>
      </template>
      <AppTooltip v-if="state.cliIssue" :content="state.path" block break-all>
        <button
          type="button" class="group-row cli-warning" :aria-description="state.path"
          :disabled="pending || state.cliIssue === 'unavailable'" @click="perform('retry')"
        >
          <span class="settings-icon-tile is-danger" aria-hidden="true">
            <SquareTerminal />
          </span>
          <span class="info failure" role="status">{{ t(cliIssues[state.cliIssue]) }}</span>
          <span v-if="state.cliIssue !== 'unavailable'" class="action">{{ t('retry') }}</span>
        </button>
      </AppTooltip>
      <button type="button" class="group-row" :aria-expanded="expanded" @click="expanded = !expanded">
        <span class="settings-icon-tile" aria-hidden="true">
          <Bot />
        </span>
        <span class="info"><span class="info-title">{{ t('automationSkills') }}</span></span>
        <ChevronRight class="chevron" />
      </button>
      <template v-if="expanded">
        <AppTooltip
          v-for="[key, label] in agents" :key="key"
          :content="state[key].path" block break-all
        >
          <button
            type="button" class="group-row nested skill-row"
            :aria-description="state[key].path"
            :disabled="pending || !['missing', 'older'].includes(state[key].kind)"
            @click="perform(key)"
          >
            <span class="info">{{ t(label) }}</span>
            <span class="action">{{ t(installLabels[state[key].kind]) }}</span>
          </button>
        </AppTooltip>
        <button type="button" class="group-row nested" :disabled="pending" @click="perform('export')">
          <span class="info">{{ t('automationExport') }}</span>
          <Download />
        </button>
      </template>
    </div>
  </template>
  <div v-if="message" class="notice" :class="{ failure: error }" role="status">{{ t(message) }}</div>
</template>

<style scoped>
.nested {
  min-height: 40px;
  padding: 7px 14px 7px 54px;
  font-size: 13px;
  color: var(--ink-secondary);
}
.nested .lucide {
  width: 15px;
  height: 15px;
  color: var(--muted);
}
.automation > :deep(.tooltip-trigger),
.automation > :deep(.tooltip-trigger + .group-row) {
  border-top: 1px solid var(--line);
}
.cli-warning .info {
  white-space: normal;
}
.skill-row:disabled {
  opacity: 1;
  color: var(--muted);
  cursor: default;
  pointer-events: none;
}
.action, .notice {
  font-size: 12px;
  font-weight: 550;
  color: var(--brand-text);
}
.action {
  max-width: 46%;
  text-align: right;
}
button:disabled .action, .automation .chevron {
  color: var(--muted);
}
[aria-expanded="true"] .chevron {
  transform: rotate(90deg);
}
.notice {
  padding: 0 4px;
}
.failure {
  color: var(--danger);
}
</style>
