export type DateGroupKey = 'today' | 'yesterday' | 'earlier'

export interface DateGroup<T> {
  key: DateGroupKey
  items: T[]
}

export function formatMiddleEllipsis(text: string, head = 8, tail = 8): string {
  if (!text) return ''
  if (text.length <= head + tail + 1) return text
  return `${text.slice(0, head)}…${text.slice(-tail)}`
}

export function getDateGroupKey(epochSeconds: number, now = new Date()): DateGroupKey {
  const target = new Date(epochSeconds * 1000)
  const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime()
  const startOfYesterday = startOfToday - 24 * 60 * 60 * 1000
  const targetMs = target.getTime()

  if (targetMs >= startOfToday) return 'today'
  if (targetMs >= startOfYesterday) return 'yesterday'
  return 'earlier'
}

export function formatHistoryTime(
  epochSeconds: number,
  group: DateGroupKey,
  locale: string,
): string {
  const date = new Date(epochSeconds * 1000)
  if (group === 'today' || group === 'yesterday') {
    return date.toLocaleTimeString(locale, {
      hour: '2-digit',
      minute: '2-digit',
      hour12: false,
    })
  }
  return date.toLocaleString(locale, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  })
}

export function groupByDate<T extends { time: number }>(items: T[]): DateGroup<T>[] {
  const buckets: Record<DateGroupKey, T[]> = {
    today: [],
    yesterday: [],
    earlier: [],
  }
  const now = new Date()
  for (const item of items) {
    buckets[getDateGroupKey(item.time, now)].push(item)
  }
  const order: DateGroupKey[] = ['today', 'yesterday', 'earlier']
  return order
    .filter((key) => buckets[key].length > 0)
    .map((key) => ({ key, items: buckets[key] }))
}
