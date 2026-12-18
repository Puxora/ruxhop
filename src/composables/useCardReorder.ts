import { onBeforeUnmount, ref } from 'vue'

interface CardReorderOptions {
  enabled: () => boolean
  onMove: (fromId: string, toId: string) => void
  thresholdPx?: number
  touchHoldMs?: number
}

/**
 * Pointer-based drag-to-reorder composable for device card grids.
 * - Mouse/pen: drag starts once movement exceeds `thresholdPx` (never hijacks clicks or OS file drag-drop).
 * - Touch: drag starts after a short long-press (`touchHoldMs`) so normal page scrolling stays native.
 */
export function useCardReorder(options: CardReorderOptions) {
  const threshold = options.thresholdPx ?? 6
  const touchHoldMs = options.touchHoldMs ?? 260

  const draggingId = ref<string | null>(null)

  let pendingId: string | null = null
  let activePointerId: number | null = null
  let isTouchPointer = false
  let startX = 0
  let startY = 0
  let holdTimer = 0
  let suppressClickUntil = 0

  function clearHoldTimer() {
    if (holdTimer) {
      window.clearTimeout(holdTimer)
      holdTimer = 0
    }
  }

  function preventTouchScroll(event: TouchEvent) {
    if (draggingId.value && event.cancelable) {
      event.preventDefault()
    }
  }

  function detachListeners() {
    clearHoldTimer()
    window.removeEventListener('pointermove', onPointerMove, true)
    window.removeEventListener('pointerup', onPointerEnd, true)
    window.removeEventListener('pointercancel', onPointerEnd, true)
    window.removeEventListener('touchmove', preventTouchScroll, { capture: true })
  }

  function hitTestTargetId(clientX: number, clientY: number): string | null {
    const cards = document.querySelectorAll<HTMLElement>('[data-reorder-id]')
    for (const el of cards) {
      const rect = el.getBoundingClientRect()
      if (
        clientX >= rect.left
        && clientX <= rect.right
        && clientY >= rect.top
        && clientY <= rect.bottom
      ) {
        return el.dataset.reorderId || null
      }
    }
    return null
  }

  function activateDrag(id: string) {
    draggingId.value = id
    if (isTouchPointer && typeof navigator !== 'undefined' && 'vibrate' in navigator) {
      try {
        navigator.vibrate(12)
      } catch {
        // Ignore browsers blocking vibration without gesture flags.
      }
    }
  }

  function onPointerMove(event: PointerEvent) {
    if (activePointerId !== null && event.pointerId !== activePointerId) return
    const dx = event.clientX - startX
    const dy = event.clientY - startY

    if (!draggingId.value) {
      if (!pendingId) return
      const distance = Math.hypot(dx, dy)
      if (isTouchPointer) {
        if (distance > 8) {
          // User moved finger before long-press elapsed: yield cleanly to native scrolling.
          cleanup()
        }
        return
      }
      if (distance >= threshold) {
        activateDrag(pendingId)
      } else {
        return
      }
    }

    const activeId = draggingId.value
    if (!activeId) return
    const targetId = hitTestTargetId(event.clientX, event.clientY)
    if (targetId && targetId !== activeId) {
      options.onMove(activeId, targetId)
    }
  }

  function cleanup() {
    if (draggingId.value) {
      suppressClickUntil = performance.now() + 180
    }
    draggingId.value = null
    pendingId = null
    activePointerId = null
    isTouchPointer = false
    detachListeners()
  }

  function onPointerEnd(event: PointerEvent) {
    if (activePointerId !== null && event.pointerId !== activePointerId) return
    cleanup()
  }

  function onPointerDown(event: PointerEvent, id: string) {
    if (!options.enabled()) return
    if (event.pointerType === 'mouse' && event.button !== 0) return

    cleanup()
    pendingId = id
    activePointerId = event.pointerId
    isTouchPointer = event.pointerType === 'touch'
    startX = event.clientX
    startY = event.clientY

    window.addEventListener('pointermove', onPointerMove, true)
    window.addEventListener('pointerup', onPointerEnd, true)
    window.addEventListener('pointercancel', onPointerEnd, true)

    if (isTouchPointer) {
      window.addEventListener('touchmove', preventTouchScroll, { capture: true, passive: false })
      holdTimer = window.setTimeout(() => {
        holdTimer = 0
        if (pendingId === id) {
          activateDrag(id)
        }
      }, touchHoldMs)
    }
  }

  function shouldIgnoreClick(): boolean {
    return Boolean(draggingId.value) || performance.now() < suppressClickUntil
  }

  onBeforeUnmount(() => {
    detachListeners()
  })

  return {
    draggingId,
    onPointerDown,
    shouldIgnoreClick,
  }
}
