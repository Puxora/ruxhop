<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowRight, Check, Code2, Copy, Sparkles, Terminal } from 'lucide-vue-next'
import { useCopy } from '@/composables/useCopy'

type ScenarioId = 'linux' | 'json' | 'agent'

const { t } = useI18n()
const { copiedKey, copy } = useCopy()

const active = ref<ScenarioId>('linux')

const scenarios: Array<{ id: ScenarioId }> = [
  { id: 'linux' },
  { id: 'json' },
  { id: 'agent' },
]

const snippets: Record<ScenarioId, { label: string; copyText: string; code: string }> = {
  linux: {
    label: 'ssh · pulab-srv',
    copyText: 'ruxhop send ./release.tar.gz --to Windows-PC',
    code: `$ ruxhop status
LOCAL   pulab-srv    online (systemd)
ONLINE  Windows-PC   LAN Direct · 1.4 ms

$ ruxhop send ./release.tar.gz --to Windows-PC
  release.tar.gz   482 MB  [████████████████████] 100%
  ✓ Delivered & verified (SHA-256)

$ ruxhop h`,
  },
  json: {
    label: 'ruxhop-cli --json',
    copyText: 'ruxhop send "report.zip" --to pulab --detach --json',
    code: `$ ruxhop send "report.zip" --to pulab --detach --json
{"taskId":"task_9f2a","status":"queued","items":1}

$ ruxhop task task_9f2a --json
{"taskId":"task_9f2a","status":"completed","route":"lan_direct","sha256":"ok"}

$ ruxhop history --json | head -n 1`,
  },
  agent: {
    label: '~/.agents/skills/ruxhop',
    copyText: 'ruxhop skill',
    code: '',
  },
}

const currentSnippet = computed(() => snippets[active.value])
</script>

<template>
  <section class="cli-band">
    <div class="site-container">
      <div v-reveal class="band-head">
        <h2 class="band-title">{{ t('cliAgent.title') }}</h2>
        <p class="band-body">{{ t('cliAgent.body') }}</p>
      </div>

      <div v-reveal class="band-grid">
        <div class="scenario-list" role="tablist">
          <button
            v-for="item in scenarios"
            :key="item.id"
            type="button"
            role="tab"
            :aria-selected="active === item.id"
            class="scenario-card"
            :class="{ 'is-active': active === item.id }"
            @click="active = item.id"
          >
            <span class="scenario-icon">
              <Terminal v-if="item.id === 'linux'" class="h-4 w-4" />
              <Code2 v-else-if="item.id === 'json'" class="h-4 w-4" />
              <Sparkles v-else class="h-4 w-4" />
            </span>
            <div class="scenario-copy">
              <div class="scenario-tab">{{ t(`cliAgent.scenarios.${item.id}.tab`) }}</div>
              <div class="scenario-title">{{ t(`cliAgent.scenarios.${item.id}.title`) }}</div>
              <p class="scenario-desc">{{ t(`cliAgent.scenarios.${item.id}.desc`) }}</p>
            </div>
          </button>

          <RouterLink to="/docs/cli-and-agent" class="band-doc-link">
            <span>{{ t('cliAgent.readCliDocs') }}</span>
            <ArrowRight class="h-4 w-4" />
          </RouterLink>
        </div>

        <div class="terminal-window">
          <div class="terminal-chrome">
            <div class="chrome-dots" aria-hidden="true">
              <span />
              <span />
              <span />
            </div>
            <span class="chrome-label">{{ currentSnippet.label }}</span>
            <button
              type="button"
              class="chrome-copy"
              @click="copy(currentSnippet.copyText, active)"
            >
              <Check v-if="copiedKey === active" class="h-3.5 w-3.5" />
              <Copy v-else class="h-3.5 w-3.5" />
              <span>{{ copiedKey === active ? t('common.copied') : t('common.copy') }}</span>
            </button>
          </div>

          <pre v-if="active !== 'agent'" class="terminal-code"><code>{{ currentSnippet.code }}</code></pre>

          <div v-else class="agent-stage">
            <div class="agent-card">
              <span class="agent-kicker">{{ t('cliAgent.agentPromptLabel') }}</span>
              <p class="agent-text">{{ t('cliAgent.agentPrompt') }}</p>
            </div>

            <div class="agent-invoke">
              <span class="invoke-prompt">$</span>
              <code>ruxhop send ~/Downloads/report.zip --to pulab --detach --json</code>
            </div>

            <div class="agent-card is-ok">
              <span class="agent-kicker">{{ t('cliAgent.agentReplyLabel') }}</span>
              <p class="agent-receipt">{{ t('cliAgent.agentReply') }}</p>
            </div>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.cli-band {
  padding: clamp(72px, 9vw, 116px) 0;
  background: var(--contrast-bg);
  color: var(--contrast-ink);
  border-top: 1px solid var(--contrast-line);
  border-bottom: 1px solid var(--contrast-line);
}

.band-head {
  max-width: 680px;
}

.band-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: clamp(1.8rem, 3.2vw, 2.55rem);
  font-weight: 800;
  letter-spacing: -0.032em;
  line-height: 1.15;
  color: var(--contrast-ink);
}

.band-body {
  margin: 14px 0 0;
  font-size: 15.5px;
  line-height: 1.7;
  color: var(--contrast-secondary);
}

.band-grid {
  margin-top: 40px;
  display: grid;
  grid-template-columns: 1fr;
  gap: 28px;
  align-items: start;
}

@media (min-width: 920px) {
  .band-grid {
    grid-template-columns: 0.92fr 1.18fr;
    gap: 36px;
  }
}

.scenario-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.scenario-card {
  width: 100%;
  display: flex;
  align-items: flex-start;
  gap: 14px;
  padding: 16px 18px;
  border-radius: var(--radius-lg);
  border: 1px solid var(--contrast-line);
  background: var(--contrast-surface);
  color: var(--contrast-ink);
  text-align: left;
  cursor: pointer;
  transition: border-color 180ms ease, background-color 180ms ease, transform 200ms var(--ease-out-expo);
}

.scenario-card:hover {
  border-color: var(--contrast-line-strong);
}

.scenario-card.is-active {
  border-color: var(--contrast-accent);
  background: var(--contrast-elevated);
}

.scenario-icon {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: var(--contrast-bg);
  border: 1px solid var(--contrast-line);
  color: var(--contrast-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  margin-top: 2px;
}

.scenario-card.is-active .scenario-icon {
  background: var(--contrast-accent-soft);
  border-color: transparent;
  color: var(--contrast-accent);
}

.scenario-tab {
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 600;
  color: var(--contrast-accent);
}

.scenario-title {
  margin-top: 2px;
  font-family: var(--font-display);
  font-size: 15px;
  font-weight: 700;
  color: var(--contrast-ink);
}

.scenario-desc {
  margin: 5px 0 0;
  font-size: 13.5px;
  line-height: 1.6;
  color: var(--contrast-secondary);
}

.band-doc-link {
  margin-top: 8px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 14px;
  font-weight: 600;
  color: var(--contrast-accent);
  text-decoration: none;
  align-self: flex-start;
}

.band-doc-link:hover {
  text-decoration: underline;
  text-underline-offset: 4px;
}

.terminal-window {
  border-radius: var(--radius-xl);
  background: var(--terminal-bg);
  border: 1px solid var(--contrast-line-strong);
  overflow: hidden;
  min-height: 320px;
  display: flex;
  flex-direction: column;
}

.terminal-chrome {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 16px;
  background: var(--terminal-surface);
  border-bottom: 1px solid var(--terminal-line);
}

.chrome-dots {
  display: inline-flex;
  gap: 6px;
}

.chrome-dots span {
  width: 9px;
  height: 9px;
  border-radius: 999px;
  background: var(--contrast-line-strong);
}

.chrome-label {
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--terminal-muted);
}

.chrome-copy {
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

.chrome-copy:hover {
  color: var(--terminal-ink);
  border-color: var(--terminal-prompt);
}

.terminal-code {
  margin: 0;
  padding: 24px 22px;
  overflow-x: auto;
  font-family: var(--font-mono);
  font-size: 13px;
  line-height: 1.78;
  color: var(--terminal-ink);
  flex: 1;
}

.agent-stage {
  padding: 22px;
  display: flex;
  flex-direction: column;
  gap: 14px;
  flex: 1;
  justify-content: center;
}

.agent-card {
  padding: 15px 17px;
  border-radius: var(--radius-md);
  background: var(--terminal-surface);
  border: 1px solid var(--terminal-line);
}

.agent-kicker {
  display: block;
  font-family: var(--font-mono);
  font-size: 11px;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--terminal-muted);
  margin-bottom: 6px;
}

.agent-text {
  margin: 0;
  font-size: 14.5px;
  color: var(--terminal-ink);
}

.agent-invoke {
  display: flex;
  align-items: baseline;
  gap: 8px;
  padding: 12px 14px;
  border-radius: var(--radius-sm);
  border: 1px dashed var(--contrast-line-strong);
  font-family: var(--font-mono);
  font-size: 12.5px;
  color: var(--terminal-flag);
  overflow-x: auto;
}

.invoke-prompt {
  color: var(--terminal-prompt);
  font-weight: 700;
}

.agent-receipt {
  margin: 0;
  font-family: var(--font-mono);
  font-size: 13px;
  color: var(--terminal-string);
}
</style>
