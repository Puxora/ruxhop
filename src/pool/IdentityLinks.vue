<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { Check, Github, Link2, MessageCircle } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import type { Center, LinkProof, Provider } from '../account'
import BrowserLoginWait from './BrowserLoginWait.vue'
import { finishLogin, providers, startLogin, takeIntent, useBrowserLogin } from './oauth'

const props = defineProps<{
  center: Center
  device: string
  desktop?: boolean
  busy?: boolean
  confirm: (proof: LinkProof) => Promise<void>
}>()
const { t } = useI18n()
const browser = useBrowserLogin()
const pending = ref(false)
const problem = ref('')
const proof = ref<LinkProof>()
const available = computed(() => providers.filter(id => typeof props.center.providers?.[id] === 'boolean'))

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
  <div class="section-bar"><span class="section-label">{{ t('auth.methods') }}</span></div>
  <div class="group-card">
    <button v-for="id in available" :key="id" type="button" class="group-row"
      :disabled="center.providers?.[id] || busy || pending || !!proof || center.disconnected"
      @click="link(id)">
      <component :is="id === 'github' ? Github : MessageCircle" class="settings-icon" />
      <span class="info"><span class="info-title">{{ t('auth.' + id) }}</span></span>
      <span class="info-sub">{{ t(center.providers?.[id] ? 'auth.linked' : 'auth.link') }}</span>
      <component :is="center.providers?.[id] ? Check : Link2" :size="16" />
    </button>
    <div v-if="proof" class="link-action">
      <p>{{ t('auth.confirm', { identity: proof.identity, account: center.account }) }}</p>
      <div class="btn-row">
        <button type="button" class="btn btn-ghost" :disabled="pending" @click="proof = undefined">{{ t('cancel') }}</button>
        <button type="button" class="btn btn-primary" :disabled="pending || busy" @click="confirmLink">{{ t('auth.confirmLink') }}</button>
      </div>
    </div>
    <BrowserLoginWait v-if="browser.state.waiting" class="link-action" :login="browser" />
    <p v-if="problem" role="alert" class="banner is-danger">{{ problem }}</p>
  </div>
</template>

<style scoped>
.link-action { padding: 14px; border-top: 1px solid var(--line); font-size: 13px; overflow-wrap: anywhere; }
.link-action p { margin-bottom: 12px; }
</style>
