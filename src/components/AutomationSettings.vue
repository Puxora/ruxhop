<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { invoke } from '@tauri-apps/api/core'
import HelpHint from './HelpHint.vue'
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
        :disabled="pending" :aria-description="t('automationInfo')" @click="toggle('enabled')"
      >
        <span class="settings-icon-tile" aria-hidden="true">
          <ShieldCheck />
        </span>
        <span class="info">
          <span class="title-line">
            <span class="info-title">{{ t('automationControl') }}</span>
            <HelpHint :content="t('automationInfo')" />
          </span>
        </span>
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
      <div
        v-if="state.cliIssue"
        class="group-row cli-warning"
        :class="{ 'is-clickable': !pending && state.cliIssue !== 'unavailable' }"
        :aria-description="state.path"
        @click="!pending && state.cliIssue !== 'unavailable' && perform('retry')"
      >
        <span class="settings-icon-tile is-danger" aria-hidden="true">
          <SquareTerminal />
        </span>
        <span class="info">
          <span class="title-line">
            <span class="failure" role="status">{{ t(cliIssues[state.cliIssue]) }}</span>
            <HelpHint v-if="state.path" :content="state.path" break-all />
          </span>
        </span>
        <button
          v-if="state.cliIssue !== 'unavailable'"
          type="button"
          class="action action-btn"
          :disabled="pending"
          @click.stop="perform('retry')"
        >
          {{ t('retry') }}
        </button>
      </div>
      <button type="button" class="group-row" :aria-expanded="expanded" @click="expanded = !expanded">
        <span class="settings-icon-tile" aria-hidden="true">
          <Bot />
        </span>
        <span class="info"><span class="info-title">{{ t('automationSkills') }}</span></span>
        <ChevronRight class="chevron" />
      </button>
      <template v-if="expanded">
        <div
          v-for="[key, label] in agents"
          :key="key"
          class="group-row nested skill-row"
          :class="{ 'is-clickable': !pending && ['missing', 'older'].includes(state[key].kind) }"
          :aria-description="state[key].path"
          @click="!pending && ['missing', 'older'].includes(state[key].kind) && perform(key)"
        >
          <span class="info">
            <span class="title-line">
              <span class="skill-label">{{ t(label) }}</span>
              <HelpHint v-if="state[key].path" :content="state[key].path" break-all />
            </span>
          </span>
          <button
            v-if="['missing', 'older'].includes(state[key].kind)"
            type="button"
            class="action action-btn"
            :disabled="pending"
            @click.stop="perform(key)"
          >
            {{ t(installLabels[state[key].kind]) }}
          </button>
          <span v-else class="action is-muted">{{ t(installLabels[state[key].kind]) }}</span>
        </div>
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
.title-line {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  max-width: 100%;
}
.cli-warning .failure {
  white-space: normal;
}
.is-clickable {
  cursor: pointer;
}
.is-clickable:hover {
  background: var(--surface-hover);
}
.skill-label {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.action, .notice {
  font-size: 12px;
  font-weight: 550;
  color: var(--brand-text);
}
.action {
  max-width: 46%;
  text-align: right;
  flex-shrink: 0;
}
.action-btn {
  padding: 0;
  border: none;
  background: transparent;
  font: inherit;
  font-size: 12px;
  font-weight: 550;
  cursor: pointer;
}
.action.is-muted, button:disabled .action, .action-btn:disabled, .automation .chevron {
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
