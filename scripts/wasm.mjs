import { spawnSync } from 'node:child_process'
import { existsSync } from 'node:fs'
const out = 'src/wasm'
if (
  process.argv.includes('--if-missing') &&
  ['relayleaf_web.js', 'relayleaf_web.d.ts', 'relayleaf_web_bg.wasm'].every((file) =>
    existsSync(out + '/' + file),
  )
)
  process.exit(0)
function run(cmd, args) {
  const r = spawnSync(cmd, args, { stdio: 'inherit' })
  if (r.error) throw r.error
  if (r.status !== 0) process.exit(r.status ?? 1)
}
run('cargo', [
  'build',
  '--locked',
  '--release',
  '--target',
  'wasm32-unknown-unknown',
  '-p',
  'relayleaf-web',
])
run('wasm-bindgen', [
  '--target',
  'web',
  '--out-dir',
  out,
  'target/wasm32-unknown-unknown/release/relayleaf_web.wasm',
])
