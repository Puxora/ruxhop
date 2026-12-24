const repoUrl = 'https://github.com/Puxora/ruxhop'
const webAppUrl = 'https://app.ruxhop.com'

export const SITE = {
  name: 'RuxHop',
  domain: 'ruxhop.com',
  url: 'https://ruxhop.com',
  webAppUrl,
  repoUrl,
  releasesUrl: `${repoUrl}/releases`,
  latestReleaseUrl: `${repoUrl}/releases/latest`,
  issuesUrl: `${repoUrl}/issues`,
  irohLicenseUrl: 'https://github.com/n0-computer/iroh#license',
  linuxInstallerUrl: `${webAppUrl}/install.sh`,
  version: '0.5.11',
} as const

export interface NavItem {
  key: string
  to: string
  matchPrefix?: string
}

export const NAV_ITEMS: NavItem[] = [
  { key: 'nav.download', to: '/download', matchPrefix: '/download' },
  { key: 'nav.docs', to: '/docs/getting-started', matchPrefix: '/docs' },
  { key: 'nav.pool', to: '/pool', matchPrefix: '/pool' },
  { key: 'nav.changelog', to: '/changelog', matchPrefix: '/changelog' },
]

export const FOOTER_COLUMNS = [
  {
    titleKey: 'footer.columns.product',
    links: [
      { labelKey: 'footer.links.download', to: '/download' },
      { labelKey: 'footer.links.pool', to: '/pool' },
      { labelKey: 'footer.links.changelog', to: '/changelog' },
      { labelKey: 'footer.links.webApp', href: SITE.webAppUrl },
    ],
  },
  {
    titleKey: 'footer.columns.docs',
    links: [
      { labelKey: 'footer.links.gettingStarted', to: '/docs/getting-started' },
      { labelKey: 'footer.links.cliAgent', to: '/docs/cli-and-agent' },
      { labelKey: 'footer.links.deviceCenter', to: '/docs/device-center' },
      { labelKey: 'footer.links.security', to: '/docs/security' },
      { labelKey: 'footer.links.previewTerms', to: '/docs/preview-terms' },
    ],
  },
  {
    titleKey: 'footer.columns.community',
    links: [
      { labelKey: 'footer.links.githubRepo', href: SITE.repoUrl },
      { labelKey: 'footer.links.releases', href: SITE.releasesUrl },
      { labelKey: 'footer.links.issues', href: SITE.issuesUrl },
    ],
  },
]
