export interface LinkInfo {
  label: string
  route?: string | null
  rttMs?: number | null
  relay?: string | null
  loss?: number | null
  directTx: number
  directRx: number
  relayTx: number
  relayRx: number
  changes: { at: number; label: string }[]
  switched: boolean
  partial: boolean
  traversal: boolean
}

export function linkLabel(link: LinkInfo, t: (key: string, values?: Record<string, number | string>) => string) {
  const name = t(link.label)
  return link.rttMs == null ? name : t('linkLatency', { name, ms: link.rttMs })
}

export function traversalStatus(link: LinkInfo) {
  if (link.label === 'lan' || link.label === 'virtualDirect') return 'noTraversalNeeded'
  if (link.route === 'relay') return 'relayActive'
  if (link.route !== 'direct') return 'detecting'
  if (link.switched && link.traversal && !link.partial) return 'traversalDirect'
  return link.switched ? 'relayToDirect' : 'directObserved'
}
