// Iroh publishes absolute DNS names. Some TLS clients validate the final dot
// literally. Remove just that dot at the browser boundary, never in signed data.
const publicRelay = /^((?:https|wss):\/\/[a-z0-9-]+\.relay\.n0\.iroh\.link)\.(?=(?::[0-9]+)?(?:[/?#]|$))/i

export function browserRelayUrl(url: string): string {
  return url.replace(publicRelay, '$1')
}

export function relayRequest(url: string, init?: RequestInit) {
  return new Request(browserRelayUrl(url), init)
}

export function relaySocket(url: string, protocols?: string | string[]) {
  return new WebSocket(browserRelayUrl(url), protocols)
}
