import { readdirSync, writeFileSync, readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
const assets = [
  'index.html',
  'app-192.png',
  'app-512.png',
  'manifest.webmanifest',
  'relayleaf.svg',
  ...readdirSync('dist/assets').map((f) => 'assets/' + f),
]
const digest = createHash('sha256')
for (const file of assets) digest.update(readFileSync('dist/' + file))
const src = readFileSync('scripts/worker.js', 'utf8')
digest.update(src)
writeFileSync(
  'dist/sw.js',
  'const FILES=' +
    JSON.stringify(assets) +
    ', BUILD=' +
    JSON.stringify(digest.digest('hex').slice(0, 16)) +
    ';\n' +
    src,
)
