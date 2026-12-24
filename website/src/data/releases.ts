import { SITE } from './site'
import type { ReleaseAssets } from '@/composables/useLatestRelease'

export type PlatformId = 'windows' | 'macos' | 'linux' | 'android' | 'ios' | 'web' | 'center'

export type ReleaseAssetKey = Exclude<keyof ReleaseAssets, 'version' | 'releasePageUrl'>

export interface PlatformDownloadItem {
  id: PlatformId
  nameKey: string
  archKey: string
  statusKey: string
  summaryKey: string
  requirementKey: string
  actionKey: string
  assetKey?: ReleaseAssetKey
  secondaryActionKey?: string
  secondaryAssetKey?: ReleaseAssetKey
  href?: string
  to?: string
  external?: boolean
  featured?: boolean
}

export const PLATFORM_DOWNLOADS: PlatformDownloadItem[] = [
  {
    id: 'windows',
    nameKey: 'download.platforms.windows.name',
    archKey: 'download.platforms.windows.arch',
    statusKey: 'download.platforms.windows.status',
    summaryKey: 'download.platforms.windows.summary',
    requirementKey: 'download.platforms.windows.requirement',
    actionKey: 'download.platforms.windows.action',
    assetKey: 'windowsSetup',
    secondaryActionKey: 'download.platforms.windows.secondaryAction',
    secondaryAssetKey: 'windowsPortable',
    external: true,
    featured: true,
  },
  {
    id: 'macos',
    nameKey: 'download.platforms.macos.name',
    archKey: 'download.platforms.macos.arch',
    statusKey: 'download.platforms.macos.status',
    summaryKey: 'download.platforms.macos.summary',
    requirementKey: 'download.platforms.macos.requirement',
    actionKey: 'download.platforms.macos.action',
    assetKey: 'macosArm64',
    secondaryActionKey: 'download.platforms.macos.secondaryAction',
    secondaryAssetKey: 'macosX64',
    external: true,
  },
  {
    id: 'linux',
    nameKey: 'download.platforms.linux.name',
    archKey: 'download.platforms.linux.arch',
    statusKey: 'download.platforms.linux.status',
    summaryKey: 'download.platforms.linux.summary',
    requirementKey: 'download.platforms.linux.requirement',
    actionKey: 'download.platforms.linux.action',
    assetKey: 'linuxX64',
    secondaryActionKey: 'download.platforms.linux.secondaryAction',
    secondaryAssetKey: 'linuxArm64',
    external: true,
    featured: true,
  },
  {
    id: 'android',
    nameKey: 'download.platforms.android.name',
    archKey: 'download.platforms.android.arch',
    statusKey: 'download.platforms.android.status',
    summaryKey: 'download.platforms.android.summary',
    requirementKey: 'download.platforms.android.requirement',
    actionKey: 'download.platforms.android.action',
    assetKey: 'androidArm64',
    href: `${SITE.repoUrl}/tree/main/android`,
    external: true,
  },
  {
    id: 'ios',
    nameKey: 'download.platforms.ios.name',
    archKey: 'download.platforms.ios.arch',
    statusKey: 'download.platforms.ios.status',
    summaryKey: 'download.platforms.ios.summary',
    requirementKey: 'download.platforms.ios.requirement',
    actionKey: 'download.platforms.ios.action',
    secondaryActionKey: 'download.platforms.ios.secondaryAction',
    secondaryAssetKey: 'iosProject',
    to: '/docs/iphone',
  },
  {
    id: 'web',
    nameKey: 'download.platforms.web.name',
    archKey: 'download.platforms.web.arch',
    statusKey: 'download.platforms.web.status',
    summaryKey: 'download.platforms.web.summary',
    requirementKey: 'download.platforms.web.requirement',
    actionKey: 'download.platforms.web.action',
    href: SITE.webAppUrl,
    external: true,
  },
  {
    id: 'center',
    nameKey: 'download.platforms.center.name',
    archKey: 'download.platforms.center.arch',
    statusKey: 'download.platforms.center.status',
    summaryKey: 'download.platforms.center.summary',
    requirementKey: 'download.platforms.center.requirement',
    actionKey: 'download.platforms.center.action',
    to: '/docs/device-center',
  },
]

export const LINUX_INSTALL_SNIPPET = `curl -fsSL ${SITE.linuxInstallerUrl} -o ruxhop-install.sh && sh ruxhop-install.sh`

export function buildVerifySnippet(version: string = SITE.version): string {
  return `sha256sum -c RuxHop-${version}-SHA256SUMS.txt --ignore-missing`
}
