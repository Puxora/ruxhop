<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { Loader2 } from 'lucide-vue-next'
import type { BatchInfo, Center, ConnectionInvite } from '../account'
import type { ConnectionRequest } from '../web/connections'
import type { Member } from '../web/directory'
import type { LinkInfo } from '../utils/links'
import AccountPanel from '../AccountPanel.vue'
import ConnectionDetails from './ConnectionDetails.vue'
import DeviceIdChip from './DeviceIdChip.vue'
import ModalSheet from './ModalSheet.vue'
import { size } from '../i18n'

export interface GuestOffer {
  name: string
  size: number
  sender: string
  batch?: BatchInfo
}

defineProps<{
  panel: string
  modalTitle: string
  offer?: GuestOffer
  connectionRequest?: ConnectionRequest
  directory?: Center
  me?: Member
  selected?: Member
  alias: string
  links: Record<string, LinkInfo>
  busy: boolean
  loggingOut?: boolean
  grant: () => Promise<ConnectionInvite>
  rename: (name: string) => Promise<void>
  logout: () => Promise<void>
}>()

const emit = defineEmits<{
  'update:panel': [value: string]
  'update:alias': [value: string]
  close: []
  answer: [yes: boolean]
  answerConnection: [yes: boolean]
  edit: [forget: boolean]
  clearRecords: []
  confirmLogout: []
  notify: [msg: string]
}>()

const { t } = useI18n()
</script>

<template>
  <ModalSheet
    v-if="panel || offer || connectionRequest"
    :title="connectionRequest && !offer ? t('joinDevice') : modalTitle"
    :dismissible="!offer && !connectionRequest && !(panel === 'logout' && loggingOut)"
    @close="emit('close')"
  >
    <template v-if="offer">
      <div class="modal-center">
        <strong class="break">{{ offer.name }}</strong>
        <span class="info-sub">
          {{ size(offer.size) }}
          <template v-if="offer.batch && offer.batch.count > 1">
            · {{ t('batchItemTag', { i: offer.batch.index, n: offer.batch.count }) }}
          </template>
        </span>
      </div>
    </template>

    <div v-else-if="connectionRequest" class="modal-center">
      <strong class="break">{{ connectionRequest.name }}</strong>
      <span class="info-sub">{{ t('verify') }}</span>
      <strong class="verify-code">{{ connectionRequest.verify }}</strong>
    </div>

    <AccountPanel
      v-else-if="directory && me && panel === 'grant'"
      :center="directory"
      :me="me.name"
      :device-id="me.id"
      initial-grant
      in-modal
      :issue="grant"
      :busy="busy"
      :rename="rename"
      :logout="logout"
    />

    <template v-else-if="selected && panel === 'edit'">
      <div class="stack">
        <DeviceIdChip
          :id="selected.id"
          @copied="emit('notify', t('copied'))"
          @failed="emit('notify', t('copyFailed'))"
        />
        <ConnectionDetails :link="links[selected.id]" :center="directory" :idle="t('noLink')" />
        <label class="field-label">
          {{ t('rename') }}
          <input
            :value="alias"
            class="text-input"
            maxlength="30"
            @input="emit('update:alias', ($event.target as HTMLInputElement).value)"
          />
        </label>
      </div>
    </template>

    <template v-else-if="panel === 'remove'">
      <p class="modal-copy break">{{ t('sure', { name: selected?.name }) }}</p>
    </template>

    <template v-else-if="panel === 'clear'">
      <p class="modal-copy">{{ t('sureClear') }}</p>
    </template>

    <template v-else-if="panel === 'logout'">
      <p class="modal-copy">{{ t('signOutConfirm') }}</p>
    </template>

    <template
      v-if="
        offer || connectionRequest ||
        (selected && panel === 'edit') ||
        panel === 'remove' ||
        panel === 'clear' ||
        panel === 'logout'
      "
      #footer
    >
      <div v-if="offer" class="btn-row">
        <button type="button" class="btn btn-secondary" @click="emit('answer', false)">
          {{ t('deny') }}
        </button>
        <button type="button" class="btn btn-primary" @click="emit('answer', true)">
          {{ t('accept') }}
        </button>
      </div>

      <div v-else-if="connectionRequest" class="btn-row">
        <button type="button" class="btn btn-secondary" @click="emit('answerConnection', false)">
          {{ t('deny') }}
        </button>
        <button type="button" class="btn btn-primary" @click="emit('answerConnection', true)">
          {{ t('approveJoin') }}
        </button>
      </div>

      <div v-else-if="selected && panel === 'edit'" class="btn-row">
        <button
          type="button"
          class="btn btn-danger-soft"
          @click="emit('update:panel', 'remove')"
        >
          {{ t('remove') }}
        </button>
        <button
          type="button"
          class="btn btn-primary"
          :disabled="!alias.trim()"
          @click="emit('edit', false)"
        >
          {{ t('save') }}
        </button>
      </div>

      <div v-else-if="panel === 'remove'" class="btn-row">
        <button type="button" class="btn btn-secondary" @click="emit('close')">
          {{ t('cancel') }}
        </button>
        <button type="button" class="btn btn-danger" @click="emit('edit', true)">
          {{ t('remove') }}
        </button>
      </div>

      <div v-else-if="panel === 'clear'" class="btn-row">
        <button type="button" class="btn btn-secondary" @click="emit('close')">
          {{ t('cancel') }}
        </button>
        <button type="button" class="btn btn-danger" @click="emit('clearRecords')">
          {{ t('clear') }}
        </button>
      </div>

      <div v-else-if="panel === 'logout'" class="btn-row">
        <button
          type="button"
          class="btn btn-secondary"
          :disabled="busy || loggingOut"
          @click="emit('close')"
        >
          {{ t('cancel') }}
        </button>
        <button
          type="button"
          class="btn btn-danger"
          :disabled="busy || loggingOut"
          @click="emit('confirmLogout')"
        >
          <Loader2 v-if="loggingOut" class="btn-spin" />
          <span>{{ t(loggingOut ? 'signingOut' : 'signOut') }}</span>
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
  gap: 6px;
  text-align: center;
}

.modal-copy {
  margin: 0;
  font-size: 13.5px;
  color: var(--ink-secondary);
  text-align: center;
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
