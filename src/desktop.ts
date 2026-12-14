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
  me?: string
  owner?: string
  revoked: boolean
  internet: boolean
  devices: Device[]
  inbox: string
  invite?: { ticket: string; code: string; until: number }
  requests: Request[]
  jobs: Job[]
  recent: Job[]
  joining?: string
  error?: string
}
export function useDesktop() {
  const { t, locale, te } = useI18n()
  const view = ref<View>(),
    message = ref(''),
    clock = ref(Date.now() / 1000),
    dropped = ref<string[]>([])
  const pending = computed(() => view.value?.requests[0]),
    host = computed(
      () => !!view.value && (!!view.value.center || view.value.id === view.value.owner),
    )
  const sending = ref(false)
  let timer = 0,
    notice = 0,
    off: UnlistenFn | undefined,
    stamp = 0,
    rendered = 0
  const call = (op: string, args: Record<string, unknown> = {}) =>
    invoke<View>('device', { args: { op, ...args } })
  function notify(s: string) {
    message.value = s
    clearTimeout(notice)
    notice = window.setTimeout(() => (message.value = ''), 4000)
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
    if (op === 'drop') dropped.value = []
    try {
      await act(op, { id })
    } finally {
      sending.value = false
    }
  }
  async function discard() {
    dropped.value = []
    await act('discard')
  }
  const labels = () => act('labels', { show: t('tray.show'), quit: t('tray.quit') })
  watch(locale, labels)
  onMounted(async () => {
    await act('view')
    void labels()
    timer = window.setInterval(() => {
      clock.value = Date.now() / 1000
      void act('view')
    }, 600)
    off = await listen('files-ready', async () => {
      dropped.value = await invoke<string[]>('device', { args: { op: 'dropInfo' } })
    })
  })
  onBeforeUnmount(() => {
    clearInterval(timer)
    clearTimeout(notice)
    off?.()
  })
  return { view, message, clock, pending, host, sending, dropped, notify, act, send, discard }
}
