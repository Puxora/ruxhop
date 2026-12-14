import { cp, mkdir, stat } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
const dist = fileURLToPath(new URL('../dist/', import.meta.url))
const web = fileURLToPath(new URL('../center/web/', import.meta.url))
await stat(new URL('../dist/index.html', import.meta.url))
await mkdir(web, { recursive: true })
await cp(dist, web, { recursive: true })
