<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
import { GRANT_PREFIX, INVITATION_PREFIX } from './account'

const emit = defineEmits<{ result: [value: string]; error: [] }>()
const video = ref<HTMLVideoElement>()
let stream: MediaStream | undefined,
  timer = 0,
  ended = false
function stop() {
  ended = true
  clearTimeout(timer)
  stream?.getTracks().forEach((track) => track.stop())
}
onUnmounted(stop)
onMounted(async () => {
  try {
    const { default: jsQR } = await import('jsqr')
    if (ended) return
    stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: 'environment' } })
    const camera = video.value
    if (ended || !camera) return stop()
    camera.srcObject = stream
    await camera.play()
    const canvas = document.createElement('canvas'),
      ctx = canvas.getContext('2d', { willReadFrequently: true })!
    function read() {
      if (ended || !camera) return
      if (camera.videoWidth) {
        const w = (canvas.width = Math.min(camera.videoWidth, 800))
        canvas.height = (w * camera.videoHeight) / camera.videoWidth
        ctx.drawImage(camera, 0, 0, w, canvas.height)
        const code = jsQR(ctx.getImageData(0, 0, w, canvas.height).data, w, canvas.height)
        if (
          code &&
          (code.data.startsWith(INVITATION_PREFIX) || code.data.startsWith(GRANT_PREFIX))
        ) {
          stop()
          emit('result', code.data)
          return
        }
      }
      timer = window.setTimeout(read, 180)
    }
    read()
  } catch {
    if (!ended) emit('error')
    stop()
  }
})
</script>
<template><video ref="video" playsinline muted /></template>
