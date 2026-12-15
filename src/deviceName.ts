import { preferences } from './preferences'

const STORAGE_KEY = preferences.deviceName
const ALPHABET = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789'

function detectBrowserName(): string {
  if (typeof navigator === 'undefined') return 'Web'
  const ua = navigator.userAgent || ''
  if (/Edg\//i.test(ua) || /EdgA\//i.test(ua) || /EdgiOS\//i.test(ua)) return 'Edge'
  if (/OPR\//i.test(ua) || /Opera/i.test(ua)) return 'Opera'
  if (/Firefox\//i.test(ua) || /FxiOS\//i.test(ua)) return 'Firefox'
  if (/SamsungBrowser\//i.test(ua)) return 'Samsung'
  if (/Chrome\//i.test(ua) || /CriOS\//i.test(ua)) return 'Chrome'
  if (/Safari\//i.test(ua)) return 'Safari'
  return 'Web'
}

function randomSuffix(length = 4): string {
  const bytes = new Uint8Array(length)
  if (typeof crypto !== 'undefined' && crypto.getRandomValues) {
    crypto.getRandomValues(bytes)
  } else {
    for (let i = 0; i < length; i++) bytes[i] = Math.floor(Math.random() * 256)
  }
  return Array.from(bytes, (b) => ALPHABET[b % ALPHABET.length]).join('')
}

export function getBrowserDeviceName(): string {
  if (typeof localStorage !== 'undefined') {
    const saved = localStorage.getItem(STORAGE_KEY)?.trim()
    if (saved && saved.length <= 30) return saved
  }
  const generated = `${detectBrowserName()}-${randomSuffix(4)}`
  if (typeof localStorage !== 'undefined') {
    try {
      localStorage.setItem(STORAGE_KEY, generated)
    } catch {
      // Ignore storage quota / private mode failures
    }
  }
  return generated
}
