import { defineConfig, normalizePath, type Plugin } from 'vite'
import vue from '@vitejs/plugin-vue'
import { fileURLToPath } from 'node:url'

// Scope the browser adapter to wasm-bindgen's two network constructors.
// Regenerating the bindings leaves this hook intact. Never patch window globals.
function irohBrowserTransport(): Plugin {
  const entry = normalizePath(fileURLToPath(new URL('./src/wasm/relayleaf_web.js', import.meta.url)))
  return {
    name: 'relayleaf-iroh-transport',
    enforce: 'pre',
    transform(code, id) {
      if (normalizePath(id.split('?')[0]) !== entry) return
      if (!code.includes('new Request(') || !code.includes('new WebSocket(')) {
        this.error('Unexpected wasm-bindgen transport. Check the Relayleaf browser adapter.')
      }
      const bindings = code
        .replaceAll('new Request(', 'relayRequest(')
        .replaceAll('new WebSocket(', 'relaySocket(')
      return {
        code: "import { relayRequest, relaySocket } from '../web/relayTransport'\n" + bindings,
        map: null,
      }
    },
  }
}

export default defineConfig({
  base: './',
  plugins: [irohBrowserTransport(), vue()],
  clearScreen: false,
  server: { watch: { ignored: ['**/target/**', '**/src-tauri/**', '**/crates/**'] } },
  build: { target: 'es2022' },
})
