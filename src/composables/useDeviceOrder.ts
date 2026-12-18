import { shallowRef, watch } from 'vue'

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

export function useDeviceOrder<T extends { id: string }>(
  devices: () => readonly T[],
  scope: () => readonly string[] | undefined,
) {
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
      if (key) {
        try {
          localStorage.setItem(key, JSON.stringify(order))
        } catch {
          // Keep the order in memory when this client cannot save preferences.
        }
      }
    },
    { immediate: true },
  )

  return ordered
}
