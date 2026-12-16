<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { Check } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import type { Center, LinkProof, Provider } from '../account'
import ProviderIcon from '../components/ProviderIcon.vue'
import BrowserLoginWait from './BrowserLoginWait.vue'
import { finishLogin, providers, startLogin, takeIntent, useBrowserLogin } from './oauth'

const props = defineProps<{
  center: Center
  device: string
  desktop?: boolean
  busy?: boolean
  embedded?: boolean
  confirm: (proof: LinkProof) => Promise<void>
}>()
const { t } = useI18n()
const browser = useBrowserLogin()
const pending = ref(false)
const problem = ref('')
const proof = ref<LinkProof>()
const available = computed(() => {
  const list = providers.filter((id) => typeof props.center.providers?.[id] === 'boolean')
  return props.embedded ? list.filter((id) => props.center.providers?.[id] === true) : list
})

function providerHandle(id: Provider): string | undefined {
  return props.center.identities?.[id]?.trim() || undefined
}

function check(result: LinkProof, provider: Provider) {
  if (!result.proof || result.provider !== provider || !result.identity?.startsWith(provider + ':'))
    throw 'invalid'
  proof.value = result
}

onMounted(async () => {
  if (props.desktop || new URLSearchParams(location.search).get('login') !== 'link') return
  pending.value = true
  try {
    const intent = takeIntent()
    if (intent.link !== props.device || intent.challenge) throw 'invalid'
    check(await finishLogin<LinkProof>(), intent.provider)
  } catch (e) {
    problem.value = t(e === 'cancelled' ? 'error.cancelled' : 'pool.loginFailed')
    history.replaceState(null, '', '/')
  } finally {
    pending.value = false
  }
})

async function link(provider: Provider) {
  if (pending.value || props.center.providers?.[provider] !== false) return
  problem.value = ''
  pending.value = true
  try {
    if (!props.desktop) return await startLogin({ provider, link: props.device })
    check(await browser.authorize<LinkProof>(props.center.url, provider, true), provider)
  } catch (e) {
    if (e !== 'cancelled') problem.value = t('pool.loginFailed')
  } finally {
    pending.value = false
  }
}

async function confirmLink() {
  if (!proof.value || pending.value) return
  pending.value = true
  try {
    await props.confirm(proof.value)
  } catch (e) {
    problem.value = t(e === 'conflict' ? 'auth.occupied' : 'auth.linkFailed')
  } finally {
    pending.value = false
    proof.value = undefined
  }
}
</script>

<template>
  <div v-if="!embedded" class="section-bar">
    <span class="section-label">{{ t('auth.methods') }}</span>
  </div>
  <div :class="embedded ? 'embedded-rows' : 'group-card'">
    <template v-for="id in available" :key="id">
      <div v-if="center.providers?.[id]" class="group-row identity-row">
        <span class="settings-icon-tile" aria-hidden="true">
          <ProviderIcon :provider="id" :size="16" />
        </span>
        <span class="info">
          <span class="info-title">{{ t('auth.' + id) }}</span>
        </span>
        <span class="linked-badge">
          <Check :size="12.5" />
          <span class="linked-label">
            {{ providerHandle(id) ? `@${providerHandle(id)}` : t('auth.linked') }}
          </span>
        </span>
      </div>

      <div v-else class="group-row identity-row">
        <span class="settings-icon-tile" aria-hidden="true">
          <ProviderIcon :provider="id" :size="16" />
        </span>
        <span class="info">
          <span class="info-title">{{ t('auth.' + id) }}</span>
        </span>
        <button
          type="button"
          class="link-pill-btn"
          :disabled="busy || pending || !!proof || center.disconnected"
          @click="link(id)"
        >
          {{ t('auth.link') }}
        </button>
      </div>
    </template>

    <div v-if="proof" class="link-action">
      <p>{{ t('auth.confirm', { identity: proof.handle || proof.identity, account: center.account }) }}</p>
      <div class="btn-row">
        <button type="button" class="btn btn-secondary" :disabled="pending" @click="proof = undefined">
          {{ t('cancel') }}
        </button>
        <button type="button" class="btn btn-primary" :disabled="pending || busy" @click="confirmLink">
          {{ t('auth.confirmLink') }}
        </button>
      </div>
    </div>
    <BrowserLoginWait v-if="browser.state.waiting" class="link-action" :login="browser" />
    <div v-if="problem" class="link-error">
      <p role="alert" class="banner is-danger">{{ problem }}</p>
    </div>
  </div>
</template>

<style scoped>
.embedded-rows {
  border-top: 1px solid var(--line);
}

.identity-row + .identity-row {
  border-top: 1px solid var(--line);
}

.linked-badge {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  max-width: 180px;
  padding: 3px 9px;
  border-radius: 999px;
  background: var(--success-soft);
  color: var(--success);
  font-size: 12px;
  font-weight: 560;
  flex-shrink: 0;
}

.linked-label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.link-pill-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 28px;
  padding: 0 12px;
  border-radius: 999px;
  background: var(--surface-subtle);
  color: var(--ink-secondary);
  font-size: 12px;
  font-weight: 560;
  flex-shrink: 0;
  white-space: nowrap;
}

.link-pill-btn:hover:not(:disabled) {
  background: var(--surface-active);
  color: var(--ink);
}

.link-action {
  padding: 14px;
  border-top: 1px solid var(--line);
  font-size: 13px;
  overflow-wrap: anywhere;
}

.link-action p {
  margin: 0 0 12px;
  color: var(--ink-secondary);
}

.link-error {
  padding: 10px 14px;
  border-top: 1px solid var(--line);
}

.link-error .banner {
  margin: 0;
}
</style>
