import { defineConfig, normalizePath, type Plugin } from 'vite'
import vue from '@vitejs/plugin-vue'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const pkg = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf-8')) as {
  version: string
  repository: string
}

// Scope the browser adapter to wasm-bindgen's two network constructors.
// Regenerating the bindings leaves this hook intact. Never patch window globals.
function irohBrowserTransport(): Plugin {
  const entry = normalizePath(fileURLToPath(new URL('./src/wasm/ruxhop_web.js', import.meta.url)))
  return {
    name: 'ruxhop-iroh-transport',
    enforce: 'pre',
    transform(code, id) {
      if (normalizePath(id.split('?')[0]) !== entry) return
      if (!code.includes('new Request(') || !code.includes('new WebSocket(')) {
        this.error('Unexpected wasm-bindgen transport. Check the RuxHop browser adapter.')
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
  define: {
    __APP_VERSION__: JSON.stringify(pkg.version),
    __REPO_URL__: JSON.stringify(pkg.repository),
  },
  plugins: [irohBrowserTransport(), vue()],
  clearScreen: false,
  server: { watch: { ignored: ['**/target/**', '**/src-tauri/**', '**/crates/**'] } },
  build: { target: 'es2022' },
})
