import type { SiteLocale } from '@/i18n'

import zhGettingStarted from '@/content/docs/zh-CN/getting-started.md?raw'
import zhClients from '@/content/docs/zh-CN/clients.md?raw'
import zhCliAndAgent from '@/content/docs/zh-CN/cli-and-agent.md?raw'
import zhIphone from '@/content/docs/zh-CN/iphone.md?raw'
import zhDeviceCenter from '@/content/docs/zh-CN/device-center.md?raw'
import zhSecurity from '@/content/docs/zh-CN/security.md?raw'
import zhPreviewTerms from '@/content/docs/zh-CN/preview-terms.md?raw'

import enGettingStarted from '@/content/docs/en-US/getting-started.md?raw'
import enClients from '@/content/docs/en-US/clients.md?raw'
import enCliAndAgent from '@/content/docs/en-US/cli-and-agent.md?raw'
import enIphone from '@/content/docs/en-US/iphone.md?raw'
import enDeviceCenter from '@/content/docs/en-US/device-center.md?raw'
import enSecurity from '@/content/docs/en-US/security.md?raw'
import enPreviewTerms from '@/content/docs/en-US/preview-terms.md?raw'

export type DocSlug =
  | 'getting-started'
  | 'clients'
  | 'cli-and-agent'
  | 'iphone'
  | 'device-center'
  | 'security'
  | 'preview-terms'

export type DocGroupKey = 'guide' | 'platforms' | 'selfhost'

export interface DocPageMeta {
  slug: DocSlug
  group: DocGroupKey
  titleKey: string
  content: Record<SiteLocale, string>
}

export const DOC_GROUPS: Array<{ key: DocGroupKey; titleKey: string }> = [
  { key: 'guide', titleKey: 'docs.groups.guide' },
  { key: 'platforms', titleKey: 'docs.groups.platforms' },
  { key: 'selfhost', titleKey: 'docs.groups.selfhost' },
]

export const DOC_PAGES: DocPageMeta[] = [
  {
    slug: 'getting-started',
    group: 'guide',
    titleKey: 'docs.items.getting-started',
    content: { 'zh-CN': zhGettingStarted, 'en-US': enGettingStarted },
  },
  {
    slug: 'clients',
    group: 'platforms',
    titleKey: 'docs.items.clients',
    content: { 'zh-CN': zhClients, 'en-US': enClients },
  },
  {
    slug: 'cli-and-agent',
    group: 'platforms',
    titleKey: 'docs.items.cli-and-agent',
    content: { 'zh-CN': zhCliAndAgent, 'en-US': enCliAndAgent },
  },
  {
    slug: 'iphone',
    group: 'platforms',
    titleKey: 'docs.items.iphone',
    content: { 'zh-CN': zhIphone, 'en-US': enIphone },
  },
  {
    slug: 'device-center',
    group: 'selfhost',
    titleKey: 'docs.items.device-center',
    content: { 'zh-CN': zhDeviceCenter, 'en-US': enDeviceCenter },
  },
  {
    slug: 'security',
    group: 'selfhost',
    titleKey: 'docs.items.security',
    content: { 'zh-CN': zhSecurity, 'en-US': enSecurity },
  },
  {
    slug: 'preview-terms',
    group: 'guide',
    titleKey: 'docs.items.preview-terms',
    content: { 'zh-CN': zhPreviewTerms, 'en-US': enPreviewTerms },
  },
]

export function findDocBySlug(slug: string): DocPageMeta {
  return DOC_PAGES.find((item) => item.slug === slug) ?? DOC_PAGES[0]
}
