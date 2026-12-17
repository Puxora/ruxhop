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

export interface LinkContext {
  officialCenter?: boolean
  communityRelay?: boolean
}

export function resolveLinkLabelKey(label: string, context?: LinkContext): string {
  if (label === 'privateRelay' && context?.officialCenter) {
    return context.communityRelay ? 'communityRelayRoute' : 'officialRelay'
  }
  return label
}

export function linkLabel(
  link: LinkInfo,
  t: (key: string, values?: Record<string, number | string>) => string,
  context?: LinkContext,
) {
  const name = t(resolveLinkLabelKey(link.label, context))
  return link.rttMs == null ? name : t('linkLatency', { name, ms: link.rttMs })
}

export function traversalStatus(link: LinkInfo) {
  if (link.label === 'lan' || link.label === 'virtualDirect') return 'noTraversalNeeded'
  if (link.route === 'relay') return 'relayActive'
  if (link.route !== 'direct') return 'detecting'
  if (link.switched && link.traversal && !link.partial) return 'traversalDirect'
  return link.switched ? 'relayToDirect' : 'directObserved'
}
