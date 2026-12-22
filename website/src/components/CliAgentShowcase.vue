<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowRight, Check, Copy, Sparkles, Terminal } from 'lucide-vue-next'
import { useCopy } from '@/composables/useCopy'

const { t } = useI18n()
const { copiedKey, copy } = useCopy()

const activeTab = ref<'cli' | 'agent'>('cli')

const cliCode = `$ ruxhop status
LOCAL   Studio-PC   online
ONLINE  pulab       Linux ARM64 · LAN Direct 1.4 ms

$ ruxhop send "report.zip" --to pulab --detach --json
{"taskId":"task_9f2a","status":"queued","items":1}

$ ruxhop watch --json
{"taskId":"task_9f2a","status":"completed","sha256":"verified"}`

const copyText = computed(() =>
  activeTab.value === 'cli'
    ? 'ruxhop send "report.zip" --to pulab --detach --json'
    : 'ruxhop skill'
)

const tabs = [
  { id: 'cli' as const, labelKey: 'cliAgent.tabs.cli' },
  { id: 'agent' as const, labelKey: 'cliAgent.tabs.agent' },
]
</script>

<template>
  <section class="cli-section section-rule">
    <div class="site-container cli-grid">
      <div class="cli-copy">
        <span class="eyebrow">{{ t('cliAgent.eyebrow') }}</span>
        <h2 class="section-title">{{ t('cliAgent.title') }}</h2>
        <p class="section-body">{{ t('cliAgent.body') }}</p>

        <div class="tab-pills" role="tablist">
          <button
            v-for="tab in tabs"
            :key="tab.id"
            type="button"
            role="tab"
            :aria-selected="activeTab === tab.id"
            class="tab-pill"
            :class="{ 'is-active': activeTab === tab.id }"
            @click="activeTab = tab.id"
          >
            <Terminal v-if="tab.id === 'cli'" class="h-3.5 w-3.5" />
            <Sparkles v-else class="h-3.5 w-3.5" />
            <span>{{ t(tab.labelKey) }}</span>
          </button>
        </div>

        <RouterLink to="/docs/cli-and-agent" class="inline-doc-link">
          <span>{{ t('cliAgent.readCliDocs') }}</span>
          <ArrowRight class="h-4 w-4" />
        </RouterLink>
      </div>

      <div class="terminal-panel">
        <div class="terminal-head">
          <span class="terminal-tag">
            {{ activeTab === 'cli' ? 'ruxhop-cli' : '~/.agents/skills/ruxhop' }}
          </span>
          <button type="button" class="terminal-copy" @click="copy(copyText, activeTab)">
            <Check v-if="copiedKey === activeTab" class="h-3.5 w-3.5" />
            <Copy v-else class="h-3.5 w-3.5" />
            <span>{{ copiedKey === activeTab ? t('common.copied') : t('common.copy') }}</span>
          </button>
        </div>

        <pre v-if="activeTab === 'cli'" class="terminal-body"><code>{{ cliCode }}</code></pre>

        <div v-else class="agent-body">
          <div class="agent-block">
            <span class="agent-label">{{ t('cliAgent.agentPromptLabel') }}</span>
            <p class="agent-prompt">{{ t('cliAgent.agentPrompt') }}</p>
          </div>
          <div class="agent-cmd">
            <span class="prompt-arrow">$</span>
            <code>ruxhop send ~/Downloads/report.zip --to pulab --detach --json</code>
          </div>
          <div class="agent-block is-receipt">
            <span class="agent-label">{{ t('cliAgent.agentReplyLabel') }}</span>
            <p class="agent-receipt">{{ t('cliAgent.agentReply') }}</p>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.cli-section {
  padding: clamp(64px, 8vw, 108px) 0;
}

.cli-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 36px;
  align-items: center;
}

@media (min-width: 900px) {
  .cli-grid {
    grid-template-columns: 1fr 1.15fr;
    gap: 56px;
  }
}

.eyebrow {
  display: inline-block;
  font-family: var(--font-mono);
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--brand-text);
}

.section-title {
  margin: 12px 0 0;
  font-family: var(--font-display);
  font-size: clamp(1.7rem, 3vw, 2.35rem);
  font-weight: 700;
  letter-spacing: -0.03em;
  line-height: 1.16;
  color: var(--ink);
}

.section-body {
  margin: 14px 0 0;
  color: var(--ink-secondary);
  line-height: 1.7;
}

.tab-pills {
  margin-top: 24px;
  display: flex;
  width: fit-content;
  flex-wrap: wrap;
  padding: 4px;
  border-radius: 999px;
  background: var(--surface-muted);
  border: 1px solid var(--line);
  gap: 4px;
}

.tab-pill {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 8px 15px;
  border-radius: 999px;
  border: none;
  background: transparent;
  color: var(--ink-secondary);
  font-size: 13.5px;
  font-weight: 500;
  cursor: pointer;
  transition: background-color 180ms ease, color 180ms ease;
}

.tab-pill.is-active {
  background: var(--surface-elevated);
  color: var(--ink);
  box-shadow: var(--shadow-xs);
}

.inline-doc-link {
  margin-top: 22px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 14px;
  font-weight: 600;
  color: var(--brand-text);
  text-decoration: none;
}

.inline-doc-link:hover {
  text-decoration: underline;
  text-underline-offset: 4px;
}

.terminal-panel {
  border-radius: var(--radius-xl);
  background: var(--terminal-bg);
  border: 1px solid var(--terminal-line);
  box-shadow: var(--shadow-window);
  overflow: hidden;
}

.terminal-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 16px;
  background: var(--terminal-surface);
  border-bottom: 1px solid var(--terminal-line);
}

.terminal-tag {
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--terminal-muted);
}

.terminal-copy {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 4px 10px;
  border-radius: 6px;
  border: 1px solid var(--terminal-line);
  background: transparent;
  color: var(--terminal-muted);
  font-size: 12px;
  cursor: pointer;
}

.terminal-copy:hover {
  color: var(--terminal-ink);
  border-color: var(--terminal-prompt);
}

.terminal-body {
  margin: 0;
  padding: 20px;
  overflow-x: auto;
  font-family: var(--font-mono);
  font-size: 13px;
  line-height: 1.7;
  color: var(--terminal-ink);
}

.agent-body {
  padding: 20px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.agent-block {
  padding: 14px 16px;
  border-radius: var(--radius-md);
  background: var(--terminal-surface);
  border: 1px solid var(--terminal-line);
}

.agent-label {
  display: block;
  font-family: var(--font-mono);
  font-size: 11px;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--terminal-muted);
  margin-bottom: 6px;
}

.agent-prompt {
  margin: 0;
  font-size: 14px;
  color: var(--terminal-ink);
}

.agent-cmd {
  display: flex;
  align-items: baseline;
  gap: 8px;
  padding: 11px 14px;
  border-radius: var(--radius-sm);
  font-family: var(--font-mono);
  font-size: 12.5px;
  color: var(--terminal-flag);
  border: 1px dashed var(--terminal-line);
  overflow-x: auto;
}

.prompt-arrow {
  color: var(--terminal-prompt);
  font-weight: 700;
}

.agent-receipt {
  margin: 0;
  font-family: var(--font-mono);
  font-size: 12.5px;
  color: var(--terminal-string);
}
</style>
