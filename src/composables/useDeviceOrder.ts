import { shallowRef, watch, type ShallowRef } from 'vue'

export type DeviceOrderRef<T> = ShallowRef<T[]> & {
  move: (fromId: string, toId: string) => void
}

function readOrder(key: string | undefined): string[] {
  if (!key) return []
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(key) ?? '[]')
    if (Array.isArray(saved)) {
      return [...new Set(saved.filter((id): id is string => typeof id === 'string'))]
    }
  } catch {
    // Invalid or unavailable storage should not prevent showing the roster.
  }
  return []
}

function writeOrder(key: string | undefined, order: string[]) {
  if (!key) return
  try {
    localStorage.setItem(key, JSON.stringify(order))
  } catch {
    // Keep the order in memory when this client cannot save preferences.
  }
}

export function useDeviceOrder<T extends { id: string }>(
  devices: () => readonly T[],
  scope: () => readonly string[] | undefined,
): DeviceOrderRef<T> {
  const ordered = shallowRef<T[]>([])
  let currentKey: string | undefined
  let order: string[] = []

  watch(
    () => {
      const parts = scope()
      return {
        key: parts && 'ruxhop:deviceOrder:' + JSON.stringify(parts),
        entries: [...devices()],
      }
    },
    ({ key, entries }) => {
      if (key !== currentKey) {
        currentKey = key
        order = readOrder(key)
      }

      const positions = new Map(order.map((id, index) => [id, index]))
      const afterKnown = order.length
      entries.sort(
        (a, b) => (positions.get(a.id) ?? afterKnown) - (positions.get(b.id) ?? afterKnown),
      )
      ordered.value = entries

      const next = entries.map((device) => device.id)
      if (next.length === order.length && next.every((id, index) => id === order[index])) return
      order = next
      writeOrder(key, order)
    },
    { immediate: true },
  )

  function move(fromId: string, toId: string) {
    if (!fromId || !toId || fromId === toId) return
    const list = [...ordered.value]
    const fromIndex = list.findIndex((item) => item.id === fromId)
    const toIndex = list.findIndex((item) => item.id === toId)
    if (fromIndex < 0 || toIndex < 0 || fromIndex === toIndex) return
    const [moved] = list.splice(fromIndex, 1)
    if (!moved) return
    list.splice(toIndex, 0, moved)
    ordered.value = list
    order = list.map((item) => item.id)
    writeOrder(currentKey, order)
  }

  return Object.assign(ordered, { move })
}
