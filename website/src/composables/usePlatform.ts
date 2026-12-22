import { ref } from 'vue'

export type DetectedPlatform = 'windows' | 'macos' | 'linux' | 'android' | 'ios' | 'unknown'

function detectOs(): DetectedPlatform {
  if (typeof navigator === 'undefined') return 'unknown'
  const uaData = (navigator as Navigator & { userAgentData?: { platform?: string } }).userAgentData
  const raw = `${uaData?.platform || ''} ${navigator.platform || ''} ${navigator.userAgent || ''}`.toLowerCase()

  if (raw.includes('android')) return 'android'
  if (raw.includes('iphone') || raw.includes('ipad') || raw.includes('ipod')) return 'ios'
  if (raw.includes('win')) return 'windows'
  if (raw.includes('mac')) return 'macos'
  if (raw.includes('linux')) return 'linux'
  return 'unknown'
}

const detected = ref<DetectedPlatform>(detectOs())

const platformLabels: Record<DetectedPlatform, string> = {
  windows: 'Windows',
  macos: 'macOS',
  linux: 'Linux CLI',
  android: 'Android',
  ios: 'iPhone',
  unknown: '',
}

export function usePlatform() {
  return {
    platform: detected,
    platformLabel: platformLabels[detected.value],
  }
}
