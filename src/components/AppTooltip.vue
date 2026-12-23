<script lang="ts">
interface TooltipController {
  el: () => HTMLElement | undefined
  cancel: () => void
}

let activeController: TooltipController | null = null
let pendingController: TooltipController | null = null
</script>

<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref, watch, useId } from 'vue'

const props = withDefaults(
  defineProps<{
    content?: string
    placement?: 'top' | 'bottom'
    align?: 'center' | 'start'
    delay?: number
    breakAll?: boolean
    onlyWhenTruncated?: boolean
    disabled?: boolean
    block?: boolean
  }>(),
  {
    content: '',
    placement: 'top',
    align: 'center',
    delay: 240,
    breakAll: false,
    onlyWhenTruncated: false,
    disabled: false,
    block: false,
  },
)

const tooltipId = useId()
const triggerRef = ref<HTMLElement>()
const tipRef = ref<HTMLElement>()
const visible = ref(false)
const actualPlacement = ref<'top' | 'bottom'>(props.placement)
const coords = ref({ top: 0, left: 0 })

let showTimer = 0
let hideTimer = 0

function isContentTruncated(): boolean {
  const root = triggerRef.value
  if (!root) return false
  const el = (root.firstElementChild as HTMLElement | null) ?? root
  return el.scrollWidth > el.clientWidth + 1
}

function updatePosition() {
  const trigger = triggerRef.value
  const tip = tipRef.value
  if (!trigger || !tip) return

  // The wrapper can be wider than the trigger or empty for absolute buttons.
  const anchor = trigger.firstElementChild ?? trigger
  const rect = anchor.getBoundingClientRect()
  if (!rect.width || !rect.height || rect.bottom < 0 || rect.top > window.innerHeight) {
    close(true)
    return
  }
  const tipRect = tip.getBoundingClientRect()
  const gap = 8
  const pad = 10
  const vw = window.innerWidth
  const vh = window.innerHeight

  let nextPlacement: 'top' | 'bottom' = props.placement
  if (nextPlacement === 'top' && rect.top - tipRect.height - gap < pad) {
    if (rect.bottom + tipRect.height + gap <= vh - pad) {
      nextPlacement = 'bottom'
    }
  } else if (nextPlacement === 'bottom' && rect.bottom + tipRect.height + gap > vh - pad) {
    if (rect.top - tipRect.height - gap >= pad) {
      nextPlacement = 'top'
    }
  }
  actualPlacement.value = nextPlacement

  const top =
    nextPlacement === 'top'
      ? Math.max(pad, rect.top - tipRect.height - gap)
      : Math.min(vh - tipRect.height - pad, rect.bottom + gap)

  const rawLeft =
    props.align === 'start'
      ? rect.left - 8
      : rect.left + rect.width / 2 - tipRect.width / 2
  const left = Math.min(Math.max(pad, rawLeft), Math.max(pad, vw - tipRect.width - pad))

  coords.value = { top, left }
}

const controller: TooltipController = {
  el: () => triggerRef.value,
  cancel: () => close(true),
}

function open() {
  if (props.disabled || !props.content) return
  if (props.onlyWhenTruncated && !isContentTruncated()) return

  const currentRoot = triggerRef.value
  // If a descendant tooltip is already pending or visible, keep the inner one.
  const activeEl = activeController?.el()
  if (activeController && activeController !== controller && currentRoot && activeEl && currentRoot.contains(activeEl)) {
    return
  }
  const pendingEl = pendingController?.el()
  if (pendingController && pendingController !== controller && currentRoot && pendingEl && currentRoot.contains(pendingEl)) {
    return
  }

  // Dismiss any other tooltip (e.g. parent row tooltip when entering an inner button).
  if (pendingController && pendingController !== controller) {
    pendingController.cancel()
  }
  if (activeController && activeController !== controller) {
    activeController.cancel()
  }

  window.clearTimeout(hideTimer)
  window.clearTimeout(showTimer)
  pendingController = controller
  showTimer = window.setTimeout(async () => {
    if (pendingController === controller) pendingController = null
    if (props.disabled || !props.content) return
    if (document.hidden || !document.hasFocus() || props.disabled || !props.content) return
    if (activeController && activeController !== controller) {
      activeController.cancel()
    }
    activeController = controller
    visible.value = true
    await nextTick()
    updatePosition()
  }, props.delay)
}

function close(immediate = false) {
  window.clearTimeout(showTimer)
  window.clearTimeout(hideTimer)
  if (pendingController === controller) pendingController = null
  if (immediate) {
    if (activeController === controller) activeController = null
    visible.value = false
    return
  }
  hideTimer = window.setTimeout(() => {
    if (activeController === controller) activeController = null
    visible.value = false
  }, 60)
}

function onFocusIn(event: FocusEvent) {
  const target = event.target as HTMLElement | null
  if (!target) return
  try {
    if (!target.matches(':focus-visible')) return
  } catch {
    return
  }
  open()
}

function onPointerEnter(event: PointerEvent) {
  if (event.pointerType === 'mouse' || event.pointerType === 'pen') open()
}

function dismiss() { close(true) }
function escape(event: KeyboardEvent) {
  if (event.key === 'Escape' && visible.value) {
    event.stopPropagation()
    dismiss()
  }
}
watch(visible, (shown, _, cleanup) => {
  if (!shown) return
  // Keep a single active tooltip responsive, even in scrolling modal bodies.
  const observer = new ResizeObserver(updatePosition)
  if (triggerRef.value) observer.observe(triggerRef.value)
  if (tipRef.value) observer.observe(tipRef.value)
  window.addEventListener('resize', updatePosition)
  window.addEventListener('scroll', dismiss, true)
  window.addEventListener('blur', dismiss)
  window.addEventListener('keydown', escape, true)
  document.addEventListener('visibilitychange', dismiss)
  cleanup(() => {
    observer.disconnect()
    window.removeEventListener('resize', updatePosition)
    window.removeEventListener('scroll', dismiss, true)
    window.removeEventListener('blur', dismiss)
    window.removeEventListener('keydown', escape, true)
    document.removeEventListener('visibilitychange', dismiss)
  })
}, { flush: 'post' })
watch(() => props.content, async () => {
  if (!props.content) dismiss()
  else if (visible.value) { await nextTick(); updatePosition() }
})
watch(() => props.disabled, disabled => { if (disabled) dismiss() })
onBeforeUnmount(dismiss)
</script>

<template>
  <span
    ref="triggerRef"
    class="tooltip-trigger"
    :class="{ 'is-block': block }"
    :aria-describedby="visible ? tooltipId : undefined"
    @pointerenter="onPointerEnter"
    @pointerleave="close(false)"
    @pointercancel="dismiss"
    @focusin="onFocusIn"
    @focusout="close(true)"
    @pointerdown="dismiss"
  >
    <slot />
  </span>

  <Teleport to="body">
    <Transition name="app-tip">
      <div
        v-if="visible && content"
        ref="tipRef"
        :id="tooltipId"
        role="tooltip"
        class="app-tooltip"
        :class="[`is-${actualPlacement}`, { 'is-break-all': breakAll }]"
        :style="{ top: `${coords.top}px`, left: `${coords.left}px` }"
      >
        {{ content }}
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.tooltip-trigger {
  display: inline-flex;
  align-items: center;
  min-width: 0;
  max-width: 100%;
}

.tooltip-trigger.is-block {
  display: flex;
  width: 100%;
}
</style>

<style>
.app-tooltip {
  position: fixed;
  z-index: 90;
  max-width: min(300px, calc(100vw - 24px));
  padding: 6px 10px;
  border-radius: 8px;
  background: var(--tooltip-bg);
  color: var(--tooltip-ink);
  border: 1px solid var(--tooltip-border);
  box-shadow: var(--shadow-tooltip);
  font-size: 12px;
  font-weight: 500;
  line-height: 1.4;
  letter-spacing: 0.005em;
  pointer-events: none;
  user-select: none;
  white-space: pre-wrap;
  overflow-wrap: break-word;
}

.app-tooltip.is-break-all {
  font-family: ui-monospace, 'Cascadia Mono', 'SF Mono', Menlo, Consolas, monospace;
  font-size: 11.5px;
  line-height: 1.45;
  word-break: break-all;
}

.app-tip-enter-active,
.app-tip-leave-active {
  transition:
    opacity 0.14s cubic-bezier(0.22, 1, 0.36, 1),
    transform 0.14s cubic-bezier(0.22, 1, 0.36, 1);
}

.app-tip-enter-from,
.app-tip-leave-to {
  opacity: 0;
}

.app-tip-enter-from.is-top,
.app-tip-leave-to.is-top {
  transform: translateY(4px) scale(0.97);
}

.app-tip-enter-from.is-bottom,
.app-tip-leave-to.is-bottom {
  transform: translateY(-4px) scale(0.97);
}
</style>
