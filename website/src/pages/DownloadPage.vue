<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowRight,
  ArrowUpRight,
  Download,
  Globe,
  Laptop,
  Monitor,
  Server,
  Smartphone,
  Terminal,
} from 'lucide-vue-next'
import { SITE } from '@/data/site'
import {
  LINUX_INSTALL_SNIPPET,
  PLATFORM_DOWNLOADS,
  buildVerifySnippet,
  type PlatformId,
} from '@/data/releases'
import { usePlatform } from '@/composables/usePlatform'
import { useLatestRelease } from '@/composables/useLatestRelease'
import CommandSnippet from '@/components/CommandSnippet.vue'

const { t } = useI18n()
const { platform, platformLabel } = usePlatform()
const { release } = useLatestRelease()

const initialPlatform: PlatformId =
  platform.value === 'unknown' ? 'windows' : platform.value

const selectedId = ref<PlatformId>(initialPlatform)

const selectedItem = computed(
  () => PLATFORM_DOWNLOADS.find((item) => item.id === selectedId.value) ?? PLATFORM_DOWNLOADS[0]
)

const primaryHref = computed(() => {
  const item = selectedItem.value
  const asset = item.assetKey ? release.value[item.assetKey] : undefined
  return asset || item.href
})

const androidApkAvailable = computed(() => selectedId.value === 'android' && Boolean(release.value.androidArm64))
const androidApkIsDebug = computed(() => release.value.androidArm64?.endsWith('-debug.apk'))
const statusKey = computed(() =>
  androidApkAvailable.value && !androidApkIsDebug.value
    ? 'download.platforms.android.releaseStatus'
    : selectedItem.value.statusKey
)
const requirementKey = computed(() => {
  if (!androidApkAvailable.value) return selectedItem.value.requirementKey
  return androidApkIsDebug.value
    ? 'download.platforms.android.debugApkRequirement'
    : 'download.platforms.android.apkRequirement'
})

const secondaryHref = computed(() => {
  const item = selectedItem.value
  if (item.secondaryAssetKey) return release.value[item.secondaryAssetKey]
  return undefined
})

const verifySnippet = computed(() => buildVerifySnippet(release.value.version))

const platformCommandMap: Partial<Record<PlatformId, { label: string; code: string }>> = {
  windows: {
    label: 'powershell',
    code: 'ruxhop --version\nruxhop status --json',
  },
  macos: {
    label: 'macos-cli',
    code: 'ruxhop --version\nruxhop status --json',
  },
  linux: {
    label: 'linux-cli',
    code: LINUX_INSTALL_SNIPPET,
  },
  android: {
    label: 'android-debug',
    code: 'rustup target add aarch64-linux-android\ncargo install cargo-ndk --locked --version 4.1.2\n./gradlew :app:assembleDebug',
  },
  ios: {
    label: 'xcodegen',
    code: 'brew install xcodegen\nbash ios/build.sh device\nopen ios/RuxHop.xcodeproj',
  },
  center: {
    label: 'docker-compose',
    code: 'docker compose build center\ndocker compose run --rm --no-deps center .venv/bin/python manage.py init admin\ndocker compose up -d',
  },
}

const activeSnippet = computed(() => platformCommandMap[selectedId.value] ?? null)
</script>

<template>
  <div class="site-container download-page">
    <header class="page-head">
      <div class="head-row">
        <h1 class="page-title">{{ t('download.title') }}</h1>
        <span class="ver-pill">v{{ release.version }}</span>
      </div>

      <div class="platform-tabs" role="tablist">
        <button
          v-for="item in PLATFORM_DOWNLOADS"
          :key="item.id"
          type="button"
          role="tab"
          :aria-selected="selectedId === item.id"
          class="platform-tab"
          :class="{ 'is-active': selectedId === item.id }"
          @click="selectedId = item.id"
        >
          <Monitor v-if="item.id === 'windows'" class="h-3.5 w-3.5" />
          <Laptop v-else-if="item.id === 'macos'" class="h-3.5 w-3.5" />
          <Terminal v-else-if="item.id === 'linux'" class="h-3.5 w-3.5" />
          <Smartphone v-else-if="item.id === 'android' || item.id === 'ios'" class="h-3.5 w-3.5" />
          <Globe v-else-if="item.id === 'web'" class="h-3.5 w-3.5" />
          <Server v-else class="h-3.5 w-3.5" />
          <span>{{ t(`download.platforms.${item.id}.short`) }}</span>
        </button>
      </div>
    </header>

    <div class="spotlight-stage animate-rise">
      <div class="stage-main">
        <div class="stage-badges">
          <span class="status-pill">{{ t(statusKey) }}</span>
          <span v-if="platformLabel && selectedId === platform" class="detected-pill">
            {{ t('download.detectedOs', { platform: platformLabel }) }}
          </span>
          <span class="arch-pill">{{ t(selectedItem.archKey) }}</span>
        </div>

        <h2 class="stage-title">{{ t(selectedItem.nameKey) }}</h2>
        <p class="stage-summary">{{ t(selectedItem.summaryKey) }}</p>
        <p class="stage-req">{{ t(requirementKey) }}</p>

        <div class="stage-actions">
          <a
            v-if="selectedItem.external && primaryHref"
            :href="primaryHref"
            target="_blank"
            rel="noopener noreferrer"
            class="btn-brand"
          >
            <Download class="h-4 w-4" />
            <span>{{ t(androidApkAvailable ? 'download.platforms.android.downloadApk' : selectedItem.actionKey) }}</span>
          </a>
          <RouterLink v-else-if="selectedItem.to" :to="selectedItem.to" class="btn-brand">
            <span>{{ t(selectedItem.actionKey) }}</span>
            <ArrowRight class="h-4 w-4" />
          </RouterLink>

          <a
            v-if="selectedItem.secondaryActionKey && secondaryHref"
            :href="secondaryHref"
            target="_blank"
            rel="noopener noreferrer"
            class="btn-secondary"
          >
            <Download class="h-4 w-4" />
            <span>{{ t(selectedItem.secondaryActionKey) }}</span>
          </a>
          <a
            v-else
            :href="SITE.releasesUrl"
            target="_blank"
            rel="noopener noreferrer"
            class="btn-secondary"
          >
            <span>{{ t('download.viewAllReleases') }}</span>
            <ArrowUpRight class="h-4 w-4" />
          </a>
        </div>

        <a
          v-if="selectedItem.secondaryActionKey && secondaryHref"
          :href="release.releasePageUrl"
          target="_blank"
          rel="noopener noreferrer"
          class="all-releases-link"
        >
          <span>{{ t('download.viewAllReleases') }}</span>
          <ArrowUpRight class="h-3.5 w-3.5" />
        </a>
      </div>

      <div v-if="!androidApkAvailable" class="stage-side">
        <CommandSnippet
          v-if="activeSnippet"
          :label="activeSnippet.label"
          :code="activeSnippet.code"
        />
        <div v-else class="web-preview-box">
          <Globe class="h-7 w-7 web-icon" />
          <div class="web-url">{{ SITE.webAppUrl }}</div>
        </div>
      </div>
    </div>

    <div class="verify-row">
      <div class="verify-meta">
        <h3 class="verify-title">{{ t('download.verifyTitle') }}</h3>
        <a
          :href="release.checksums"
          target="_blank"
          rel="noopener noreferrer"
          class="checksum-link"
        >
          <span>{{ t('download.downloadChecksums') }}</span>
          <ArrowUpRight class="h-3.5 w-3.5" />
        </a>
      </div>
      <CommandSnippet label="sha256" :code="verifySnippet" />
    </div>
  </div>
</template>

<style scoped>
.download-page {
  padding-top: clamp(36px, 5vw, 56px);
}

.page-head {
  padding-bottom: 24px;
}

.head-row {
  display: flex;
  align-items: center;
  gap: 12px;
}

.page-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: clamp(1.85rem, 3.2vw, 2.45rem);
  font-weight: 800;
  letter-spacing: -0.032em;
  line-height: 1.1;
  color: var(--ink);
}

.ver-pill {
  font-family: var(--font-mono);
  font-size: 12px;
  font-weight: 600;
  padding: 3px 10px;
  border-radius: 999px;
  background: var(--brand-soft);
  color: var(--brand-text);
}

.platform-tabs {
  margin-top: 22px;
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.platform-tab {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 8px 15px;
  border-radius: 999px;
  border: 1px solid var(--line-strong);
  background: var(--surface);
  color: var(--ink-secondary);
  font-size: 13.5px;
  font-weight: 500;
  cursor: pointer;
  transition: background-color 160ms ease, color 160ms ease, border-color 160ms ease;
}

.platform-tab:hover {
  color: var(--ink);
  background: var(--surface-elevated);
}

.platform-tab.is-active {
  background: var(--cta-bg);
  color: var(--cta-fg);
  border-color: var(--cta-bg);
  font-weight: 600;
}

.spotlight-stage {
  padding: clamp(24px, 3.8vw, 36px);
  border-radius: var(--radius-xl);
  background: var(--surface-elevated);
  box-shadow: var(--shadow-card);
  display: grid;
  grid-template-columns: 1fr;
  gap: 28px;
  align-items: center;
}

@media (min-width: 900px) {
  .spotlight-stage {
    grid-template-columns: 1.08fr 1fr;
    gap: 40px;
  }
}

.stage-badges {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.stage-main:only-child {
  grid-column: 1 / -1;
}

.status-pill {
  padding: 3px 10px;
  border-radius: 999px;
  background: var(--brand-soft);
  color: var(--brand-text);
  font-size: 12px;
  font-weight: 600;
}

.detected-pill {
  padding: 3px 10px;
  border-radius: 999px;
  background: var(--success-soft);
  color: var(--success);
  font-size: 12px;
  font-weight: 600;
}

.arch-pill {
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--ink-muted);
}

.stage-title {
  margin: 14px 0 0;
  font-family: var(--font-display);
  font-size: clamp(1.45rem, 2.6vw, 1.9rem);
  font-weight: 800;
  letter-spacing: -0.028em;
  color: var(--ink);
}

.stage-summary {
  margin: 10px 0 0;
  font-size: 15px;
  line-height: 1.66;
  color: var(--ink-secondary);
}

.stage-req {
  margin: 10px 0 0;
  font-family: var(--font-mono);
  font-size: 12.5px;
  color: var(--ink-muted);
}

.stage-actions {
  margin-top: 24px;
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
}

.all-releases-link {
  margin-top: 14px;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 13px;
  font-weight: 500;
  color: var(--ink-muted);
  text-decoration: none;
  transition: color 150ms ease;
}

.all-releases-link:hover {
  color: var(--ink);
}

.web-preview-box {
  padding: 36px 24px;
  border-radius: var(--radius-lg);
  background: var(--surface-muted);
  border: 1px solid var(--line);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
}

.web-icon {
  color: var(--brand-text);
}

.web-url {
  font-family: var(--font-mono);
  font-size: 14px;
  font-weight: 600;
  color: var(--ink);
}

.verify-row {
  margin-top: 36px;
  padding-top: 28px;
  border-top: 1px solid var(--line);
  display: grid;
  grid-template-columns: 1fr;
  gap: 16px;
  align-items: center;
}

@media (min-width: 860px) {
  .verify-row {
    grid-template-columns: 240px 1fr;
    gap: 32px;
  }
}

.verify-meta {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.verify-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 1rem;
  font-weight: 700;
  color: var(--ink);
}

.checksum-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 13px;
  font-weight: 600;
  color: var(--brand-text);
  text-decoration: none;
  width: fit-content;
}

.checksum-link:hover {
  text-decoration: underline;
  text-underline-offset: 4px;
}
</style>
