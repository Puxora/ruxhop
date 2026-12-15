<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Copy, Download, Minus, Plus, X } from 'lucide-vue-next'

defineProps<{ src: string; canSave?: boolean }>()
const emit = defineEmits<{ close: []; copy: []; save: [] }>()
const { t } = useI18n()
const modal = ref<HTMLDialogElement>()
const frame = ref<HTMLElement>()
const image = ref<HTMLImageElement>()
const scale = ref(1)
const offset = ref({ x: 0, y: 0 })
const transform = computed(() =>
  `translate3d(${offset.value.x}px, ${offset.value.y}px, 0) scale(${scale.value})`,
)
type Point = { x: number; y: number }
const pointers = new Map<number, Point>()
const origin = { x: 0, y: 0 }
let tap: Point | undefined
let lastTap: { at: number; point: Point } | undefined
let resize: ResizeObserver | undefined

function point(e: PointerEvent | WheelEvent): Point {
  const rect = frame.value!.getBoundingClientRect()
  return { x: e.clientX - rect.left - rect.width / 2, y: e.clientY - rect.top - rect.height / 2 }
}

function distance(a: Point, b: Point) {
  return Math.hypot(a.x - b.x, a.y - b.y)
}

function pinch() {
  const [a, b] = pointers.values()
  if (!b) return { center: a, span: 1 }
  return {
    center: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 },
    span: Math.max(1, distance(a, b)),
  }
}

// Keep the pixel under the fingers stable. Clamp against the fitted bitmap,
// not the full screen, so narrow screenshots cannot be dragged off-screen.
function zoom(value: number, from = origin, to = from) {
  const view = frame.value
  const img = image.value
  if (!view || !img) return
  const next = Math.min(6, Math.max(1, value))
  const ratio = next / scale.value
  const clamp = (value: number, overflow: number) => {
    const edge = Math.max(0, overflow / 2)
    return Math.max(-edge, Math.min(edge, value))
  }
  offset.value = {
    x: clamp(to.x + (offset.value.x - from.x) * ratio, img.offsetWidth * next - view.clientWidth),
    y: clamp(to.y + (offset.value.y - from.y) * ratio, img.offsetHeight * next - view.clientHeight),
  }
  scale.value = next
}

function begin(e: PointerEvent) {
  if (e.button !== 0 || pointers.size >= 2) return
  const p = point(e)
  pointers.set(e.pointerId, p)
  frame.value?.setPointerCapture(e.pointerId)
  tap = pointers.size === 1 ? p : undefined
  if (!tap) lastTap = undefined
}

function move(e: PointerEvent) {
  if (!pointers.has(e.pointerId)) return
  const p = point(e)
  const before = pinch()
  pointers.set(e.pointerId, p)
  const after = pinch()
  if (tap && distance(p, tap) > 6) tap = undefined
  zoom(scale.value * after.span / before.span, before.center, after.center)
}

function end(e: PointerEvent) {
  if (!pointers.delete(e.pointerId)) return
  const down = tap
  tap = undefined
  if (!down || e.type !== 'pointerup' || pointers.size || distance(down, point(e)) > 6) return
  const bounds = image.value!.getBoundingClientRect()
  if (e.clientX < bounds.left || e.clientX > bounds.right ||
      e.clientY < bounds.top || e.clientY > bounds.bottom) {
    emit('close')
    return
  }
  const at = performance.now()
  if (lastTap && at - lastTap.at < 330 && distance(lastTap.point, down) < 30) {
    zoom(scale.value > 1 ? 1 : 2.5, down)
    lastTap = undefined
  } else {
    lastTap = { at, point: down }
  }
}

function keyboard(event: KeyboardEvent) {
  if (event.metaKey || event.ctrlKey || event.altKey) return
  const next = event.key === '+' || event.key === '=' ? scale.value * 1.5
    : event.key === '-' ? scale.value / 1.5 : event.key === '0' ? 1 : null
  if (next == null) return
  event.preventDefault()
  zoom(next)
}

function wheel(e: WheelEvent) {
  zoom(scale.value * (e.deltaY > 0 ? 0.85 : 1.18), point(e))
}

onMounted(() => {
  modal.value?.showModal()
  resize = new ResizeObserver(() => zoom(scale.value))
  if (frame.value) resize.observe(frame.value)
})
onBeforeUnmount(() => {
  resize?.disconnect()
  modal.value?.close()
})
</script>

<template>
  <Teleport to="body">
    <dialog
      ref="modal"
      class="photo-preview"
      :aria-label="t('clipboardImageAlt')"
      @keydown="keyboard"
      @cancel.prevent="emit('close')"
    >
      <header class="photo-tools">
        <div class="zoom-controls">
          <button type="button" :disabled="scale <= 1" :aria-label="t('zoomOut')" @click="zoom(scale / 1.5)">
            <Minus />
          </button>
          <button type="button" :aria-label="t('resetZoom')" @click="zoom(1)">{{ Math.round(scale * 100) }}%</button>
          <button type="button" :disabled="scale >= 6" :aria-label="t('zoomIn')" @click="zoom(scale * 1.5)">
            <Plus />
          </button>
        </div>
        <button type="button" class="photo-close" autofocus :aria-label="t('close')" @click="emit('close')">
          <X />
        </button>
      </header>
      <div
        ref="frame"
        class="photo-frame"
        :class="{ magnified: scale > 1 }"
        @pointerdown="begin"
        @pointermove="move"
        @pointerup="end"
        @pointercancel="end"
        @lostpointercapture="end"
        @wheel.prevent="wheel"
      >
        <img ref="image" :src="src" :alt="t('clipboardImageAlt')" :style="{ transform }" draggable="false" />
      </div>
      <footer class="photo-actions">
        <button type="button" class="btn btn-secondary" @click="emit('copy')">
          <Copy />{{ t('clipboardCopy') }}
        </button>
        <button v-if="canSave" type="button" class="btn btn-primary" @click="emit('save')">
          <Download />{{ t('save') }}
        </button>
      </footer>
    </dialog>
  </Teleport>
</template>

<style scoped>
.photo-preview {
  position: fixed;
  inset: 0;
  width: 100%;
  height: 100dvh;
  max-width: none;
  max-height: none;
  margin: 0;
  border: 0;
  padding: env(safe-area-inset-top, 0px) env(safe-area-inset-right, 0px)
    env(safe-area-inset-bottom, 0px) env(safe-area-inset-left, 0px);
  background: var(--surface);
  color: var(--ink);
  overflow: hidden;
}
.photo-preview[open] {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
}
.photo-preview::backdrop {
  background: var(--overlay);
}
.photo-tools, .photo-actions, .zoom-controls, .photo-tools button {
  display: flex;
  align-items: center;
  justify-content: center;
}
.photo-tools {
  justify-content: space-between;
  padding: 4px 12px;
}
.photo-tools button {
  min-width: 44px;
  height: 44px;
  border-radius: 50%;
  font-size: 13px;
  font-variant-numeric: tabular-nums;
}
.photo-tools button:disabled {
  opacity: 0.35;
}
.photo-tools button:active {
  background: var(--bg);
}
.photo-tools svg {
  width: 20px;
  height: 20px;
}
.photo-frame {
  display: flex;
  align-items: center;
  justify-content: center;
  min-width: 0;
  min-height: 0;
  background: var(--bg);
  overflow: hidden;
  touch-action: none;
  user-select: none;
  -webkit-user-select: none;
  -webkit-touch-callout: none;
  cursor: zoom-in;
}
.photo-frame.magnified {
  cursor: grab;
}
.photo-frame img {
  max-width: 100%;
  max-height: 100%;
  width: auto;
  height: auto;
  flex: none;
  pointer-events: none;
}
.photo-actions {
  gap: 12px;
  padding: 12px 20px;
}
.photo-actions button {
  flex: 1 1 0;
  max-width: 185px;
  min-height: 44px;
}
</style>
