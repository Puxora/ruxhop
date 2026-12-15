import { copyFileSync, renameSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const icons = 'src-tauri/icons'
const cli = fileURLToPath(import.meta.resolve('@tauri-apps/cli/tauri.js'))
function generate(output, ...args) {
  execFileSync(process.execPath, [cli, 'icon', 'assets/ruxhop.json', '--output', output, ...args], {
    stdio: 'inherit',
  })
}

generate(icons)
generate('public', '--png', '192', '--png', '512')
for (const size of [192, 512]) {
  renameSync(`public/${size}x${size}.png`, `public/app-${size}.png`)
}
copyFileSync(`${icons}/64x64.png`, 'public/ruxhop.png')
copyFileSync(`${icons}/ios/AppIcon-60x60@3x.png`, 'public/apple-touch-icon.png')
copyFileSync(
  `${icons}/ios/AppIcon-512@2x.png`,
  'ios/App/Assets.xcassets/AppIcon.appiconset/Icon.png',
)
