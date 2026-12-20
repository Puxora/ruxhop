import type { Center, Provider, ProviderStatus } from '../account'

const endpoints: Record<Provider, string> = {
  linuxdo: 'https://connect.linux.do/oauth2/authorize',
  github: 'https://github.com/login/oauth/authorize',
  google: 'https://accounts.google.com/o/oauth2/v2/auth',
}

export const providers = Object.keys(endpoints) as Provider[]
// Older official centers can still start these flows if discovery is unavailable.
export const legacyProviders: Provider[] = ['linuxdo', 'github']

export function enabledProviders(options: ProviderStatus) {
  return providers.filter(id => options[id] === true)
}

// A false value in the signed roster means an available binding. Disabled
// providers are omitted. The public login options have different semantics.
export function accountProviders(options?: ProviderStatus) {
  return providers.filter(id => typeof options?.[id] === 'boolean')
}

export function linkedProviders(options?: ProviderStatus) {
  return providers.filter(id => options?.[id] === true)
}

export function isAuthorizationTarget(provider: Provider, target: URL) {
  return !target.username && !target.password && !target.hash &&
    target.origin + target.pathname === endpoints[provider]
}

type Account = Pick<Center, 'account' | 'identities' | 'providers'>

export function accountProviderFor(center?: Account) {
  return providers.find(id => center?.identities?.[id]?.trim()) ??
    providers.find(id => center?.providers?.[id] === true)
}

export function accountLabelFor(center: Account | undefined, fallback: (id: Provider) => string) {
  if (!center) return ''
  const provider = accountProviderFor(center)
  if (provider) {
    const name = center.identities?.[provider]?.trim()
    if (name) return name
    if (/^user-[0-9a-f]{20}$/i.test(center.account)) return fallback(provider)
  }
  return center.account
}
