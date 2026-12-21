import { decodeGrant, INVITATION_PREFIX } from '../account'

export const CONNECTION_PREFIX = 'ruxhop:connect:1:'

export type ParsedConnectionCode =
  | { kind: 'lan'; code: string }
  | { kind: 'short'; code: string; url?: string }
  | { kind: 'invite'; ticket: string }
  | { kind: 'grant'; url: string; token: string }

export function parseConnectionCode(raw: string): ParsedConnectionCode | null {
  const trimmed = raw.trim()
  if (!trimmed) return null

  if (trimmed.startsWith(CONNECTION_PREFIX)) {
    try {
      const [url, code] = JSON.parse(atob(trimmed.slice(CONNECTION_PREFIX.length)))
      if (typeof code === 'string' && /^[0-9]{9}$/.test(code) && centerOrigin(url)) {
        return { kind: 'short', code, url }
      }
    } catch {
      return null
    }
    return null
  }
  if (/^https?:\/\//.test(trimmed)) {
    try {
      const link = new URL(trimmed)
      const code = new URLSearchParams(link.hash.slice(1)).get('connect')
      if (code && /^[0-9]{9}$/.test(code) && link.pathname === '/' && !link.username && !link.password) {
        return { kind: 'short', code, url: link.origin }
      }
    } catch {
      return null
    }
  }

  try {
    const grant = decodeGrant(trimmed)
    return { kind: 'grant', url: grant.url, token: grant.token }
  } catch {
    // Not a grant token; continue checking other supported formats.
  }

  if (trimmed.startsWith(INVITATION_PREFIX) && trimmed.length > INVITATION_PREFIX.length) {
    return { kind: 'invite', ticket: trimmed }
  }

  const compact = trimmed.replace(/[\s-]+/g, '')
  if (/^[0-9]{9}$/.test(compact)) return { kind: 'short', code: compact }
  if (/^\d{6}$/.test(compact)) {
    return { kind: 'lan', code: compact }
  }

  return null
}

export function formatConnectionCode(code: string): string {
  const digits = code.replace(/\s+/g, '')
  if (/^(?:[0-9]{3}){2,3}$/.test(digits)) return digits.match(/.{3}/g)!.join(' ')
  return code
}

function centerOrigin(value: unknown) {
  if (typeof value !== 'string') return false
  const url = new URL(value)
  return ['http:', 'https:'].includes(url.protocol) && value === url.origin
}

export function encodeConnectionCode(url: string, code: string) {
  return CONNECTION_PREFIX + btoa(JSON.stringify([new URL(url).origin, code]))
}

export function connectionLink(url: string, code: string) {
  const link = new URL('/', url)
  link.hash = new URLSearchParams({ connect: code }).toString()
  return link.toString()
}
