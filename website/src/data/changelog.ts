import { SITE } from './site'

export type ChangeKind = 'feat' | 'improve' | 'fix'

export interface ChangelogBullet {
  kind: ChangeKind
  index: number
}

export interface ChangelogRelease {
  id: 'v0512' | 'v0511' | 'v0510' | 'v059' | 'v058' | 'v057' | 'v056' | 'v055' | 'v054'
  version: string
  releaseUrl: string
  bullets: ChangelogBullet[]
}

export const CHANGELOG_RELEASES: ChangelogRelease[] = [
  {
    id: 'v0512',
    version: 'v0.5.12',
    releaseUrl: SITE.releasesUrl + '/tag/v0.5.12',
    bullets: [
      { kind: 'fix', index: 0 },
      { kind: 'improve', index: 1 },
      { kind: 'fix', index: 2 },
    ],
  },
  {
    id: 'v0511',
    version: 'v0.5.11',
    releaseUrl: SITE.releasesUrl + '/tag/v0.5.11',
    bullets: [
      { kind: 'fix', index: 0 },
      { kind: 'improve', index: 1 },
      { kind: 'improve', index: 2 },
    ],
  },
  {
    id: 'v0510',
    version: 'v0.5.10',
    releaseUrl: SITE.releasesUrl + '/tag/v0.5.10',
    bullets: [
      { kind: 'fix', index: 0 },
      { kind: 'improve', index: 1 },
      { kind: 'improve', index: 2 },
    ],
  },
  {
    id: 'v059',
    version: 'v0.5.9',
    releaseUrl: SITE.releasesUrl + '/tag/v0.5.9',
    bullets: [
      { kind: 'improve', index: 0 },
      { kind: 'fix', index: 1 },
    ],
  },
  {
    id: 'v058',
    version: 'v0.5.8',
    releaseUrl: SITE.releasesUrl + '/tag/v0.5.8',
    bullets: [
      { kind: 'feat', index: 0 },
      { kind: 'improve', index: 1 },
      { kind: 'feat', index: 2 },
    ],
  },
  {
    id: 'v057',
    version: 'v0.5.7',
    releaseUrl: `${SITE.releasesUrl}/tag/v0.5.7`,
    bullets: [
      { kind: 'improve', index: 0 },
      { kind: 'improve', index: 1 },
    ],
  },
  {
    id: 'v056',
    version: 'v0.5.6',
    releaseUrl: `${SITE.releasesUrl}/tag/v0.5.6`,
    bullets: [
      { kind: 'feat', index: 0 },
      { kind: 'feat', index: 1 },
      { kind: 'improve', index: 2 },
    ],
  },
  {
    id: 'v055',
    version: 'v0.5.5',
    releaseUrl: `${SITE.releasesUrl}/tag/v0.5.5`,
    bullets: [
      { kind: 'feat', index: 0 },
      { kind: 'feat', index: 1 },
      { kind: 'feat', index: 2 },
      { kind: 'feat', index: 3 },
      { kind: 'feat', index: 4 },
    ],
  },
  {
    id: 'v054',
    version: 'v0.5.4',
    releaseUrl: `${SITE.releasesUrl}/tag/v0.5.4`,
    bullets: [
      { kind: 'feat', index: 0 },
      { kind: 'feat', index: 1 },
      { kind: 'improve', index: 2 },
      { kind: 'improve', index: 3 },
    ],
  },
]
