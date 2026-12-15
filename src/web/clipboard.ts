import { onBeforeUnmount, onMounted, ref } from 'vue'
import type { ClipboardDisplayItem } from '../components/ClipboardPanel.vue'
import { saveFiles } from './saveFiles'
import type { Guest } from '../wasm/ruxhop_web'

export interface WebClipboardItem extends ClipboardDisplayItem {
  hash?: string
  blob?: Blob
}

type ClipboardEndpoint = Guest & {
  send_clipboard?: (peer: string, kind: string, data: Uint8Array) => Promise<void>
  pull_clipboard?: (peer: string, since: number, knownHashesJson: string) => Promise<number>
}

interface UseWebClipboardOptions {
  getEndpoint: () => Guest | undefined
  getTargets: (pull?: boolean) => string[]
  getMyName: () => string
  isOnClipboardPage: () => boolean
  isBusy: () => boolean
  reconnect: () => Promise<boolean>
  t: (key: string) => string
  notify: (msg: string) => void
  onError: (code: unknown) => void
}

function withTimeout<T>(promise: Promise<T>, ms: number): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const id = window.setTimeout(() => reject(new Error('timeout')), ms)
    promise.then(
      (v) => {
        window.clearTimeout(id)
        resolve(v)
      },
      (err) => {
        window.clearTimeout(id)
        reject(err)
      },
    )
  })
}

async function sha256Hex(bytes: Uint8Array): Promise<string | undefined> {
  if (typeof crypto === 'undefined' || !crypto.subtle) return undefined
  try {
    const buf = await crypto.subtle.digest('SHA-256', bytes.slice())
    return Array.from(new Uint8Array(buf), (b) => b.toString(16).padStart(2, '0')).join('')
  } catch {
    return undefined
  }
}

export function useWebClipboard(opts: UseWebClipboardOptions) {
  const items = ref<WebClipboardItem[]>([])
  const unread = ref(0)
  const sending = ref(false)
  const syncing = ref(false)
  let seq = 0
  let lastPullAt = 0
  let keepaliveTimer = 0

  function push(entry: WebClipboardItem, countUnread = true) {
    const prevIdx = entry.hash ? items.value.findIndex((i) => i.hash === entry.hash) : -1
    if (prevIdx !== -1) {
      const [removed] = items.value.splice(prevIdx, 1)
      if (removed?.imageUrl?.startsWith('blob:')) URL.revokeObjectURL(removed.imageUrl)
    }
    items.value.unshift(entry)
    items.value.sort((a, b) => b.time - a.time)
    let images = 0
    const kept: WebClipboardItem[] = []
    for (const item of items.value) {
      if (item.kind === 'image/png') {
        images += 1
        if (images > 10) {
          if (item.imageUrl?.startsWith('blob:')) URL.revokeObjectURL(item.imageUrl)
          continue
        }
      }
      if (kept.length < 30) {
        kept.push(item)
      } else if (item.imageUrl?.startsWith('blob:')) {
        URL.revokeObjectURL(item.imageUrl)
      }
    }
    items.value = kept
    if (countUnread && entry.incoming && prevIdx === -1 && !opts.isOnClipboardPage()) {
      unread.value += 1
    }
  }

  function clear() {
    for (const item of items.value) {
      if (item.imageUrl?.startsWith('blob:')) URL.revokeObjectURL(item.imageUrl)
    }
    items.value = []
    unread.value = 0
  }

  function remove(id: string) {
    const idx = items.value.findIndex((i) => i.id === id)
    if (idx === -1) return
    const [removed] = items.value.splice(idx, 1)
    if (removed?.imageUrl?.startsWith('blob:')) URL.revokeObjectURL(removed.imageUrl)
  }

  function save(id: string) {
    const item = items.value.find((i) => i.id === id)
    if (!item?.imageUrl || !item.blob) return
    void saveFiles([{
      url: item.imageUrl,
      blob: item.blob,
      name: `Clipboard-${item.time}.png`,
    }]).catch(() => opts.onError('save'))
  }

  async function copy(id: string) {
    const item = items.value.find((i) => i.id === id)
    if (!item) return false
    try {
      if (item.kind === 'text/plain' && item.text) {
        await navigator.clipboard.writeText(item.text)
      } else if (item.kind === 'image/png' && item.blob && typeof ClipboardItem !== 'undefined') {
        await navigator.clipboard.write([new ClipboardItem({ 'image/png': item.blob })])
      } else {
        opts.notify(opts.t('copyFailed'))
        return false
      }
      opts.notify(opts.t('copied'))
      return true
    } catch {
      opts.notify(opts.t('copyFailed'))
      return false
    }
  }

  async function broadcast(
    kind: 'text/plain' | 'image/png',
    bytes: Uint8Array,
    text?: string,
    dataUrl?: string,
  ) {
    const id = `${Date.now()}-${++seq}`
    const time = Math.floor(Date.now() / 1000)
    const hash = await sha256Hex(bytes)
    const blob = kind === 'image/png' ? new Blob([bytes.slice()], { type: 'image/png' }) : undefined
    const imageUrl = blob ? URL.createObjectURL(blob) : dataUrl
    push(
      {
        id,
        peerName: opts.getMyName(),
        incoming: false,
        kind,
        text,
        imageUrl,
        blob,
        hash,
        size: bytes.byteLength,
        time,
      },
      false,
    )
    const targets = opts.getTargets()
    const ep = opts.getEndpoint() as ClipboardEndpoint | undefined
    if (!ep?.send_clipboard || !targets.length) {
      opts.notify(opts.t('clipboardNoOnline'))
      return
    }
    sending.value = true
    try {
      const results = await Promise.allSettled(
        targets.map((peerId) => withTimeout(ep.send_clipboard!(peerId, kind, bytes), 12000)),
      )
      let anyOk = results.some((r) => r.status === 'fulfilled')
      if (!anyOk && !opts.isBusy() && (await opts.reconnect())) {
        const fresh = opts.getEndpoint() as ClipboardEndpoint | undefined
        if (fresh?.send_clipboard) {
          const retried = await Promise.allSettled(
            targets.map((peerId) => withTimeout(fresh.send_clipboard!(peerId, kind, bytes), 12000)),
          )
          anyOk = retried.some((r) => r.status === 'fulfilled')
        }
      }
      if (anyOk) opts.notify(opts.t('clipboardSent'))
      else opts.onError('offline')
    } finally {
      sending.value = false
    }
  }

  function sendText(text: string) {
    const bytes = new TextEncoder().encode(text)
    void broadcast('text/plain', bytes, text)
  }

  function sendImage(bytes: Uint8Array, dataUrl: string) {
    void broadcast('image/png', bytes, undefined, dataUrl)
  }

  async function pull(options: { manual?: boolean; allowHeal?: boolean } = {}) {
    if (syncing.value || opts.isBusy()) return
    const nowMs = Date.now()
    if (!options.manual && nowMs - lastPullAt < 2500) return
    const targets = opts.getTargets(true)
    if (!targets.length) return
    const ep = opts.getEndpoint() as ClipboardEndpoint | undefined
    if (!ep?.pull_clipboard) return

    lastPullAt = nowMs
    syncing.value = true
    const knownHashes = items.value
      .map((i) => i.hash)
      .filter((h): h is string => Boolean(h))
      .slice(0, 64)
    const knownJson = JSON.stringify(knownHashes)

    const runPull = async (client: ClipboardEndpoint) =>
      Promise.allSettled(
        targets.map((peerId) => withTimeout(client.pull_clipboard!(peerId, 0, knownJson), 7500)),
      )

    try {
      const first = await runPull(ep)
      const anyOk = first.some((r) => r.status === 'fulfilled')
      if (!anyOk && options.allowHeal !== false && !opts.isBusy()) {
        const healed = await opts.reconnect()
        if (healed) {
          const fresh = opts.getEndpoint() as ClipboardEndpoint | undefined
          if (fresh?.pull_clipboard) {
            await runPull(fresh)
          }
        }
      }
    } finally {
      syncing.value = false
    }
  }

  onMounted(() => {
    keepaliveTimer = window.setInterval(() => {
      if (document.visibilityState === 'visible') {
        void pull({ allowHeal: true })
      }
    }, 20000)
  })

  onBeforeUnmount(() => {
    if (keepaliveTimer) {
      window.clearInterval(keepaliveTimer)
      keepaliveTimer = 0
    }
    clear()
  })

  return {
    items,
    unread,
    sending,
    syncing,
    push,
    clear,
    remove,
    copy,
    save,
    sendText,
    sendImage,
    pull,
  }
}
