import { decodeGrant, INVITATION_PREFIX } from '../account'

export type ParsedConnectionCode =
  | { kind: 'lan'; code: string }
  | { kind: 'invite'; ticket: string }
  | { kind: 'grant'; url: string; token: string }

export function parseConnectionCode(raw: string): ParsedConnectionCode | null {
  const trimmed = raw.trim()
  if (!trimmed) return null

  try {
    const grant = decodeGrant(trimmed)
    return { kind: 'grant', url: grant.url, token: grant.token }
  } catch {
    // Not a grant token; continue checking other supported formats.
  }

  if (trimmed.startsWith(INVITATION_PREFIX) && trimmed.length > INVITATION_PREFIX.length) {
    return { kind: 'invite', ticket: trimmed }
  }

  const compact = trimmed.replace(/\s+/g, '')
  if (/^\d{6}$/.test(compact)) {
    return { kind: 'lan', code: compact }
  }

  return null
}

export function formatLanCode(code: string): string {
  const digits = code.replace(/\s+/g, '')
  if (/^\d{6}$/.test(digits)) {
    return `${digits.slice(0, 3)} ${digits.slice(3, 6)}`
  }
  return code
}

export function formatGrantPreview(token: string): string {
  const clean = token.replace(/[^a-zA-Z0-9]/g, '').toUpperCase()
  if (clean.length < 8) return clean
  return `RH-${clean.slice(0, 4)}-${clean.slice(-4)}`
}
