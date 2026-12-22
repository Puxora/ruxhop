import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

export type DeviceFilterMode = 'all' | 'online'

export interface HighlightSegment {
  text: string
  match: boolean
}

export interface DeviceFilterTarget {
  id: string
  name: string
}

export interface UseDeviceFilterOptions<T extends DeviceFilterTarget> {
  devices: () => readonly T[]
  isOnline: (device: T) => boolean
  active: () => boolean
  onFocusRequest?: () => void
}

function compactText(value: string): string {
  return value.toLowerCase().replace(/[\s-]+/g, '')
}

export function matchesDeviceQuery(device: DeviceFilterTarget, rawQuery: string): boolean {
  const q = rawQuery.trim().toLowerCase()
  if (!q) return true
  const nameLower = device.name.toLowerCase()
  const idLower = device.id.toLowerCase()
  if (nameLower.includes(q) || idLower.includes(q)) return true

  const compactQ = compactText(q)
  if (!compactQ) return true
  return compactText(device.name).includes(compactQ) || compactText(device.id).includes(compactQ)
}

export function highlightDeviceName(name: string, rawQuery: string): HighlightSegment[] {
  const q = rawQuery.trim()
  if (!q) return [{ text: name, match: false }]

  const lowerName = name.toLowerCase()
  const lowerQuery = q.toLowerCase()
  const index = lowerName.indexOf(lowerQuery)
  if (index >= 0) {
    const segments: HighlightSegment[] = []
    if (index > 0) segments.push({ text: name.slice(0, index), match: false })
    segments.push({ text: name.slice(index, index + q.length), match: true })
    if (index + q.length < name.length) {
      segments.push({ text: name.slice(index + q.length), match: false })
    }
    return segments
  }

  return [{ text: name, match: false }]
}

export function useDeviceFilter<T extends DeviceFilterTarget>(options: UseDeviceFilterOptions<T>) {
  const searchOpen = ref(false)
  const query = ref('')
  const filterMode = ref<DeviceFilterMode>('all')

  const hasActiveFilter = computed(
    () => filterMode.value !== 'all' || Boolean(query.value.trim()),
  )

  const filteredDevices = computed(() => {
    const list = options.devices()
    return list.filter((device) => {
      if (filterMode.value === 'online' && !options.isOnline(device)) return false
      return matchesDeviceQuery(device, query.value)
    })
  })

  function resetFilter() {
    query.value = ''
    filterMode.value = 'all'
  }

  function openSearch() {
    if (!searchOpen.value) {
      searchOpen.value = true
    } else {
      options.onFocusRequest?.()
    }
  }

  function closeSearch() {
    searchOpen.value = false
  }

  function toggleSearch() {
    searchOpen.value = !searchOpen.value
  }

  watch(searchOpen, (open) => {
    if (open) {
      options.onFocusRequest?.()
    } else {
      resetFilter()
    }
  })

  watch(
    () => options.devices().length,
    (count) => {
      if (count === 0) {
        resetFilter()
        if (searchOpen.value) searchOpen.value = false
      }
    },
  )

  function onGlobalKeydown(event: KeyboardEvent) {
    if (!options.active() || !options.devices().length) return
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'f') {
      event.preventDefault()
      openSearch()
    }
  }

  onMounted(() => {
    window.addEventListener('keydown', onGlobalKeydown)
  })

  onBeforeUnmount(() => {
    window.removeEventListener('keydown', onGlobalKeydown)
  })

  return {
    searchOpen,
    query,
    filterMode,
    hasActiveFilter,
    filteredDevices,
    resetFilter,
    openSearch,
    closeSearch,
    toggleSearch,
  }
}
