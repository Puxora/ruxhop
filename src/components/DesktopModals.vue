<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowUpRight, Copy, Download, Loader2, RefreshCw, RotateCw } from 'lucide-vue-next'
import type { ConnectionInvite } from '../account'
import { formatConnectionCode } from '../utils/connectionCode'
import type { Device, PendingRequest, UpdateInfo, UpdateInstallProgress, View } from '../desktop'
import AccountPanel from '../AccountPanel.vue'
import ConnectionDetails from './ConnectionDetails.vue'
import DeviceIdChip from './DeviceIdChip.vue'
import ModalSheet from './ModalSheet.vue'
import UpdateModalContent from './UpdateModalContent.vue'
import { size } from '../i18n'

const props = defineProps<{
  req?: PendingRequest
  panel: string
  modalTitle: string
  view?: View
  devices: Device[]
  selected?: Device
  alias: string
  auto: boolean
  joinTicket: string
  host: boolean
  sending: boolean
  loggingOut?: boolean
  logoutError?: string
  qr: string
  clock: number
  updateInfo?: UpdateInfo
  updateProgress?: UpdateInstallProgress
  issue: () => Promise<ConnectionInvite>
  rename: (name: string) => Promise<void>
  logout: () => Promise<void>
}>()

const emit = defineEmits<{
  'update:panel': [value: string]
  'update:alias': [value: string]
  'update:auto': [value: boolean]
  'update:joinTicket': [value: string]
  close: []
  answer: [id: string, yes: boolean]
  enableNetwork: []
  inviteGuest: []
  copyInvite: []
  submitJoin: []
  commit: [action: string]
  confirmLogout: []
  confirmLeaveGroup: []
  openUpdateDownload: []
  openUpdateRelease: []
  downloadUpdate: []
  applyUpdate: []
  cancelUpdate: []
  notify: [msg: string]
}>()

const { t } = useI18n()
const countdown = (end: number) => Math.max(0, Math.ceil(end - props.clock))
const updateBusy = computed(
  () =>
    props.panel === 'update' &&
    (props.updateProgress?.stage === 'downloading' ||
      props.updateProgress?.stage === 'verifying' ||
      props.updateProgress?.stage === 'installing'),
)
</script>

<template>
  <ModalSheet
    v-if="req || panel"
    :title="modalTitle"
    :size="!req && panel === 'update' && updateInfo ? 'wide' : 'default'"
    :hide-header="!req && panel === 'update' && Boolean(updateInfo)"
    :dismissible="!req && !(panel === 'logout' && loggingOut) && !updateBusy"
    @close="emit('close')"
  >
    <template v-if="req">
      <div class="modal-center">
        <strong class="break">{{ req.name }}</strong>
        <p v-if="req.file" class="info-sub break">
          {{ req.file }} · {{ size(req.size || 0) }}
          <template v-if="req.batch && req.batch.count > 1">
            · {{ t('batchItemTag', { i: req.batch.index, n: req.batch.count }) }}
          </template>
        </p>
        <template v-if="req.code">
          <p v-if="req.type !== 'verify'" class="info-sub">{{ t('verify') }}</p>
          <strong class="verify-code">{{ req.code }}</strong>
        </template>
      </div>
    </template>

    <template v-else-if="panel === 'internet'">
      <p class="modal-copy">{{ t(view?.center?.relay ? 'privateNetworkInfo' : 'networkInfo') }}</p>
    </template>

    <template v-else-if="panel === 'add'">
      <div class="stack">
        <button type="button" class="btn btn-primary btn-block" @click="emit('update:panel', 'grant')">
          {{ t('authorize') }}
        </button>
        <button
          v-if="view?.internet && !view.center?.relay"
          type="button"
          class="btn btn-secondary btn-block"
          @click="emit('inviteGuest')"
        >
          {{ t('inviteGuest') }}
        </button>
        <button
          v-else-if="!view?.internet"
          type="button"
          class="btn btn-secondary btn-block"
          @click="emit('update:panel', 'internet')"
        >
          {{ t('enableNetwork') }}
        </button>
      </div>
    </template>

    <AccountPanel
      v-else-if="panel === 'grant' && view?.center && view.me"
      initial-grant
      in-modal
      :center="view.center"
      :me="view.me"
      :device-id="view.id"
      :issue="issue"
      :busy="sending"
      :rename="rename"
      :logout="logout"
      @close="emit('close')"
    />

    <template v-else-if="panel === 'invite' && view?.invite">
      <div class="modal-center">
        <div v-if="qr" class="qr-frame">
          <img :src="qr" :alt="t('invitation')" />
        </div>
        <span class="info-sub">{{ t('localCodeLabel') }}</span>
        <strong class="verify-code">{{ formatConnectionCode(view.invite.code) }}</strong>
        <span class="info-sub">{{ t('time', { n: countdown(view.invite.until) }) }}</span>
      </div>
    </template>

    <template v-else-if="panel === 'join'">
      <form class="stack" @submit.prevent="emit('submitJoin')">
        <input
          :value="joinTicket"
          class="text-input"
          :placeholder="t('ticket')"
          :aria-label="t('ticket')"
          autocomplete="off"
          inputmode="numeric"
          maxlength="2048"
          autofocus
          @input="emit('update:joinTicket', ($event.target as HTMLInputElement).value)"
        />
      </form>
    </template>

    <template v-else-if="panel === 'clear' || panel === 'revoke' || panel === 'logout' || panel === 'leaveGroup'">
      <p class="modal-copy break">
        {{
          panel === 'logout'
            ? t('signOutConfirm')
            : panel === 'leaveGroup'
              ? t('leaveGroupConfirm')
              : panel === 'clear'
                ? t('sureClear')
                : t('sure', { name: selected?.name })
        }}
      </p>
      <p v-if="panel === 'logout' && logoutError" class="banner is-danger" role="alert">
        {{ logoutError }}
      </p>
    </template>

    <template v-else-if="panel === 'update' && updateInfo">
      <UpdateModalContent :update-info="updateInfo" :progress="updateProgress" />
    </template>

    <template v-else-if="selected && panel === 'edit'">
      <div class="stack">
        <DeviceIdChip
          :id="selected.id"
          @copied="emit('notify', t('copied'))"
          @failed="emit('notify', t('copyFailed'))"
        />
        <ConnectionDetails
          :link="devices.find((d) => d.id === selected?.id)?.link"
          :center="view?.center"
          :idle="t('noLink')"
        />
        <template v-if="selected.kind !== 'web' || (view?.center && !selected.guest)">
          <label class="field-label">
            {{ t(view?.center ? 'rename' : 'alias') }}
            <input
              :value="alias"
              class="text-input"
              maxlength="30"
              @input="emit('update:alias', ($event.target as HTMLInputElement).value)"
            />
          </label>
          <button
            v-if="selected.kind !== 'web' && !(view?.autoAll ?? true)"
            type="button"
            class="switch-row"
            role="switch"
            :aria-checked="auto"
            @click="emit('update:auto', !auto)"
          >
            <span>{{ t('auto') }}</span>
            <span class="toggle-track" :class="{ 'is-on': auto }" />
          </button>
        </template>
      </div>
    </template>

    <template
      v-if="
        req ||
        panel === 'internet' ||
        (panel === 'invite' && view?.invite) ||
        panel === 'join' ||
        panel === 'clear' ||
        panel === 'revoke' ||
        panel === 'logout' ||
        panel === 'leaveGroup' ||
        (panel === 'update' && updateInfo) ||
        (selected && panel === 'edit')
      "
      #footer
    >
      <div v-if="req" class="btn-row">
        <button
          type="button"
          class="btn btn-secondary"
          @click="emit('answer', req.id, false)"
        >
          {{ t('deny') }}
        </button>
        <button
          type="button"
          class="btn btn-primary"
          @click="emit('answer', req.id, true)"
        >
          {{ t(req.file ? 'accept' : 'match') }}
        </button>
      </div>

      <div v-else-if="panel === 'internet'" class="btn-row">
        <button type="button" class="btn btn-secondary" @click="emit('close')">
          {{ t('local') }}
        </button>
        <button type="button" class="btn btn-primary" @click="emit('enableNetwork')">
          {{ t('enableNetwork') }}
        </button>
      </div>

      <button
        v-else-if="panel === 'invite' && view?.invite"
        type="button"
        class="btn btn-primary btn-block"
        @click="emit('copyInvite')"
      >
        <Copy />{{ t('copy') }}
      </button>

      <div v-else-if="panel === 'join'" class="btn-row">
        <button type="button" class="btn btn-secondary" @click="emit('close')">
          {{ t('cancel') }}
        </button>
        <button
          type="button"
          class="btn btn-primary"
          :disabled="!joinTicket.trim()"
          @click="emit('submitJoin')"
        >
          {{ t('joinShort') }}
        </button>
      </div>

      <div v-else-if="panel === 'leaveGroup'" class="btn-row">
        <button type="button" class="btn btn-secondary" :disabled="sending" @click="emit('close')">
          {{ t('cancel') }}
        </button>
        <button type="button" class="btn btn-danger" :disabled="sending" @click="emit('confirmLeaveGroup')">
          {{ t('leaveGroup') }}
        </button>
      </div>

      <div v-else-if="panel === 'logout'" class="btn-row">
        <button
          type="button"
          class="btn btn-secondary"
          :disabled="sending || loggingOut"
          @click="emit('close')"
        >
          {{ t('cancel') }}
        </button>
        <button
          type="button"
          class="btn btn-danger"
          :disabled="sending || loggingOut"
          @click="emit('confirmLogout')"
        >
          <Loader2 v-if="loggingOut" class="btn-spin" />
          <span>{{ t(loggingOut ? 'signingOut' : 'signOut') }}</span>
        </button>
      </div>

      <div v-else-if="panel === 'clear' || panel === 'revoke'" class="btn-row">
        <button type="button" class="btn btn-secondary" @click="emit('close')">
          {{ t('cancel') }}
        </button>
        <button type="button" class="btn btn-danger" @click="emit('commit', panel)">
          {{ t(panel === 'clear' ? 'clear' : 'remove') }}
        </button>
      </div>

      <div v-else-if="panel === 'update' && updateInfo" class="update-footer-bar">
        <button
          v-if="updateInfo.downloadUrl && !updateBusy"
          type="button"
          class="update-release-link"
          @click="emit('openUpdateRelease')"
        >
          <span>{{ t('viewReleasePage') }}</span>
          <ArrowUpRight class="update-link-ico" />
        </button>

        <div class="update-footer-actions">
          <template v-if="updateProgress?.stage === 'downloading'">
            <button type="button" class="btn btn-secondary update-btn" @click="emit('cancelUpdate')">
              {{ t('cancel') }}
            </button>
          </template>

          <template v-else-if="updateProgress?.stage === 'verifying' || updateProgress?.stage === 'installing'">
            <button type="button" class="btn btn-primary update-btn" disabled>
              <Loader2 class="btn-spin" />
              <span>{{ t(updateProgress.stage === 'verifying' ? 'updateVerifying' : 'updateInstalling') }}</span>
            </button>
          </template>

          <template v-else-if="updateProgress?.stage === 'ready'">
            <button type="button" class="btn btn-secondary update-btn" @click="emit('close')">
              {{ t('restartLater') }}
            </button>
            <button type="button" class="btn btn-primary update-btn" @click="emit('applyUpdate')">
              <RotateCw class="update-btn-ico" />
              <span>{{ t('restartToUpdate') }}</span>
            </button>
          </template>

          <template v-else-if="updateProgress?.stage === 'error' && updateInfo.canSelfUpdate">
            <button type="button" class="btn btn-secondary update-btn" @click="emit('openUpdateDownload')">
              {{ t('downloadInBrowser') }}
            </button>
            <button
              type="button"
              class="btn btn-primary update-btn"
              @click="updateProgress.error === 'updateBusy' ? emit('applyUpdate') : emit('downloadUpdate')"
            >
              <RefreshCw class="update-btn-ico" />
              <span>{{ t(updateProgress.error === 'updateBusy' ? 'restartToUpdate' : 'retryUpdate') }}</span>
            </button>
          </template>

          <template v-else-if="updateInfo.canSelfUpdate">
            <button type="button" class="btn btn-secondary update-btn" @click="emit('close')">
              {{ t('remindLater') }}
            </button>
            <button type="button" class="btn btn-primary update-btn" @click="emit('downloadUpdate')">
              <Download class="update-btn-ico" />
              <span>{{ t('updateNow') }}</span>
            </button>
          </template>

          <template v-else>
            <button type="button" class="btn btn-secondary update-btn" @click="emit('close')">
              {{ t('remindLater') }}
            </button>
            <button type="button" class="btn btn-primary update-btn" @click="emit('openUpdateDownload')">
              <Download v-if="updateInfo.downloadUrl" class="update-btn-ico" />
              <ArrowUpRight v-else class="update-btn-ico" />
              <span>{{ t(updateInfo.downloadUrl ? 'downloadUpdate' : 'viewReleasePage') }}</span>
            </button>
          </template>
        </div>
      </div>

      <div v-else-if="selected && panel === 'edit'" class="btn-row">
        <button
          v-if="host"
          type="button"
          class="btn btn-danger-soft"
          @click="emit('update:panel', 'revoke')"
        >
          {{ t('remove') }}
        </button>
        <button
          v-else-if="!view?.center"
          type="button"
          class="btn btn-danger-soft"
          @click="emit('update:panel', 'leaveGroup')"
        >
          {{ t('leaveGroup') }}
        </button>
        <button
          v-if="selected.kind !== 'web' || (view?.center && !selected.guest)"
          type="button"
          class="btn btn-primary"
          @click="emit('commit', 'preference')"
        >
          {{ t('save') }}
        </button>
      </div>
    </template>
  </ModalSheet>
</template>

<style scoped>
.modal-center {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  text-align: center;
}

.modal-copy {
  margin: 0;
  font-size: 13.5px;
  color: var(--ink-secondary);
  line-height: 1.55;
  text-align: center;
}

.update-footer-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding-top: 4px;
}

.update-release-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 6px 4px;
  border: none;
  background: transparent;
  color: var(--muted);
  font: inherit;
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  white-space: nowrap;
  transition: color 140ms ease;
}

.update-release-link:hover {
  color: var(--ink);
}

.update-link-ico {
  width: 14px;
  height: 14px;
  flex-shrink: 0;
}

.update-footer-actions {
  margin-left: auto;
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.update-btn {
  flex: 0 0 auto;
  padding-inline: 16px;
}

.update-btn-ico {
  width: 15px;
  height: 15px;
  flex-shrink: 0;
}

.btn-spin {
  width: 15px;
  height: 15px;
  animation: spin 0.9s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
