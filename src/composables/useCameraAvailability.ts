import { onBeforeUnmount, onMounted, ref, type Ref } from 'vue'

function isLikelyMobileDevice(): boolean {
  if (typeof navigator === 'undefined') return false
  const ua = navigator.userAgent || ''
  if (/iPhone|iPad|iPod|Android/i.test(ua)) return true
  if (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1) return true
  if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
    return window.matchMedia('(pointer: coarse)').matches && navigator.maxTouchPoints > 0
  }
  return false
}

export function useCameraAvailability(): Ref<boolean> {
  const mediaDevices = typeof navigator !== 'undefined' ? navigator.mediaDevices : undefined
  const canRequestCamera = Boolean(mediaDevices?.getUserMedia)
  const mobile = isLikelyMobileDevice()
  const available = ref(canRequestCamera && mobile)

  let probeSeq = 0
  let unmounted = false

  async function probe() {
    if (!canRequestCamera || !mediaDevices) {
      available.value = false
      return
    }
    if (typeof mediaDevices.enumerateDevices !== 'function') {
      available.value = mobile
      return
    }
    const seq = ++probeSeq
    try {
      const devices = await mediaDevices.enumerateDevices()
      if (unmounted || seq !== probeSeq) return
      if (devices.some((device) => device.kind === 'videoinput')) {
        available.value = true
      } else if (devices.length === 0 && mobile) {
        available.value = true
      } else {
        available.value = false
      }
    } catch {
      if (!unmounted && seq === probeSeq) {
        available.value = mobile
      }
    }
  }

  onMounted(() => {
    void probe()
    mediaDevices?.addEventListener?.('devicechange', probe)
  })

  onBeforeUnmount(() => {
    unmounted = true
    mediaDevices?.removeEventListener?.('devicechange', probe)
  })

  return available
}
