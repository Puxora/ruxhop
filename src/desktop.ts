import { ref, computed, onMounted, onBeforeUnmount, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type { Center, Batch } from './account'

export interface Device {
  guest?: boolean
  id: string
  name: string
  kind: string
  auto: boolean
  route: string | null
  last?: number
}

export interface Job {
  id: string
  name: string
  size: number
  done: number
  status: string
  incoming: boolean
  time: number
  peer: string
  path?: string
}

interface Request {
  id: string
  type: string
  code?: string
  name: string
  kind?: string
  file?: string
  size?: number
  until: number
}

export interface View {
  center?: Center
  batch?: Batch
  id: string
  hostname?: string
  me?: string
  owner?: string
  revoked: boolean
  internet: boolean
  autoAll?: boolean
  autostart?: boolean
  contextMenu?: boolean
  canContextMenu?: boolean
  devices: Device[]
  inbox: string
  invite?: { ticket: string; code: string; until: number }
  requests: Request[]
  jobs: Job[]
  recent: Job[]
  joining?: string
  error?: string
}

export interface DropInfo {
  names: string[]
  size: number
  approx?: boolean
}

export function useDesktop() {
  const { t, locale, te } = useI18n()
  const view = ref<View>()
  const message = ref('')
  const clock = ref(Date.now() / 1000)
  const dropped = ref<string[]>([])
  const droppedSize = ref(0)
  const droppedApprox = ref(false)
  const dropSource = ref<'drop' | 'context'>('drop')
  const dragging = ref(false)
  const pending = computed(() => view.value?.requests[0])
  const host = computed(
    () => !!view.value && (!!view.value.center || view.value.id === view.value.owner),
  )
  const sending = ref(false)

  let timer = 0
  let notice = 0
  let offReady: UnlistenFn | undefined
  let offHover: UnlistenFn | undefined
  let stamp = 0
  let rendered = 0

  const call = (op: string, args: Record<string, unknown> = {}) =>
    invoke<View>('device', { args: { op, ...args } })

  function notify(s: string) {
    message.value = s
    clearTimeout(notice)
    notice = window.setTimeout(() => (message.value = ''), 3600)
  }

  async function act(op: string, args: Record<string, unknown> = {}) {
    const n = ++stamp
    try {
      const data = await call(op, args)
      if (n >= rendered) {
        view.value = data
        rendered = n
      }
      return true
    } catch (e) {
      notify(t(te('error.' + e) ? 'error.' + e : 'error.failed'))
      return false
    }
  }

  watch(
    () => view.value?.error,
    (code) => {
      if (code) {
        notify(t(te('error.' + code) ? 'error.' + code : 'error.failed'))
        void act('dismiss')
      }
    },
  )

  async function send(op: string, id: string) {
    if (sending.value) return
    sending.value = true
    if (op === 'drop') {
      dropped.value = []
      droppedSize.value = 0
      droppedApprox.value = false
    }
    try {
      await act(op, { id })
    } finally {
      sending.value = false
    }
  }

  async function discard() {
    dropped.value = []
    droppedSize.value = 0
    droppedApprox.value = false
    await act('discard')
  }

  const labels = () =>
    act('labels', {
      show: t('tray.show'),
      quit: t('tray.quit'),
      contextMenuLabel: t('contextMenuLabel'),
    })
  watch(locale, labels)

  async function pullDropInfo(source: 'drop' | 'context') {
    const info = await invoke<DropInfo>('device', { args: { op: 'dropInfo' } }).catch(() => ({
      names: [],
      size: 0,
      approx: false,
    }))
    if (info.names.length) {
      dropSource.value = source
      droppedSize.value = info.size || 0
      droppedApprox.value = Boolean(info.approx)
      dropped.value = info.names
    }
  }

  onMounted(async () => {
    await act('view')
    void labels()
    void pullDropInfo('context')
    const tick = () => {
      clock.value = Date.now() / 1000
      void act('view')
      const busyNow = Boolean(view.value?.jobs.length || view.value?.batch?.running)
      timer = window.setTimeout(tick, busyNow ? 280 : 750)
    }
    timer = window.setTimeout(tick, 400)
    offReady = await listen<string>('files-ready', async (event) => {
      dragging.value = false
      const source = event.payload === 'context' ? 'context' : 'drop'
      await pullDropInfo(source)
    })
    offHover = await listen<boolean>('files-hover', (event) => {
      dragging.value = Boolean(event.payload)
    })
  })

  onBeforeUnmount(() => {
    clearTimeout(timer)
    clearTimeout(notice)
    offReady?.()
    offHover?.()
  })

  return {
    view,
    message,
    clock,
    pending,
    host,
    sending,
    dropped,
    droppedSize,
    droppedApprox,
    dropSource,
    dragging,
    notify,
    act,
    send,
    discard,
  }
}
