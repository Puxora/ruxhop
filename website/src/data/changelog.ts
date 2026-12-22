import { SITE } from './site'

export type ChangelogTag = 'desktop' | 'cli' | 'ios' | 'web' | 'center'
export type ChangeKind = 'feat' | 'improve' | 'fix'

export interface ChangelogBullet {
  kind: ChangeKind
  index: number
}

export interface ChangelogRelease {
  id: 'v055' | 'v054' | 'v053' | 'v052' | 'v050'
  version: string
  tags: ChangelogTag[]
  releaseUrl: string
  bullets: ChangelogBullet[]
}

export const CHANGELOG_FILTERS: Array<'all' | ChangelogTag> = [
  'all',
  'desktop',
  'cli',
  'ios',
  'web',
  'center',
]

export const CHANGELOG_RELEASES: ChangelogRelease[] = [
  {
    id: 'v055',
    version: 'v0.5.5',
    tags: ['desktop', 'cli', 'ios', 'web'],
    releaseUrl: `${SITE.releasesUrl}/tag/v0.5.5`,
    bullets: [
      { kind: 'feat', index: 0 },
      { kind: 'fix', index: 1 },
      { kind: 'feat', index: 2 },
    ],
  },
  {
    id: 'v054',
    version: 'v0.5.4',
    tags: ['desktop', 'cli', 'web'],
    releaseUrl: `${SITE.releasesUrl}/tag/v0.5.4`,
    bullets: [
      { kind: 'feat', index: 0 },
      { kind: 'feat', index: 1 },
      { kind: 'improve', index: 2 },
    ],
  },
  {
    id: 'v053',
    version: 'v0.5.3',
    tags: ['desktop', 'cli', 'ios', 'web'],
    releaseUrl: `${SITE.releasesUrl}`,
    bullets: [
      { kind: 'feat', index: 0 },
      { kind: 'feat', index: 1 },
      { kind: 'improve', index: 2 },
      { kind: 'fix', index: 3 },
      { kind: 'improve', index: 4 },
    ],
  },
  {
    id: 'v052',
    version: 'v0.5.2',
    tags: ['center', 'desktop', 'cli', 'web'],
    releaseUrl: `${SITE.releasesUrl}`,
    bullets: [
      { kind: 'feat', index: 0 },
      { kind: 'feat', index: 1 },
      { kind: 'feat', index: 2 },
      { kind: 'improve', index: 3 },
    ],
  },
  {
    id: 'v050',
    version: 'v0.5.0',
    tags: ['desktop', 'cli', 'ios', 'web', 'center'],
    releaseUrl: `${SITE.releasesUrl}`,
    bullets: [
      { kind: 'feat', index: 0 },
      { kind: 'feat', index: 1 },
      { kind: 'feat', index: 2 },
      { kind: 'feat', index: 3 },
    ],
  },
]
