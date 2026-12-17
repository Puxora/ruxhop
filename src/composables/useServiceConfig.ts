import { computed, ref } from 'vue'
import { preferences } from '../preferences'

export type ServiceMode = 'official' | 'selfhosted'

const FALLBACK_OFFICIAL_URL = 'https://app.ruxhop.com'

export function normalizeCenterUrl(raw: string): string {
  const trimmed = raw.trim()
  if (!trimmed) throw 'address'
  const candidate = /^[a-zA-Z][a-zA-Z\d+.-]*:\/\//.test(trimmed) ? trimmed : `https://${trimmed}`
  let parsed: URL
  try {
    parsed = new URL(candidate)
  } catch {
    throw 'address'
  }
  if ((parsed.protocol !== 'https:' && parsed.protocol !== 'http:') || parsed.username || parsed.password) {
    throw 'address'
  }
  return parsed.origin
}

function resolveOfficialUrl(): string {
  const configured = (import.meta.env.VITE_RUXHOP_PUBLIC_URL || '').trim()
  if (configured) {
    try {
      return normalizeCenterUrl(configured)
    } catch {
      return FALLBACK_OFFICIAL_URL
    }
  }
  return FALLBACK_OFFICIAL_URL
}

export const OFFICIAL_CENTER_URL = resolveOfficialUrl()

export function isOfficialCenterUrl(url?: string | null): boolean {
  if (!url) return false
  try {
    return normalizeCenterUrl(url) === OFFICIAL_CENTER_URL
  } catch {
    return false
  }
}

export function centerLinkContext(
  center?: { url?: string | null; pool?: { source?: string | null } | null } | null,
): { officialCenter: boolean; communityRelay: boolean } {
  return {
    officialCenter: isOfficialCenterUrl(center?.url),
    communityRelay: center?.pool?.source === 'community',
  }
}

function loadInitialState(): { mode: ServiceMode; customUrl: string } {
  if (typeof localStorage === 'undefined') {
    return { mode: 'official', customUrl: '' }
  }
  const savedUrl = (localStorage.getItem(preferences.centerUrl) || '').trim()
  const savedMode = (localStorage.getItem(preferences.serviceMode) || '').trim()
  const customUrl = savedUrl && !isOfficialCenterUrl(savedUrl) ? savedUrl : ''

  if (savedMode === 'official' || savedMode === 'selfhosted') {
    return { mode: savedMode, customUrl }
  }
  // Preserve legacy self-hosted setups seamlessly on upgrade.
  if (customUrl) {
    return { mode: 'selfhosted', customUrl }
  }
  return { mode: 'official', customUrl: '' }
}

const initial = loadInitialState()
const serviceMode = ref<ServiceMode>(initial.mode)
const selfHostedUrl = ref<string>(initial.customUrl)

export function useServiceConfig() {
  const activeCenterUrl = computed(() =>
    serviceMode.value === 'official' ? OFFICIAL_CENTER_URL : selfHostedUrl.value.trim(),
  )

  function setServiceMode(next: ServiceMode) {
    serviceMode.value = next
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(preferences.serviceMode, next)
    }
  }

  function setSelfHostedUrl(raw: string): string {
    const trimmed = raw.trim()
    selfHostedUrl.value = trimmed
    if (typeof localStorage !== 'undefined') {
      if (trimmed) localStorage.setItem(preferences.centerUrl, trimmed)
      else localStorage.removeItem(preferences.centerUrl)
    }
    return trimmed
  }

  function commitSelfHostedUrl(raw: string): string {
    const normalized = normalizeCenterUrl(raw)
    setSelfHostedUrl(normalized)
    return normalized
  }

  function syncFromActiveCenter(url?: string | null) {
    if (!url) return
    if (isOfficialCenterUrl(url)) {
      setServiceMode('official')
    } else {
      setSelfHostedUrl(url)
      setServiceMode('selfhosted')
    }
  }

  return {
    serviceMode,
    selfHostedUrl,
    activeCenterUrl,
    setServiceMode,
    setSelfHostedUrl,
    commitSelfHostedUrl,
    syncFromActiveCenter,
  }
}
