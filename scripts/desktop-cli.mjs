// Build for the same platform as the Tauri application, including cross-arch macOS.
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

if (['darwin', 'win32'].includes(process.platform)) {
  const { version } = JSON.parse(readFileSync('package.json', 'utf8'))
  const host = execFileSync('rustc', ['-vV'], { encoding: 'utf8' }).match(/^host: (.+)$/m)[1].trim()
  const triple = process.env.TAURI_ENV_TARGET_TRIPLE || host
  const targets = triple === 'universal-apple-darwin' ? ['aarch64-apple-darwin', 'x86_64-apple-darwin'] : [triple]
  mkdirSync('target/desktop-cli', { recursive: true })
  for (const target of targets) {
    const args = ['build', '-p', 'ruxhop-cli', '--release', '--locked', '--message-format=json-render-diagnostics']
    if (target !== host) args.push('--target', target)
    const log = execFileSync('cargo', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 32 * 1024 ** 2 })
    const bin = log.trim().split('\n').map(line => JSON.parse(line))
      .find(m => m.target?.name === 'ruxhop-cli' && m.executable)?.executable
    if (!bin) throw new Error('Missing RuxHop CLI build artifact')
    copyFileSync(bin, join('target/desktop-cli', version + '-' + target))
  }
}
