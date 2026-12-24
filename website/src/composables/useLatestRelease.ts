import { readonly, ref } from 'vue'
import { SITE } from '@/data/site'

export interface ReleaseAssets {
  version: string
  windowsSetup: string
  windowsPortable: string
  macosArm64: string
  macosX64: string
  androidArm64?: string
  iosProject?: string
  linuxX64: string
  linuxArm64: string
  checksums: string
  releasePageUrl: string
}

interface GitHubAsset {
  name?: string
  browser_download_url?: string
}

interface GitHubLatestResponse {
  tag_name?: string
  html_url?: string
  assets?: GitHubAsset[]
}

const CACHE_KEY = `ruxhop-latest-release-v4-${SITE.version}`
const CACHE_TTL_MS = 10 * 60 * 1000

export function buildStaticReleaseAssets(version: string = SITE.version): ReleaseAssets {
  const base = `${SITE.repoUrl}/releases/download/v${version}`
  return {
    version,
    windowsSetup: `${base}/RuxHop-${version}-Windows-x64-setup.exe`,
    windowsPortable: `${base}/RuxHop-${version}-Windows-x64-portable.exe`,
    macosArm64: `${base}/RuxHop-${version}-macOS-arm64.dmg`,
    macosX64: `${base}/RuxHop-${version}-macOS-x64.dmg`,
    androidArm64: `${base}/RuxHop-${version}-Android-arm64.apk`,
    iosProject: `${base}/RuxHop-${version}-iOS-Xcode.zip`,
    linuxX64: `${base}/ruxhop-cli-${version}-linux-x86_64.tar.gz`,
    linuxArm64: `${base}/ruxhop-cli-${version}-linux-aarch64.tar.gz`,
    checksums: `${base}/RuxHop-${version}-SHA256SUMS.txt`,
    releasePageUrl: `${SITE.releasesUrl}/tag/v${version}`,
  }
}

const releaseAssets = ref<ReleaseAssets>(buildStaticReleaseAssets(SITE.version))
let fetchStarted = false

function readCachedRelease(): ReleaseAssets | null {
  try {
    const raw = sessionStorage.getItem(CACHE_KEY)
    if (!raw) return null
    const parsed = JSON.parse(raw) as { ts?: number; data?: ReleaseAssets }
    if (!parsed.ts || !parsed.data || Date.now() - parsed.ts > CACHE_TTL_MS) return null
    return parsed.data
  } catch {
    return null
  }
}

function writeCachedRelease(data: ReleaseAssets) {
  try {
    sessionStorage.setItem(CACHE_KEY, JSON.stringify({ ts: Date.now(), data }))
  } catch {
    // Ignore storage errors in restricted browsing modes.
  }
}

function pickAssetUrl(assets: GitHubAsset[], suffix: string, fallback: string = ''): string {
  const matched = assets.find(
    (item) => typeof item.name === 'string' && item.name.endsWith(suffix) && typeof item.browser_download_url === 'string'
  )
  return matched?.browser_download_url || fallback
}

async function hydrateLatestRelease() {
  if (fetchStarted || typeof window === 'undefined' || typeof fetch === 'undefined') return
  fetchStarted = true

  const cached = readCachedRelease()
  if (cached) {
    releaseAssets.value = cached
    return
  }

  const controller = new AbortController()
  const timeout = window.setTimeout(() => controller.abort(), 5000)

  try {
    const res = await fetch(`https://api.github.com/repos/Puxora/ruxhop/releases/latest`, {
      headers: { Accept: 'application/vnd.github+json' },
      signal: controller.signal,
    })
    if (!res.ok) return

    const payload = (await res.json()) as GitHubLatestResponse
    const rawTag = payload.tag_name?.trim()
    if (!rawTag) return

    const version = rawTag.replace(/^v/i, '')
    const defaults = buildStaticReleaseAssets(version)
    const assets = Array.isArray(payload.assets) ? payload.assets : []
    const releasePageUrl = payload.html_url || defaults.releasePageUrl

    const resolved: ReleaseAssets = {
      version,
      windowsSetup: pickAssetUrl(assets, 'Windows-x64-setup.exe', defaults.windowsSetup),
      windowsPortable: pickAssetUrl(assets, 'Windows-x64-portable.exe', defaults.windowsPortable),
      macosArm64: pickAssetUrl(assets, 'macOS-arm64.dmg') || pickAssetUrl(assets, 'macOS-arm64.zip', releasePageUrl),
      macosX64: pickAssetUrl(assets, 'macOS-x64.dmg') || pickAssetUrl(assets, 'macOS-x64.zip', releasePageUrl),
      androidArm64: pickAssetUrl(assets, 'Android-arm64.apk') || pickAssetUrl(assets, 'Android-arm64-debug.apk') || undefined,
      iosProject: pickAssetUrl(assets, 'iOS-Xcode.zip') || undefined,
      linuxX64: pickAssetUrl(assets, 'linux-x86_64.tar.gz', defaults.linuxX64),
      linuxArm64: pickAssetUrl(assets, 'linux-aarch64.tar.gz', defaults.linuxArm64),
      checksums: pickAssetUrl(assets, 'SHA256SUMS.txt', defaults.checksums),
      releasePageUrl,
    }

    releaseAssets.value = resolved
    writeCachedRelease(resolved)
  } catch {
    // Keep static SITE.version fallback silently.
  } finally {
    window.clearTimeout(timeout)
  }
}

export function useLatestRelease() {
  void hydrateLatestRelease()
  return {
    release: readonly(releaseAssets),
  }
}
