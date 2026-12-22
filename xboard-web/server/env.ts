import { existsSync, readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

declare const __XB_PRODUCTION__: boolean

function loadDotEnvFiles() {
  const dirs = new Set<string>([process.cwd()])
  try {
    const here = dirname(fileURLToPath(import.meta.url))
    dirs.add(here)
    dirs.add(dirname(here))
  } catch {
    /* ignore */
  }
  // Production bundles use a separate file. Keep legacy deployments working if it is absent.
  const production = typeof __XB_PRODUCTION__ !== 'undefined' && __XB_PRODUCTION__
  const filenames = production && [...dirs].some(dir => existsSync(join(dir, '.env.production')))
    ? ['.env.production']
    : ['.env.local', '.env']
  for (const dir of dirs) {
    for (const filename of filenames) {
      const file = join(dir, filename)
      if (!existsSync(file)) continue
      try {
        const lines = readFileSync(file, 'utf8').split(/\r?\n/)
        for (const rawLine of lines) {
          const line = rawLine.trim()
          if (!line || line.startsWith('#')) continue
          const eq = line.indexOf('=')
          if (eq <= 0) continue
          const key = line.slice(0, eq).trim()
          if (!key || process.env[key] !== undefined) continue
          let val = line.slice(eq + 1).trim()
          if (
            (val.startsWith('"') && val.endsWith('"')) ||
            (val.startsWith("'") && val.endsWith("'"))
          ) {
            val = val.slice(1, -1)
          }
          process.env[key] = val
        }
      } catch {
        /* ignore */
      }
    }
  }
}

loadDotEnvFiles()
