<script setup lang="ts">
import { ref, shallowRef, onUnmounted, computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  Globe2,
  QrCode,
  FileUp,
  LockKeyhole,
  Download,
  X,
  Ellipsis,
  Send,
  Monitor,
  Settings2,
  RefreshCw,
} from 'lucide-vue-next'
import Artwork from './Artwork.vue'
import Scanner from './Scanner.vue'
import AccountPanel from './AccountPanel.vue'
import CenterLogin from './CenterLogin.vue'
import BatchPanel from './BatchPanel.vue'
import { useDirectory, type Member } from './web/directory'
import type { Credentials } from './account'
import { useBatch, WEB_LIMIT } from './web/batch'
import { size } from './i18n'
import type { Guest } from './wasm/relayleaf_web'
const { t, te } = useI18n()
const invitation = ref(''),
  name = ref(t('guestName'))
type JoinStep = 'guestModule' | 'guestInit' | 'guestLookup' | 'guestConnect' | 'guestApproval'
const joinStep = ref<JoinStep>()
const joinError = ref('')
const guest = shallowRef<Guest>(),
  message = ref(''),
  code = ref(''),
  owner = ref(''),
  remaining = ref(60)
const input = ref<HTMLInputElement>(),
  scanning = ref(false)
const downloads = ref<{ url: string; name: string; size: number }[]>([])
const offer = ref<{ name: string; size: number; sender: string }>()
const signing = ref(false),
  panel = ref(''),
  selected = ref<Member>(),
  alias = ref(''),
  target = ref(''),
  grantText = ref('')
const { batch, send, stop, clear, progress, total } = useBatch()
const busy = computed(() => !!batch.value?.running)
const {
  directory,
  endpoint,
  me,
  peers,
  restoring,
  expired,
  login,
  sync,
  remove,
  rename,
  logout,
  grant,
} = useDirectory(handle, reset, error)
watch(
  () => directory.value?.account,
  () => {
    panel.value = ''
  },
)
let clock = 0,
  allow: (value: boolean) => void = () => {}
function clearFile(index: number) {
  const file = downloads.value.splice(index, 1)[0]
  if (file) URL.revokeObjectURL(file.url)
}
function reset() {
  answer(false)
  panel.value = ''
  clear()
  while (downloads.value.length) clearFile(0)
}
function choose(id: string) {
  target.value = id
  input.value?.click()
}
function scanned(value: string) {
  scanning.value = false
  if (value.startsWith('relayleaf:login:1:')) {
    grantText.value = value
    signing.value = true
  } else invitation.value = value
}
async function signIn(data: Credentials) {
  await login(data)
  signing.value = false
  message.value = grantText.value = invitation.value = ''
}
async function edit(forget: boolean) {
  try {
    if (!selected.value) return
    if (forget) await remove(selected.value.id)
    else await rename(alias.value.trim(), selected.value.id)
    panel.value = ''
  } catch (e) {
    error(e)
  }
}
function answer(yes: boolean) {
  allow(yes)
  offer.value = undefined
}
function handle(raw: string, bytes: Uint8Array<ArrayBuffer>) {
  const e = JSON.parse(raw)
  switch (e.type) {
    case 'lookup':
      joinStep.value = 'guestLookup'
      break
    case 'connecting':
      joinStep.value = 'guestConnect'
      break
    case 'code':
      joinStep.value = 'guestApproval'
      code.value = e.code
      break
    case 'paired':
      owner.value = e.owner.name
      break
    case 'progress':
      progress.value = e.done
      break
    case 'offer':
      if (
        offer.value ||
        downloads.value.length >= 100 ||
        downloads.value.reduce((n, d) => n + d.size, 0) + e.file.size > 3 * WEB_LIMIT
      ) {
        error('downloadsFull')
        return false
      }
      offer.value = {
        ...e.file,
        sender: peers.value.find((m) => m.id === e.peer)?.name || owner.value,
      }
      return new Promise((resolve) => {
        allow = resolve
        setTimeout(() => {
          if (allow === resolve) answer(false)
        }, 95000)
      })
    case 'download':
      downloads.value.push({
        name: e.file.name,
        size: e.file.size,
        url: URL.createObjectURL(new Blob([bytes])),
      })
      break
    case 'withdrawn':
      answer(false)
      break
    case 'failed':
      answer(false)
      message.value = t('error.failed')
  }
}
function error(e: unknown) {
  message.value = t(te('error.' + e) ? 'error.' + e : 'error.failed')
}
function stopScan() {
  scanning.value = false
}
function reload() {
  window.location.reload()
}
function disconnect() {
  clearInterval(clock)
  reset()
  void guest.value?.close()
  guest.value = undefined
  code.value = ''
  owner.value = ''
}
async function join() {
  if (joinStep.value || guest.value) return
  if (invitation.value.trim().startsWith('relayleaf:login:1:'))
    return scanned(invitation.value.trim())
  message.value = ''
  joinError.value = ''
  joinStep.value = 'guestModule'
  stopScan()
  try {
    const api = await import('./wasm/relayleaf_web')
    await api.default()
    joinStep.value = 'guestInit'
    guest.value = await api.join(invitation.value.trim(), name.value.trim(), handle)
    invitation.value = ''
    remaining.value = 60
    const end = Date.now() + 3600000
    clock = window.setInterval(() => {
      remaining.value = Math.ceil((end - Date.now()) / 60000)
      if (remaining.value <= 0) disconnect()
    }, 3000)
  } catch (e) {
    // Keep the invitation for retries. Never surface exceptions or invitation contents.
    const key =
      typeof e === 'string' && ['invite', 'name', 'denied'].includes(e) ? e : joinStep.value
    joinError.value = 'error.' + key
  } finally {
    joinStep.value = undefined
    code.value = ''
  }
}
async function pick() {
  const files = Array.from(input.value?.files || [])
  if (input.value) input.value.value = ''
  const ep = guest.value || endpoint.value
  if (!ep || !files.length) return
  message.value = ''
  await send(ep, target.value, files).catch(error)
}
async function retry() {
  const ep = guest.value || endpoint.value
  if (ep && batch.value) await send(ep, batch.value.peer).catch(error)
}
onUnmounted(disconnect)
</script>
<template>
  <input hidden ref="input" type="file" multiple @change="pick" />
  <div v-if="restoring && !directory" class="center">{{ t('loading') }}</div>
  <CenterLogin
    v-else-if="signing"
    :initial-code="grantText"
    :submit="signIn"
    @back="
      () => {
        signing = false
        grantText = ''
      }
    "
  />
  <section v-else :class="[directory ? '' : 'setup', 'scroll']">
    <template v-if="directory && me">
      <div class="heading flex items-center">
        <h1 class="grow">{{ t('home') }}</h1>
        <button class="icon" :title="t('refresh')" @click="sync"><RefreshCw /></button>
        <button class="icon filled" :title="t('settings')" @click="panel = 'settings'">
          <Settings2 />
        </button>
      </div>
      <small v-if="directory.temporary">{{ t('temporaryMode') }}</small>
      <button v-if="directory.disconnected || expired" class="link danger" @click="sync">
        {{ t(expired ? 'leaseExpired' : 'cached') }}
      </button>
      <div v-if="!peers.length" class="center empty">
        <Artwork />
        <h2>{{ t('empty') }}</h2>
        <button v-if="!directory.temporary" class="primary" @click="panel = 'grant'">
          {{ t('authorize') }}
        </button>
      </div>
      <div class="item" v-for="d in peers" :key="d.id">
        <button
          class="rowmain"
          :title="t('sendTo', { name: d.name })"
          :disabled="busy || expired"
          @click="choose(d.id)"
        >
          <i class="glyph" :class="{ connected: d.online && !directory.disconnected }"
            ><component :is="d.kind === 'web' ? Globe2 : Monitor"
          /></i>
          <span class="info"
            ><b>{{ d.name }}</b
            ><small>{{
              t(directory.disconnected ? 'unknownPresence' : d.online ? 'online' : 'offline')
            }}</small></span
          >
          <Send class="plane" />
        </button>
        <button
          v-if="!directory.temporary"
          class="icon quiet"
          :title="t('manage')"
          @click="
            () => {
              selected = d
              alias = d.name
              panel = 'edit'
            }
          "
        >
          <Ellipsis />
        </button>
      </div>
    </template>
    <template v-else-if="guest">
      <div class="item">
        <Globe2 />
        <div class="info">
          <b>{{ owner }}</b><small>{{ t('until', { n: remaining }) }}</small>
        </div>
        <button class="icon" :title="t('disconnect')" @click="disconnect"><X /></button>
      </div>
      <div class="stack my-5">
        <button class="primary" :disabled="busy" @click="choose('')">
          <FileUp />{{ t('shareFile') }}
        </button>
      </div>
    </template>
    <template v-else-if="joinStep"
      ><Artwork />
      <h1 aria-live="polite">{{ t(code ? 'verify' : 'joinStep.' + joinStep) }}</h1>
      <div class="stack">
        <b v-if="code" class="code">{{ code }}</b>
        <p v-if="code">{{ t('wait') }}</p>
        <button class="link" @click="reload">{{ t('cancel') }}</button>
      </div>
    </template>
    <template v-else>
      <Scanner
        v-if="scanning"
        @result="scanned"
        @error="
          () => {
            scanning = false
            error('camera')
          }
        "
      />
      <Artwork v-else-if="!joinError" />
      <h1>{{ t('guestTitle') }}</h1>
      <form class="stack" @submit.prevent="join">
        <p v-if="joinError" class="join-error" role="alert">{{ t(joinError) }}</p>
        <p v-else>{{ t('guestDesc') }}</p>
        <input v-model="name" :aria-label="t('myName')" required maxlength="30" />
        <div class="field">
          <input
            v-model="invitation"
            :placeholder="t('guestPlaceholder')"
            maxlength="2048"
            required
          />
          <button
            class="icon"
            type="button"
            :title="t('scan')"
            @click="
              () => {
                scanning = !scanning
                joinError = message = ''
              }
            "
          >
            <component :is="scanning ? X : QrCode" />
          </button>
        </div>
        <button :disabled="!invitation.trim() || !name.trim()" class="primary">
          <LockKeyhole />{{ t(joinError ? 'retry' : 'guestJoin') }}
        </button>
        <button
          class="link"
          type="button"
          @click="
            () => {
              stopScan()
              signing = true
            }
          "
        >
          {{ t('signIn') }}
        </button>
        <small>{{ t('networkInfo') }}</small>
      </form>
    </template>
    <div class="item" v-for="(download, index) in downloads" :key="download.url">
      <a class="rowmain" :download="download.name" :href="download.url">
        <Download /><span class="info"
          ><b>{{ download.name }}</b
          ><small>{{ t('download') }} · {{ size(download.size) }}</small></span
        >
      </a>
      <button class="icon" :title="t('close')" @click="clearFile(index)"><X /></button>
    </div>
  </section>
  <div v-if="panel || offer" class="veil" @click.self="!offer && (panel = '')">
    <section class="sheet stack" role="dialog" aria-modal="true">
      <button v-if="!offer" class="icon close" :title="t('close')" @click="panel = ''">
        <X />
      </button>
      <template v-if="offer">
        <h2 class="break">{{ offer.sender }} · {{ t('incoming') }}</h2>
        <b class="break">{{ offer.name }} · {{ size(offer.size) }}</b>
        <div class="buttons">
          <button class="secondary" @click="answer(false)">{{ t('deny') }}</button>
          <button class="primary" @click="answer(true)">{{ t('accept') }}</button>
        </div>
      </template>
      <AccountPanel
        v-else-if="directory && me && (panel === 'settings' || panel === 'grant')"
        :center="directory"
        :me="me.name"
        :initial-grant="panel === 'grant'"
        :issue="grant"
        :busy="busy"
        :rename="rename"
        :logout="logout"
      />
      <template v-else-if="selected && panel === 'edit'">
        <h2>{{ t('manage') }}</h2>
        <small class="break">{{ selected.id }}</small>
        <label>{{ t('rename') }}<input v-model="alias" maxlength="30" /></label>
        <button class="primary" :disabled="!alias.trim()" @click="edit(false)">
          {{ t('save') }}
        </button>
        <button class="link danger" @click="panel = 'remove'">{{ t('remove') }}</button>
      </template>
      <template v-else-if="panel === 'remove'">
        <h2 class="break">{{ t('sure', { name: selected?.name }) }}</h2>
        <button class="secondary danger" @click="edit(true)">{{ t('remove') }}</button>
      </template>
    </section>
  </div>
  <button v-if="message" role="status" class="toast" @click="message = ''">{{ message }}</button>
  <progress v-if="busy" :aria-label="t('fileProgress')" :value="progress" :max="total || 1" />
  <BatchPanel
    v-if="batch"
    :batch="batch"
    :fraction="progress / (total || 1)"
    @retry="retry"
    @clear="clear"
    @stop="stop"
  />
  <footer class="foot">
    <Globe2 />{{ t(directory ? 'accountLimit' : 'webLimit') }} · {{ t('buildVersion') }}
  </footer>
</template>
