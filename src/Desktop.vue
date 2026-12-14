<script setup lang="ts">
import { ref, computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  Laptop,
  Smartphone,
  Plus,
  Send,
  Settings2,
  RefreshCw,
  History,
  Monitor,
  Ellipsis,
  Globe2,
  ArrowLeft,
  X,
  LockKeyhole,
  FileUp,
  FileDown,
  FolderOpen,
  Files,
  FolderArchive,
  Copy,
  Trash2,
  ChevronRight,
} from 'lucide-vue-next'
import QRCode from 'qrcode'
import { invoke } from '@tauri-apps/api/core'
import type { Credentials, Grant } from './account'
import CenterLogin from './CenterLogin.vue'
import AccountPanel from './AccountPanel.vue'
import BatchPanel from './BatchPanel.vue'
import Artwork from './Artwork.vue'
import { useDesktop, type Device } from './desktop'
import { size } from './i18n'
const {
  view: v,
  message,
  clock,
  pending: req,
  host,
  sending,
  dropped,
  notify,
  act,
  send,
  discard,
} = useDesktop()
const { t, locale, te } = useI18n()
const login = ref(false)
const sendingJob = computed(() => v.value?.jobs.find((j) => !j.incoming))
const fraction = computed(() =>
  sendingJob.value ? sendingJob.value.done / (sendingJob.value.size || 1) : 0,
)
const center = async <T = unknown,>(request: object) => {
  const data = await invoke<T>('device', { args: { op: 'center', request } })
  await act('view')
  return data
}
async function signIn(data: Credentials) {
  await center(data)
  page.value = 'home'
  login.value = false
  close()
  if (!v.value?.internet) panel.value = 'internet'
}
async function logout() {
  if (v.value?.center?.blocked) await center({ op: 'leave' })
  else await center({ op: 'remove', target: v.value?.id })
  page.value = 'home'
  close()
}
function problem(e: unknown) {
  notify(t(te('error.' + e) ? 'error.' + e : 'error.failed'))
}
async function refresh() {
  if (v.value?.center) await center({ op: 'list' }).catch(problem)
  await act('refresh')
}
async function rename(name: string) {
  await center({ op: 'rename', target: v.value?.id, name })
}
const issue = () => center<Grant>({ op: 'grant' })
const page = ref<'home' | 'history' | 'settings'>('home')
const tabs = [
  { key: 'home', icon: Monitor },
  { key: 'history', icon: History },
  { key: 'settings', icon: Settings2 },
] as const
const mode = ref<'create' | 'join'>('create'),
  name = ref(t('defaultName')),
  ticket = ref('')
const panel = ref(''),
  selected = ref<Device>(),
  alias = ref(''),
  auto = ref(false)
const qr = ref(''),
  active = computed(() => v.value?.jobs[0]),
  devices = computed(() => v.value?.devices ?? [])
const countdown = (end: number) => Math.max(0, Math.ceil(end - clock.value))
const tasks = computed(() => [...(v.value?.jobs ?? []), ...(v.value?.recent ?? [])])
const fmt = (secs: number) =>
  new Date(secs * 1000).toLocaleString(locale.value, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  })
const network = () => act('network', { value: !v.value?.internet })
function select(item: Device, action: string) {
  selected.value = item
  alias.value = item.name
  auto.value = item.auto
  if (dropped.value.length && action === 'send') void send('drop', item.id)
  else panel.value = action
}
function close() {
  if (panel.value === 'invite') void act('cancelInvite')
  panel.value = ''
}
async function add() {
  if (v.value?.center) {
    panel.value = 'add'
    return
  }
  await inviteGuest()
}
async function inviteGuest() {
  if (await act('invite')) panel.value = 'invite'
}
async function copy() {
  try {
    await navigator.clipboard.writeText(v.value?.invite?.ticket ?? '')
    notify(t('copied'))
  } catch {
    notify(t('error.failed'))
  }
}
async function commit(action: string) {
  const device = selected.value
  if (v.value?.center && device && !device.guest && action !== 'clear') {
    try {
      if (action === 'revoke') await center({ op: 'remove', target: device.id })
      else {
        if (device.name !== alias.value.trim())
          await center({ op: 'rename', target: device.id, name: alias.value.trim() })
        if (
          device.kind !== 'web' &&
          !(await act('preference', { id: device.id, auto: auto.value, name: alias.value.trim() }))
        )
          return
      }
      close()
    } catch (e) {
      problem(e)
    }
    return
  }
  if (await act(action, { id: selected.value?.id ?? '', name: alias.value, auto: auto.value }))
    close()
}
function submit() {
  void act(mode.value, { name: name.value.trim(), ticket: ticket.value.trim(), kind: 'desktop' })
}
function sendSelected(op: string) {
  const id = selected.value?.id
  close()
  if (id) void send(op, id)
}
function toggle() {
  mode.value = mode.value === 'create' ? 'join' : 'create'
}
watch(
  () => v.value?.invite?.ticket,
  async (data) => {
    if (!data) {
      qr.value = ''
      if (panel.value === 'invite') panel.value = ''
      return
    }
    const theme = getComputedStyle(document.documentElement)
    qr.value = await QRCode.toDataURL(data, {
      width: 420,
      margin: 3,
      color: {
        dark: theme.getPropertyValue('--qr').trim(),
        light: theme.getPropertyValue('--paper').trim(),
      },
    })
  },
)
watch(
  () => v.value?.center?.blocked,
  (blocked) => {
    if (blocked) close()
  },
)
watch(dropped, (list) => {
  if (list.length) {
    page.value = 'home'
    close()
  }
})
</script>
<template>
  <div v-if="!v" class="center">
    <p>{{ t('loading') }}</p>
  </div>
  <CenterLogin
    v-else-if="login"
    desktop
    :initial-name="v.me"
    :submit="signIn"
    @back="login = false"
  />
  <section v-else-if="v.center?.blocked" class="center">
    <h2>{{ t('revoked') }}</h2>
    <button class="primary" @click="login = true">{{ t('signIn') }}</button>
    <button class="link" @click="logout().catch(problem)">{{ t('localMode') }}</button>
  </section>
  <section v-else-if="v.revoked" class="center">
    <h2>{{ t('revoked') }}</h2>
    <button class="primary" @click="login = true">{{ t('signIn') }}</button>
    <button class="link" @click="act('reset')">{{ t('reset') }}</button>
  </section>
  <section v-else-if="v.joining != null" class="center">
    <Artwork />
    <h2>{{ v.joining ? t('verify') : t('connecting') }}</h2>
    <b class="code">{{ v.joining }}</b>
    <p>{{ t('wait') }}</p>
  </section>
  <section v-else-if="!v.me" class="setup scroll">
    <Artwork v-if="mode === 'create'" /><button
      v-else
      class="icon"
      :title="t('back')"
      @click="toggle"
    >
      <ArrowLeft />
    </button>
    <h1>{{ mode === 'create' ? t('intro') : t('join') }}</h1>
    <form @submit.prevent="submit" class="stack">
      <button v-if="mode === 'create'" class="primary" type="button" @click="login = true">
        <Globe2 />{{ t('signIn') }}
      </button>
      <label>{{ t('myName') }}<input v-model="name" maxlength="30" required /></label>
      <label v-if="mode === 'join'"
        >{{ t('invitation')
        }}<textarea
          v-model="ticket"
          :placeholder="t('ticket')"
          required
          rows="3"
          maxlength="2048"
        />
      </label>
      <button
        type="button"
        class="switchrow"
        role="switch"
        :aria-checked="v.internet"
        @click="network"
      >
        <Globe2 />{{ t('network') }}<span class="toggle" :class="{ on: v.internet }" />
      </button>
      <p class="note" v-if="v.internet">{{ t('networkInfo') }}</p>
      <button :class="mode === 'create' ? 'secondary' : 'primary'" :disabled="!name.trim()">
        {{ mode === 'create' ? t('create') : t('joinShort') }}<ChevronRight />
      </button>
      <button type="button" class="link" @click="toggle">
        {{ t(mode === 'create' ? 'join' : 'create') }}
      </button>
    </form>
  </section>
  <template v-else>
    <div class="heading flex items-center">
      <h1 class="grow">{{ t(page) }}</h1>
      <template v-if="page === 'home'">
        <button class="icon" :title="t('refresh')" @click="refresh"><RefreshCw /></button>
        <button v-if="host && devices.length" class="icon filled" :title="t('invite')" @click="add">
          <Plus />
        </button>
      </template>
      <button
        v-else-if="page === 'history' && v.recent.length"
        class="icon"
        :title="t('clear')"
        @click="panel = 'clear'"
      >
        <Trash2 />
      </button>
    </div>
    <section :key="page" class="scroll grow">
      <template v-if="page === 'home'">
        <button v-if="!v.center" class="rowmain item" @click="login = true">
          <Globe2 /><span class="info"
            ><b>{{ t('signIn') }}</b></span
          ><ChevronRight />
        </button>
        <button
          v-else-if="v.center.disconnected || v.center.expires <= clock"
          class="link danger"
          @click="refresh"
        >
          {{ t(v.center.expires <= clock ? 'leaseExpired' : 'cached') }}
        </button>
        <div v-if="dropped.length" class="drop flex items-center justify-between">
          {{ t('files', { n: dropped.length }) }} · {{ t('choose') }}
          <button class="icon" :title="t('cancel')" @click="discard"><X /></button>
        </div>
        <div v-if="!devices.length" class="center empty">
          <Artwork />
          <h2>{{ t('empty') }}</h2>
          <p v-if="!v.center">{{ t('emptyHint') }}</p>
          <button v-if="host" class="primary" @click="add"><Plus />{{ t('invite') }}</button>
        </div>
        <div v-for="d in devices" :key="d.id" class="item">
          <button
            class="rowmain"
            :title="t('sendTo', { name: d.name })"
            :disabled="sending"
            @click="select(d, 'send')"
          >
            <i class="glyph" :class="{ connected: d.route }"
              ><component
                :is="
                  d.kind === 'phone'
                    ? Smartphone
                    : d.kind === 'web'
                      ? Globe2
                      : d.kind === 'laptop'
                        ? Laptop
                        : Monitor
                "
            /></i>
            <span class="info"
              ><b>{{ d.name }}</b
              ><small>{{
                d.guest || (!v.center && d.kind === 'web')
                  ? t('guest')
                  : d.route
                    ? t(d.route)
                    : d.last
                      ? t('last', { date: fmt(d.last) })
                      : t('offline')
              }}</small></span
            >
            <Send class="plane" />
          </button>
          <button class="icon quiet" :title="t('manage')" @click="select(d, 'edit')">
            <Ellipsis />
          </button>
        </div>
        <p class="drop note" v-if="devices.length && !dropped.length">{{ t('drop') }}</p>
      </template>
      <template v-if="page === 'history'">
        <div class="center empty" v-if="!tasks.length">
          <History />
          <h2>{{ t('emptyHistory') }}</h2>
        </div>
        <div v-for="job in tasks" :key="job.id" class="item transfer">
          <component :is="job.incoming ? FileDown : FileUp" />
          <div class="info">
            <b>{{ job.name }}</b><small>{{ size(job.size) }} · {{ fmt(job.time) }}</small>
            <small v-if="job.status === 'failed'">{{ t('reconnect') }}</small>
            <progress
              v-if="v.jobs.some((j) => j.id === job.id)"
              :value="job.done"
              :max="job.size || 1"
            />
          </div>
          <span :class="{ danger: job.status === 'failed' }">{{ t('status.' + job.status) }}</span>
          <button
            class="icon"
            v-if="v.jobs.some((j) => j.id === job.id)"
            :title="t('cancel')"
            @click="act('cancel', { id: job.id })"
          >
            <X />
          </button>
        </div>
      </template>
      <template v-if="page === 'settings'">
        <AccountPanel
          v-if="v.center"
          :center="v.center"
          :me="v.me"
          :issue="issue"
          :busy="sending"
          :rename="rename"
          :logout="logout"
        />
        <button v-else class="rowmain item" @click="login = true">
          <Monitor />
          <div class="info">
            <b>{{ v.me }}</b><small
              >{{ t(host ? 'groupOwner' : 'member') }} · {{ v.id.slice(0, 12) }}</small
            >
          </div>
          <span>{{ t('signIn') }}</span><ChevronRight />
        </button>
        <button class="switchrow item" role="switch" :aria-checked="v.internet" @click="network">
          <Globe2 />{{ t('network') }}<span class="toggle" :class="{ on: v.internet }" />
        </button>
        <p class="note my-3">{{ t('networkInfo') }}</p>
        <button class="rowmain item" @click="act('inbox')">
          <FolderOpen /><span class="info"
            ><b>{{ t('inbox') }}</b
            ><small>{{ v.inbox }}</small></span
          ><ChevronRight />
        </button>
      </template>
    </section>
    <BatchPanel
      v-if="v.batch"
      :batch="v.batch"
      :fraction="fraction"
      @stop="act('batchStop')"
      @retry="send('batchRetry', v.batch.peer)"
      @clear="act('batchClear')"
    />
    <button v-if="active && page !== 'history'" class="activity" @click="page = 'history'">
      <b>{{ active.name }}</b><span>{{ t('status.' + active.status) }}</span>
      <progress :value="active.done" :max="active.size || 1" />
    </button>
    <footer v-else-if="!v.batch" class="foot">
      <LockKeyhole />{{ t('e2e') }} · {{ t(v.internet ? 'wan' : 'local') }}
    </footer>
    <nav>
      <button
        v-for="tab in tabs"
        :key="tab.key"
        :class="{ current: page === tab.key }"
        @click="page = tab.key"
      >
        <component :is="tab.icon" />{{ t(tab.key) }}
      </button>
    </nav>
  </template>
  <div v-if="req || panel" class="veil" @click.self="!req && close()">
    <section class="sheet stack" role="dialog" aria-modal="true">
      <button v-if="!req" class="icon close" :title="t('close')" @click="close"><X /></button>
      <template v-if="req">
        <h2>
          {{
            t(
              req.type === 'verify'
                ? 'verify'
                : req.type === 'offer'
                  ? 'incoming'
                  : req.kind === 'web'
                    ? 'guestApproval'
                    : 'approval',
            )
          }}
        </h2>
        <b class="break">{{ req.name }}</b>
        <p v-if="req.file" class="break">{{ req.file }} · {{ size(req.size || 0) }}</p>
        <template v-if="req.code"
          ><p v-if="req.type !== 'verify'">{{ t('verify') }}</p>
          <strong class="code">{{ req.code }}</strong></template
        >
        <div class="buttons">
          <button class="secondary" @click="act('answer', { id: req.id, yes: false })">
            {{ t('deny') }}
          </button>
          <button class="primary" @click="act('answer', { id: req.id, yes: true })">
            {{ t(req.file ? 'accept' : 'match') }}
          </button>
        </div>
      </template>
      <template v-else-if="panel === 'internet'">
        <h2>{{ t('network') }}</h2>
        <p>{{ t('networkInfo') }}</p>
        <button
          class="primary"
          @click="
            () => {
              network()
              close()
            }
          "
        >
          {{ t('enableNetwork') }}
        </button>
        <button class="link" @click="close">{{ t('local') }}</button>
      </template>
      <template v-else-if="panel === 'add'">
        <h2>{{ t('invite') }}</h2>
        <button class="primary" @click="panel = 'grant'">{{ t('authorize') }}</button>
        <button v-if="v?.internet" class="secondary" @click="inviteGuest">
          {{ t('inviteGuest') }}
        </button>
        <button v-else class="secondary" @click="panel = 'internet'">
          {{ t('enableNetwork') }}
        </button>
      </template>
      <AccountPanel
        v-else-if="panel === 'grant' && v?.center && v.me"
        initial-grant
        :center="v.center"
        :me="v.me"
        :issue="issue"
        :busy="sending"
        :rename="rename"
        :logout="logout"
      />
      <template v-else-if="panel === 'invite' && v?.invite">
        <h2>{{ t('qr') }}</h2>
        <img v-if="qr" class="qr" :src="qr" :alt="t('invitation')" />
        <template v-if="!v.center"
          ><p>{{ t('code') }}</p>
          <b class="code">{{ v.invite.code }}</b></template
        >
        <small>{{ t('time', { n: countdown(v.invite.until) }) }}</small><button
          class="primary"
          @click="copy"
        >
          <Copy />{{ t('copy') }}
        </button>
      </template>
      <template v-else-if="panel === 'clear' || panel === 'revoke'">
        <h2 class="break">
          {{ panel === 'clear' ? t('sureClear') : t('sure', { name: selected?.name }) }}
        </h2>
        <button class="secondary danger" @click="commit(panel)">
          {{ t(panel === 'clear' ? 'clear' : 'remove') }}
        </button>
      </template>
      <template v-else-if="selected">
        <h2 class="break">{{ selected.name }}</h2>
        <template v-if="panel === 'send'">
          <button class="primary" @click="sendSelected('pick')"><Files />{{ t('attach') }}</button>
          <button class="secondary" @click="sendSelected('folder')">
            <FolderArchive />{{ t('folder') }}
          </button>
        </template>
        <template v-if="panel === 'edit'">
          <small class="break">{{ selected.id }}</small>
          <template v-if="selected.kind !== 'web' || (v?.center && !selected.guest)">
            <label
              >{{ t(v?.center ? 'rename' : 'alias') }}<input v-model="alias" maxlength="30"
            /></label>
            <button
              v-if="selected.kind !== 'web'"
              class="switchrow"
              role="switch"
              :aria-checked="auto"
              @click="auto = !auto"
            >
              {{ t('auto') }}<span class="toggle" :class="{ on: auto }" />
            </button>
            <button class="primary" @click="commit('preference')">{{ t('save') }}</button>
          </template>
          <button v-if="host" class="link danger" @click="panel = 'revoke'">
            {{ t('remove') }}
          </button>
        </template>
      </template>
    </section>
  </div>
  <div v-if="message" class="toast" role="status">{{ message }}</div>
</template>
