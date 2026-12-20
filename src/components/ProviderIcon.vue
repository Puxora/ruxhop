<script setup lang="ts">
import type { Provider } from '../account'

withDefaults(
  defineProps<{
    provider: Provider
    size?: number
  }>(),
  {
    size: 16,
  },
)
</script>

<template>
  <img
    v-if="provider === 'linuxdo'"
    src="/linuxdo.png"
    alt=""
    :width="size"
    :height="size"
    class="provider-icon is-linuxdo"
    :style="{ width: `${size}px`, height: `${size}px` }"
    draggable="false"
  />
  <img
    v-else-if="provider === 'google'"
    src="/google.png"
    alt=""
    :width="size"
    :height="size"
    class="provider-icon"
    draggable="false"
  />
  <svg
    v-else
    class="provider-icon is-github"
    :style="{ width: `${size}px`, height: `${size}px` }"
    viewBox="0 0 24 24"
    fill="currentColor"
    aria-hidden="true"
  >
    <path
      d="M12 1.5C6.2 1.5 1.5 6.2 1.5 12c0 4.64 3.01 8.58 7.18 9.97.53.1.72-.23.72-.51 0-.25-.01-1.08-.01-1.96-2.92.63-3.54-1.24-3.54-1.24-.48-1.22-1.17-1.54-1.17-1.54-.95-.65.07-.64.07-.64 1.06.07 1.61 1.09 1.61 1.09.94 1.61 2.46 1.14 3.06.87.09-.68.37-1.14.67-1.41-2.33-.26-4.78-1.17-4.78-5.19 0-1.15.41-2.08 1.08-2.82-.11-.26-.47-1.33.1-2.78 0 0 .88-.28 2.89 1.08a10.05 10.05 0 0 1 5.26 0c2-1.36 2.89-1.08 2.89-1.08.57 1.45.21 2.52.1 2.78.67.74 1.08 1.67 1.08 2.82 0 4.03-2.46 4.92-4.8 5.18.38.33.71.97.71 1.96 0 1.42-.01 2.56-.01 2.91 0 .28.19.62.73.51A10.51 10.51 0 0 0 22.5 12c0-5.8-4.7-10.5-10.5-10.5Z"
    />
  </svg>
</template>

<style scoped>
.provider-icon {
  display: block;
  flex-shrink: 0;
}

.provider-icon.is-linuxdo {
  border-radius: 50%;
  object-fit: cover;
  box-shadow: 0 0 0 1px var(--line);
}
</style>
