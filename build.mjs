// 在这里填写版本号，例如 '2.4.0'。留空时运行脚本会提示输入，回车沿用当前版本。
const VERSION = ''

import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { createInterface } from 'node:readline/promises'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'
import { syncVersion } from './scripts/desktop-version.mjs'

const root = fileURLToPath(new URL('.', import.meta.url))
process.chdir(root)

async function main() {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      'dry-run': { type: 'boolean' },
      notarize: { type: 'boolean' },
      arch: { type: 'string' },
      help: { type: 'boolean', short: 'h' },
    },
  })
  if (values.help) {
    console.log('node build.mjs [X.Y.Z] [--dry-run] [--arch arm64|x64|all] [--notarize]')
    console.log('Windows 生成 EXE，macOS 生成 APP 和 DMG。架构选择及公证仅适用于 Mac。')
    return
  }
  const mac = process.platform === 'darwin'
  if (!mac && process.platform !== 'win32') throw new Error('请在 Windows 或 macOS 上运行')
  if (!mac && (values.notarize || values.arch !== undefined)) throw new Error('架构选择和 Apple 公证需要 macOS')
  const arch = values.arch ?? process.arch
  if (mac && !['all', 'arm64', 'x64'].includes(arch)) throw new Error('请选择 arm64、x64 或 all')
  if (positionals.length > 1) throw new Error('只需提供一个版本号')

  const dry = values['dry-run']
  const current = JSON.parse(readFileSync('package.json', 'utf8')).version
  let version = (positionals[0] ?? VERSION).trim()
  if (!version && !dry && process.stdin.isTTY) {
    const rl = createInterface({ input: process.stdin, output: process.stdout })
    try {
      version = (await rl.question(`请输入版本号（回车使用 ${current}）：`)).trim()
    } finally {
      rl.close()
    }
  }
  version = (version || current).replace(/^v/i, '')
  if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)
    || version.split('.').some(part => Number(part) > 65535)) {
    throw new Error('请输入三段数字版本号，例如 2.4.0，每段为 0 到 65535')
  }
  console.log(`[Xboard] ${mac ? 'macOS' : 'Windows'} · ${arch} · ${current} → ${version}${dry ? '（仅预览）' : ''}`)
  // 正式公证时由 Mac 发布脚本在证书检查通过后同步版本。
  if (!values.notarize || dry) syncVersion(root, version, dry)
  function run(...args) {
    console.log('node', ...args)
    if (dry) return
    const result = spawnSync(process.execPath, args, { stdio: 'inherit' })
    if (result.error) throw result.error
    if (result.status !== 0) throw new Error(`构建失败（${result.signal ?? result.status}）`)
  }
  if (values.notarize) {
    run('scripts/release-mac.mjs', version, '--arch', arch)
    return
  }
  if (mac) {
    for (const cpu of arch === 'all' ? ['arm64', 'x64'] : [arch]) {
      const target = cpu === 'arm64' ? 'aarch64-apple-darwin' : 'x86_64-apple-darwin'
      run('scripts/tauri-runner.mjs', 'build', '--target', target, '--bundles', 'app,dmg')
      console.log(`产物目录 src-tauri/target/${target}/release/bundle/`)
    }
  } else {
    run('scripts/tauri-runner.mjs', 'build', '--bundles', 'nsis')
    console.log('产物目录 src-tauri/target/release/bundle/nsis/')
  }
}

main().catch(error => {
  console.error('[Xboard]', error.message)
  process.exitCode = 1
})
