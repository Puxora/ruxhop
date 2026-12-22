<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  CheckCircle2,
  Globe,
  Laptop,
  Lock,
  Monitor,
  Server,
  ShieldCheck,
  Smartphone,
  Terminal,
} from 'lucide-vue-next'

type RouteMode = 'lan' | 'p2p' | 'relay'

const { t, tm } = useI18n()
const routeMode = ref<RouteMode>('lan')

const routeOptions: Array<{ id: RouteMode; labelKey: string; rtt: string }> = [
  { id: 'lan', labelKey: 'stage.routes.lan', rtt: '1.2 ms' },
  { id: 'p2p', labelKey: 'stage.routes.p2p', rtt: '14 ms' },
  { id: 'relay', labelKey: 'stage.routes.relay', rtt: '28 ms' },
]

const routeStatusKey = computed(() => {
  if (routeMode.value === 'lan') return 'bento.route.statusLan'
  if (routeMode.value === 'p2p') return 'bento.route.statusP2p'
  return 'bento.route.statusRelay'
})

const platformItems = computed(
  () => tm('bento.platforms.items') as Array<{ name: string; tag: string }>
)

const chunkBlocks = [1, 1, 1, 1, 1, 1, 1, 0.7, 0, 0]
</script>

<template>
  <section class="bento-section section-rule">
    <div class="site-container">
      <div v-reveal class="bento-head">
        <h2 class="section-title">{{ t('bento.title') }}</h2>
      </div>

      <div v-reveal class="bento-grid">
        <!-- Card 1 (Span 7): Interactive Multi-Route Topology -->
        <article class="bento-card span-7">
          <div class="bento-copy">
            <div class="card-bar">
              <h3 class="card-title">{{ t('bento.route.title') }}</h3>
              <div class="mini-tabs" role="tablist">
                <button
                  v-for="opt in routeOptions"
                  :key="opt.id"
                  type="button"
                  role="tab"
                  :aria-selected="routeMode === opt.id"
                  class="mini-tab"
                  :class="{ 'is-active': routeMode === opt.id }"
                  @click="routeMode = opt.id"
                >
                  {{ t(opt.labelKey) }}
                </button>
              </div>
            </div>
            <p class="card-body">{{ t('bento.route.body') }}</p>
          </div>

          <div class="visual-well topology-well">
            <div class="topo-row">
              <div class="topo-node">
                <Laptop class="h-4 w-4" />
                <span>{{ t('bento.route.from') }}</span>
              </div>

              <div class="topo-canvas">
                <svg class="topo-svg" viewBox="0 0 280 86" aria-hidden="true">
                  <!-- Relay arc (highlighted when relay mode active) -->
                  <path
                    d="M 10 56 Q 140 -6 270 56"
                    class="topo-path"
                    :class="{ 'is-active-relay': routeMode === 'relay' }"
                  />
                  <path
                    v-if="routeMode === 'relay'"
                    d="M 10 56 Q 140 -6 270 56"
                    class="topo-pulse is-relay svg-packet-fast"
                  />

                  <!-- Direct straight / gentle path (LAN or P2P) -->
                  <path
                    d="M 10 56 Q 140 72 270 56"
                    class="topo-path"
                    :class="{
                      'is-active-lan': routeMode === 'lan',
                      'is-active-p2p': routeMode === 'p2p',
                    }"
                  />
                  <path
                    v-if="routeMode !== 'relay'"
                    d="M 10 56 Q 140 72 270 56"
                    class="topo-pulse svg-packet-fast"
                    :class="`is-${routeMode}`"
                  />
                </svg>

                <span class="relay-pill" :class="{ 'is-lit': routeMode === 'relay' }">
                  <Server class="h-3 w-3" />
                  <span>{{ t('bento.route.relayNode') }}</span>
                </span>
              </div>

              <div class="topo-node">
                <Smartphone class="h-4 w-4" />
                <span>{{ t('bento.route.to') }}</span>
              </div>
            </div>

            <div class="topo-foot">
              <span class="topo-status">{{ t(routeStatusKey) }}</span>
              <span class="topo-rtt" :class="`is-${routeMode}`">
                {{ routeOptions.find((o) => o.id === routeMode)?.rtt }}
              </span>
            </div>
          </div>
        </article>

        <!-- Card 2 (Span 5): Six-Endpoint Native Ecosystem -->
        <article class="bento-card span-5">
          <div class="bento-copy">
            <h3 class="card-title">{{ t('bento.platforms.title') }}</h3>
            <p class="card-body">{{ t('bento.platforms.body') }}</p>
          </div>

          <div class="visual-well platforms-well">
            <div v-for="(item, idx) in platformItems" :key="item.name" class="endpoint-cell">
              <div class="endpoint-head">
                <span class="endpoint-icon">
                  <Monitor v-if="idx === 0" class="h-3.5 w-3.5" />
                  <Laptop v-else-if="idx === 1" class="h-3.5 w-3.5" />
                  <Terminal v-else-if="idx === 2" class="h-3.5 w-3.5" />
                  <Smartphone v-else-if="idx === 3 || idx === 4" class="h-3.5 w-3.5" />
                  <Globe v-else class="h-3.5 w-3.5" />
                </span>
                <span class="endpoint-name">{{ item.name }}</span>
              </div>
              <span class="endpoint-tag">{{ item.tag }}</span>
            </div>
          </div>
        </article>

        <!-- Card 3 (Span 5): 128 GiB Resumable & SHA-256 -->
        <article class="bento-card span-5">
          <div class="bento-copy">
            <h3 class="card-title">{{ t('bento.integrity.title') }}</h3>
            <p class="card-body">{{ t('bento.integrity.body') }}</p>
          </div>

          <div class="visual-well integrity-well">
            <div class="chunk-head">
              <span class="chunk-title">{{ t('bento.integrity.chunkLabel') }}</span>
              <span class="resume-pill">{{ t('bento.integrity.resumeTag') }}</span>
            </div>

            <div class="chunk-bars" aria-hidden="true">
              <span
                v-for="(val, i) in chunkBlocks"
                :key="i"
                class="chunk-tile"
                :class="{ 'is-full': val === 1, 'is-partial': val > 0 && val < 1 }"
              />
            </div>

            <div class="hash-strip">
              <ShieldCheck class="h-4 w-4 hash-icon" />
              <code class="hash-code">sha256: e3b0c442…98fc1c14</code>
              <span class="hash-ok">{{ t('bento.integrity.hashLabel') }}</span>
            </div>
          </div>
        </article>

        <!-- Card 4 (Span 7): End-to-End Zero-Cloud Architecture -->
        <article class="bento-card span-7">
          <div class="bento-copy">
            <h3 class="card-title">{{ t('bento.encryption.title') }}</h3>
            <p class="card-body">{{ t('bento.encryption.body') }}</p>
          </div>

          <div class="visual-well arch-well">
            <div class="arch-center-row">
              <div class="arch-center-box">
                <Server class="h-4 w-4" />
                <div>
                  <div class="arch-node-title">{{ t('bento.encryption.centerNode') }}</div>
                  <div class="arch-node-sub">{{ t('bento.encryption.centerRole') }}</div>
                </div>
              </div>
            </div>

            <div class="arch-lines" aria-hidden="true">
              <span class="dotted-leg" />
              <span class="dotted-leg" />
            </div>

            <div class="arch-data-row">
              <div class="arch-peer">
                <Lock class="h-3.5 w-3.5 peer-lock" />
                <span>{{ t('bento.encryption.senderNode') }}</span>
              </div>

              <div class="arch-pipe">
                <span class="pipe-label">
                  <CheckCircle2 class="h-3.5 w-3.5" />
                  <span>{{ t('bento.encryption.dataPlane') }}</span>
                </span>
              </div>

              <div class="arch-peer">
                <Lock class="h-3.5 w-3.5 peer-lock" />
                <span>{{ t('bento.encryption.receiverNode') }}</span>
              </div>
            </div>
          </div>
        </article>
      </div>
    </div>
  </section>
</template>

<style scoped>
.bento-section {
  padding: clamp(68px, 8vw, 112px) 0;
}

.bento-head {
  max-width: 660px;
}

.section-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: clamp(1.8rem, 3.2vw, 2.55rem);
  font-weight: 800;
  letter-spacing: -0.032em;
  line-height: 1.14;
  color: var(--ink);
}

.bento-grid {
  margin-top: 40px;
  display: grid;
  grid-template-columns: 1fr;
  gap: 18px;
}

@media (min-width: 900px) {
  .bento-grid {
    grid-template-columns: repeat(12, 1fr);
    gap: 20px;
  }

  .span-7 {
    grid-column: span 7;
  }

  .span-5 {
    grid-column: span 5;
  }
}

.bento-card {
  padding: clamp(22px, 3vw, 28px);
  border-radius: var(--radius-xl);
  background: var(--surface);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 22px;
  transition: transform 240ms var(--ease-out-expo), box-shadow 240ms ease;
}

.bento-card:hover {
  transform: translateY(-2px);
  box-shadow: var(--shadow-card-hover);
}

.card-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.card-title {
  margin: 0;
  font-family: var(--font-display);
  font-size: 1.18rem;
  font-weight: 700;
  letter-spacing: -0.018em;
  color: var(--ink);
}

.card-body {
  margin: 9px 0 0;
  font-size: 14.5px;
  line-height: 1.66;
  color: var(--ink-secondary);
}

.mini-tabs {
  display: inline-flex;
  padding: 3px;
  border-radius: 999px;
  background: var(--surface-muted);
  border: 1px solid var(--line);
  gap: 2px;
}

.mini-tab {
  padding: 4px 10px;
  border-radius: 999px;
  border: none;
  background: transparent;
  color: var(--ink-muted);
  font-size: 11.5px;
  font-weight: 600;
  cursor: pointer;
  transition: background-color 150ms ease, color 150ms ease;
}

.mini-tab.is-active {
  background: var(--surface-elevated);
  color: var(--ink);
  box-shadow: var(--shadow-xs);
}

.visual-well {
  padding: 16px;
  border-radius: var(--radius-lg);
  background: var(--surface-muted);
  border: 1px solid var(--line);
}

/* Topology Card Visual */
.topo-row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.topo-node {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 5px;
  padding: 10px 12px;
  border-radius: var(--radius-md);
  background: var(--surface-elevated);
  border: 1px solid var(--line-strong);
  font-size: 11.5px;
  font-weight: 600;
  color: var(--ink);
  min-width: 68px;
}

.topo-canvas {
  position: relative;
  flex: 1;
  min-width: 110px;
}

.topo-svg {
  width: 100%;
  height: 82px;
  display: block;
}

.topo-path {
  fill: none;
  stroke: var(--line-strong);
  stroke-width: 2;
  transition: stroke 200ms ease;
}

.topo-path.is-active-lan {
  stroke: var(--success-soft);
}

.topo-path.is-active-p2p {
  stroke: var(--info-soft);
}

.topo-path.is-active-relay {
  stroke: var(--warning-soft);
}

.topo-pulse {
  fill: none;
  stroke-width: 3;
  stroke-linecap: round;
}

.topo-pulse.is-lan {
  stroke: var(--success);
}

.topo-pulse.is-p2p {
  stroke: var(--info);
}

.topo-pulse.is-relay {
  stroke: var(--warning);
}

.relay-pill {
  position: absolute;
  top: 2px;
  left: 50%;
  transform: translateX(-50%);
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 3px 9px;
  border-radius: 999px;
  background: var(--surface-elevated);
  border: 1px solid var(--line);
  font-size: 11px;
  font-weight: 500;
  color: var(--ink-muted);
  white-space: nowrap;
  transition: color 160ms ease, border-color 160ms ease, background-color 160ms ease;
}

.relay-pill.is-lit {
  color: var(--warning);
  border-color: var(--warning);
  background: var(--surface-elevated);
}

.topo-foot {
  margin-top: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--line);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 12px;
}

.topo-status {
  color: var(--ink-secondary);
}

.topo-rtt {
  font-family: var(--font-mono);
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}

.topo-rtt.is-lan {
  color: var(--success);
}

.topo-rtt.is-p2p {
  color: var(--info);
}

.topo-rtt.is-relay {
  color: var(--warning);
}

/* Platforms Visual (2x3 Compact Grid) */
.platforms-well {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.endpoint-cell {
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding: 10px 11px;
  border-radius: 10px;
  background: var(--surface-elevated);
  border: 1px solid var(--line);
}

.endpoint-head {
  display: flex;
  align-items: center;
  gap: 8px;
}

.endpoint-icon {
  width: 24px;
  height: 24px;
  border-radius: 7px;
  background: var(--brand-soft);
  color: var(--brand-text);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}

.endpoint-name {
  font-size: 13px;
  font-weight: 650;
  color: var(--ink);
  white-space: nowrap;
}

.endpoint-tag {
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--ink-muted);
  line-height: 1.35;
}

/* Integrity Visual */
.integrity-well {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.chunk-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 12px;
}

.chunk-title {
  font-weight: 600;
  color: var(--ink);
}

.resume-pill {
  font-family: var(--font-mono);
  font-size: 11px;
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--brand-soft);
  color: var(--brand-text);
  font-weight: 600;
}

.chunk-bars {
  display: grid;
  grid-template-columns: repeat(10, 1fr);
  gap: 5px;
}

.chunk-tile {
  height: 24px;
  border-radius: 5px;
  background: var(--line);
}

.chunk-tile.is-full {
  background: var(--brand);
}

.chunk-tile.is-partial {
  background: var(--brand-soft-strong);
  border: 1px solid var(--brand);
}

.hash-strip {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 7px;
  padding: 9px 11px;
  border-radius: 10px;
  background: var(--surface-elevated);
  border: 1px solid var(--line);
}

.hash-icon {
  color: var(--success);
  flex-shrink: 0;
}

.hash-code {
  font-family: var(--font-mono);
  font-size: 11.5px;
  color: var(--ink-secondary);
}

.hash-ok {
  margin-left: auto;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--success);
}

/* Zero-Cloud Architecture Visual */
.arch-well {
  display: flex;
  flex-direction: column;
  gap: 0;
}

.arch-center-row {
  display: flex;
  justify-content: center;
}

.arch-center-box {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  padding: 10px 14px;
  border-radius: 12px;
  background: var(--surface-elevated);
  border: 1px dashed var(--line-strong);
  color: var(--ink-secondary);
}

.arch-node-title {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--ink);
  line-height: 1.2;
}

.arch-node-sub {
  font-size: 11px;
  color: var(--ink-muted);
}

.arch-lines {
  display: flex;
  justify-content: space-around;
  padding: 0 22%;
  height: 22px;
}

.dotted-leg {
  width: 0;
  border-left: 1.5px dashed var(--line-strong);
}

.arch-data-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
}

.arch-peer {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 9px 12px;
  border-radius: 10px;
  background: var(--surface-elevated);
  border: 1px solid var(--line-strong);
  font-size: 12.5px;
  font-weight: 600;
  color: var(--ink);
}

.peer-lock {
  color: var(--brand-text);
}

.arch-pipe {
  flex: 1;
  min-width: 140px;
  padding: 9px 12px;
  border-radius: 10px;
  background: var(--brand-soft);
  border: 1px solid var(--brand-line);
  text-align: center;
}

.pipe-label {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  font-size: 12px;
  font-weight: 600;
  color: var(--brand-text);
}
</style>
