<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'

interface Particle {
  x: number
  y: number
  vx: number
  vy: number
  radius: number
  accent: boolean
  phase: number
  speed: number
}

interface HopPulse {
  from: number
  to: number
  progress: number
  speed: number
}

interface Palette {
  dotRgb: string
  accentRgb: string
  dotAlpha: number
  accentAlpha: number
  lineAlpha: number
  accentLineAlpha: number
  mouseLineAlpha: number
}

const canvasRef = ref<HTMLCanvasElement | null>(null)

let ctx: CanvasRenderingContext2D | null = null
let rafId = 0
let width = 0
let height = 0
let dpr = 1
let inView = true
let pageVisible = true
let reducedMotion = false
let particles: Particle[] = []
let pulses: HopPulse[] = []
let palette: Palette = {
  dotRgb: '17, 19, 24',
  accentRgb: '214, 58, 14',
  dotAlpha: 0.22,
  accentAlpha: 0.44,
  lineAlpha: 0.09,
  accentLineAlpha: 0.2,
  mouseLineAlpha: 0.28,
}

const pointer = {
  active: false,
  x: 0,
  y: 0,
}

let resizeObserver: ResizeObserver | null = null
let intersectionObserver: IntersectionObserver | null = null
let themeObserver: MutationObserver | null = null
let motionMedia: MediaQueryList | null = null
let lastTime = 0

function readVar(styles: CSSStyleDeclaration, name: string, fallback: string): string {
  return styles.getPropertyValue(name).trim() || fallback
}

function readNum(styles: CSSStyleDeclaration, name: string, fallback: number): number {
  const parsed = Number.parseFloat(styles.getPropertyValue(name))
  return Number.isFinite(parsed) ? parsed : fallback
}

function syncPalette() {
  const styles = getComputedStyle(document.documentElement)
  palette = {
    dotRgb: readVar(styles, '--particle-dot-rgb', palette.dotRgb),
    accentRgb: readVar(styles, '--brand-rgb', palette.accentRgb),
    dotAlpha: readNum(styles, '--particle-dot-alpha', palette.dotAlpha),
    accentAlpha: readNum(styles, '--particle-accent-alpha', palette.accentAlpha),
    lineAlpha: readNum(styles, '--particle-line-alpha', palette.lineAlpha),
    accentLineAlpha: readNum(styles, '--particle-accent-line-alpha', palette.accentLineAlpha),
    mouseLineAlpha: readNum(styles, '--particle-mouse-line-alpha', palette.mouseLineAlpha),
  }
}

function targetParticleCount(w: number, h: number): number {
  const area = w * h
  if (w < 640) return Math.max(18, Math.min(28, Math.round(area / 19000)))
  return Math.max(36, Math.min(62, Math.round(area / 18500)))
}

function seedParticles() {
  const count = targetParticleCount(width, height)
  particles = Array.from({ length: count }, (_, idx) => {
    const accent = idx % 3 === 0
    const angle = Math.random() * Math.PI * 2
    const speed = 0.16 + Math.random() * 0.24
    return {
      x: Math.random() * width,
      y: Math.random() * height,
      vx: Math.cos(angle) * speed,
      vy: Math.sin(angle) * speed,
      radius: accent ? 1.9 + Math.random() * 1.15 : 1.3 + Math.random() * 0.9,
      accent,
      phase: Math.random() * Math.PI * 2,
      speed: 0.0012 + Math.random() * 0.0014,
    }
  })
  pulses = []
}

function resizeCanvas() {
  const canvas = canvasRef.value
  if (!canvas) return
  const rect = canvas.getBoundingClientRect()
  const nextW = Math.max(1, Math.round(rect.width))
  const nextH = Math.max(1, Math.round(rect.height))
  const nextDpr = Math.min(window.devicePixelRatio || 1, 2)

  const changedSize = Math.abs(nextW - width) > 2 || Math.abs(nextH - height) > 2 || nextDpr !== dpr
  if (!changedSize) return

  const prevW = width
  const prevH = height
  width = nextW
  height = nextH
  dpr = nextDpr

  canvas.width = Math.round(width * dpr)
  canvas.height = Math.round(height * dpr)
  ctx = canvas.getContext('2d')
  if (ctx) {
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
  }

  if (!particles.length || !prevW || !prevH) {
    seedParticles()
  } else {
    const sx = width / prevW
    const sy = height / prevH
    for (const p of particles) {
      p.x *= sx
      p.y *= sy
    }
    const desired = targetParticleCount(width, height)
    if (Math.abs(desired - particles.length) > 10) {
      seedParticles()
    }
  }

  if (reducedMotion) {
    drawFrame(performance.now(), 0)
  }
}

function maybeSpawnPulse(linkDistSq: number) {
  if (pulses.length >= 3 || particles.length < 4 || Math.random() > 0.025) return
  const from = Math.floor(Math.random() * particles.length)
  const a = particles[from]
  let best = -1
  let bestDist = linkDistSq
  for (let i = 0; i < particles.length; i++) {
    if (i === from) continue
    const b = particles[i]
    const dx = a.x - b.x
    const dy = a.y - b.y
    const d2 = dx * dx + dy * dy
    if (d2 > 1400 && d2 < bestDist) {
      bestDist = d2
      best = i
    }
  }
  if (best !== -1) {
    pulses.push({
      from,
      to: best,
      progress: 0,
      speed: 0.0085 + Math.random() * 0.006,
    })
  }
}

function drawFrame(now: number, dtScale: number) {
  if (!ctx || !width || !height) return
  ctx.clearRect(0, 0, width, height)

  const linkDist = width < 640 ? 108 : 148
  const linkDistSq = linkDist * linkDist
  const mouseDist = 165
  const mouseDistSq = mouseDist * mouseDist
  const pad = 24

  // Update positions
  if (dtScale > 0) {
    for (const p of particles) {
      if (pointer.active) {
        const dx = pointer.x - p.x
        const dy = pointer.y - p.y
        const d2 = dx * dx + dy * dy
        if (d2 > 400 && d2 < mouseDistSq) {
          const pull = (1 - Math.sqrt(d2) / mouseDist) * 0.012 * dtScale
          p.vx += (dx / Math.sqrt(d2)) * pull
          p.vy += (dy / Math.sqrt(d2)) * pull
        }
      }

      // Soft velocity damping toward gentle cruise speed
      const speedSq = p.vx * p.vx + p.vy * p.vy
      const maxSpeed = 0.56
      if (speedSq > maxSpeed * maxSpeed) {
        const factor = 0.965
        p.vx *= factor
        p.vy *= factor
      }

      p.x += p.vx * dtScale
      p.y += p.vy * dtScale

      if (p.x < -pad) p.x = width + pad
      else if (p.x > width + pad) p.x = -pad
      if (p.y < -pad) p.y = height + pad
      else if (p.y > height + pad) p.y = -pad
    }

    maybeSpawnPulse(linkDistSq)
  }

  // Draw inter-particle connections
  ctx.lineWidth = 1
  for (let i = 0; i < particles.length; i++) {
    const a = particles[i]
    for (let j = i + 1; j < particles.length; j++) {
      const b = particles[j]
      const dx = a.x - b.x
      const dy = a.y - b.y
      const d2 = dx * dx + dy * dy
      if (d2 >= linkDistSq) continue

      const ratio = 1 - Math.sqrt(d2) / linkDist
      const isAccentEdge = a.accent || b.accent
      const rgb = isAccentEdge ? palette.accentRgb : palette.dotRgb
      const baseAlpha = isAccentEdge ? palette.accentLineAlpha : palette.lineAlpha
      ctx.strokeStyle = `rgba(${rgb}, ${(ratio * baseAlpha).toFixed(3)})`
      ctx.beginPath()
      ctx.moveTo(a.x, a.y)
      ctx.lineTo(b.x, b.y)
      ctx.stroke()
    }
  }

  // Draw pointer connection threads
  if (pointer.active) {
    ctx.lineWidth = 1.05
    for (const p of particles) {
      const dx = pointer.x - p.x
      const dy = pointer.y - p.y
      const d2 = dx * dx + dy * dy
      if (d2 >= mouseDistSq) continue
      const ratio = 1 - Math.sqrt(d2) / mouseDist
      ctx.strokeStyle = `rgba(${palette.accentRgb}, ${(ratio * palette.mouseLineAlpha).toFixed(3)})`
      ctx.beginPath()
      ctx.moveTo(p.x, p.y)
      ctx.lineTo(pointer.x, pointer.y)
      ctx.stroke()
    }
  }

  // Draw subtle "hop" packets gliding along links
  if (dtScale > 0 && pulses.length) {
    for (let i = pulses.length - 1; i >= 0; i--) {
      const pulse = pulses[i]
      pulse.progress += pulse.speed * dtScale
      if (pulse.progress >= 1) {
        pulses.splice(i, 1)
        continue
      }
      const a = particles[pulse.from]
      const b = particles[pulse.to]
      if (!a || !b) {
        pulses.splice(i, 1)
        continue
      }
      const dx = b.x - a.x
      const dy = b.y - a.y
      if (dx * dx + dy * dy > linkDistSq * 1.45) {
        pulses.splice(i, 1)
        continue
      }
      const x = a.x + dx * pulse.progress
      const y = a.y + dy * pulse.progress
      const fade = Math.sin(pulse.progress * Math.PI)

      ctx.fillStyle = `rgba(${palette.accentRgb}, ${(fade * 0.22).toFixed(3)})`
      ctx.beginPath()
      ctx.arc(x, y, 5.2, 0, Math.PI * 2)
      ctx.fill()

      ctx.fillStyle = `rgba(${palette.accentRgb}, ${(fade * 0.78).toFixed(3)})`
      ctx.beginPath()
      ctx.arc(x, y, 2.1, 0, Math.PI * 2)
      ctx.fill()
    }
  }

  // Draw particles
  for (const p of particles) {
    const breath = 0.76 + 0.24 * Math.sin(now * p.speed + p.phase)
    if (p.accent) {
      ctx.fillStyle = `rgba(${palette.accentRgb}, ${(palette.accentAlpha * 0.24 * breath).toFixed(3)})`
      ctx.beginPath()
      ctx.arc(p.x, p.y, p.radius * 2.7, 0, Math.PI * 2)
      ctx.fill()

      ctx.fillStyle = `rgba(${palette.accentRgb}, ${(palette.accentAlpha * breath).toFixed(3)})`
    } else {
      ctx.fillStyle = `rgba(${palette.dotRgb}, ${(palette.dotAlpha * breath).toFixed(3)})`
    }
    ctx.beginPath()
    ctx.arc(p.x, p.y, p.radius, 0, Math.PI * 2)
    ctx.fill()
  }
}

function tick(now: number) {
  rafId = 0
  if (!inView || !pageVisible || reducedMotion) return
  const dt = lastTime ? Math.min(34, now - lastTime) : 16.67
  lastTime = now
  drawFrame(now, dt / 16.67)
  rafId = window.requestAnimationFrame(tick)
}

function updateLoop() {
  const shouldRun = inView && pageVisible && !reducedMotion
  if (shouldRun && !rafId) {
    lastTime = 0
    rafId = window.requestAnimationFrame(tick)
  } else if (!shouldRun && rafId) {
    window.cancelAnimationFrame(rafId)
    rafId = 0
  }
}

function handlePointerMove(event: PointerEvent) {
  if (event.pointerType === 'touch' || !canvasRef.value) {
    pointer.active = false
    return
  }
  const rect = canvasRef.value.getBoundingClientRect()
  const inside =
    event.clientX >= rect.left &&
    event.clientX <= rect.right &&
    event.clientY >= rect.top &&
    event.clientY <= rect.bottom

  pointer.active = inside
  if (inside) {
    pointer.x = event.clientX - rect.left
    pointer.y = event.clientY - rect.top
  }
}

function handlePointerLeave() {
  pointer.active = false
}

function handleVisibility() {
  pageVisible = !document.hidden
  updateLoop()
}

function handleMotionChange(event: MediaQueryListEvent) {
  reducedMotion = event.matches
  updateLoop()
  if (reducedMotion) drawFrame(performance.now(), 0)
}

onMounted(() => {
  const canvas = canvasRef.value
  if (!canvas) return

  motionMedia = window.matchMedia('(prefers-reduced-motion: reduce)')
  reducedMotion = motionMedia.matches
  motionMedia.addEventListener('change', handleMotionChange)

  syncPalette()
  resizeCanvas()

  resizeObserver = new ResizeObserver(() => resizeCanvas())
  resizeObserver.observe(canvas)

  intersectionObserver = new IntersectionObserver(
    (entries) => {
      inView = entries.some((entry) => entry.isIntersecting)
      updateLoop()
    },
    { threshold: 0.02 }
  )
  intersectionObserver.observe(canvas)

  themeObserver = new MutationObserver(() => {
    syncPalette()
    if (reducedMotion) drawFrame(performance.now(), 0)
  })
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['class'] })

  window.addEventListener('pointermove', handlePointerMove, { passive: true })
  window.addEventListener('pointerleave', handlePointerLeave)
  document.addEventListener('visibilitychange', handleVisibility)

  if (reducedMotion) {
    drawFrame(performance.now(), 0)
  } else {
    updateLoop()
  }
})

onBeforeUnmount(() => {
  if (rafId) window.cancelAnimationFrame(rafId)
  resizeObserver?.disconnect()
  intersectionObserver?.disconnect()
  themeObserver?.disconnect()
  motionMedia?.removeEventListener('change', handleMotionChange)
  window.removeEventListener('pointermove', handlePointerMove)
  window.removeEventListener('pointerleave', handlePointerLeave)
  document.removeEventListener('visibilitychange', handleVisibility)
})
</script>

<template>
  <canvas ref="canvasRef" class="hero-particles" aria-hidden="true" />
</template>

<style scoped>
.hero-particles {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
  z-index: 0;
  -webkit-mask-image: linear-gradient(to bottom, rgba(0, 0, 0, 0.92) 0%, rgba(0, 0, 0, 1) 72%, transparent 100%);
  mask-image: linear-gradient(to bottom, rgba(0, 0, 0, 0.92) 0%, rgba(0, 0, 0, 1) 72%, transparent 100%);
}
</style>
