import type { RemoteSite } from '@/utils/remoteSites'

export type SiteConfInfo = {
  path: string
  raw: string
  names: string[]
  root: string
  index: string
  phpVersion: string
  sslCert: string
  sslKey: string
  forceHttps: boolean
  listens: string[]
}

export const REWRITE_PRESETS: { id: string; label: string; body: string }[] = [
  { id: 'none', label: '关闭', body: '' },
  {
    id: 'laravel',
    label: 'Laravel',
    body: 'location / {\n  try_files $uri $uri/ /index.php?$query_string;\n}\n',
  },
  {
    id: 'thinkphp',
    label: 'ThinkPHP',
    body: 'location / {\n  if (!-e $request_filename) {\n    rewrite ^(.*)$ /index.php?s=$1 last;\n  }\n}\n',
  },
  {
    id: 'wordpress',
    label: 'WordPress',
    body: 'location / {\n  try_files $uri $uri/ /index.php?$args;\n}\n',
  },
  {
    id: 'nuxt',
    label: '前端 history',
    body: 'location / {\n  try_files $uri $uri/ /index.html;\n}\n',
  },
]

export function confPathOf(site: RemoteSite) {
  return site.conf || `/www/server/panel/vhost/nginx/${site.name}.conf`
}

export function rewritePathOf(site: RemoteSite) {
  if (site.conf?.includes('/www/server/panel/')) return `/www/server/panel/vhost/rewrite/${site.name}.conf`
  return `/etc/nginx/rewrite-${site.name}.conf`
}

export function readSiteFilesCommand(site: RemoteSite) {
  const conf = confPathOf(site)
  const rewrite = rewritePathOf(site)
  return [
    `echo XB_CONF_PATH=${shQuote(conf)}`,
    'echo XB_CONF_BEGIN',
    `cat ${shQuote(conf)} 2>/dev/null`,
    'echo XB_CONF_END',
    `echo XB_RW_PATH=${shQuote(rewrite)}`,
    'echo XB_RW_BEGIN',
    `cat ${shQuote(rewrite)} 2>/dev/null`,
    'echo XB_RW_END',
  ].join('; ')
}

export function parseSiteFiles(raw: string) {
  const confPath = raw.match(/XB_CONF_PATH=(.*)/)?.[1]?.replace(/^"|"$/g, '') || ''
  const rewritePath = raw.match(/XB_RW_PATH=(.*)/)?.[1]?.replace(/^"|"$/g, '') || ''
  const conf = sliceBlock(raw, 'XB_CONF_BEGIN', 'XB_CONF_END')
  const rewrite = sliceBlock(raw, 'XB_RW_BEGIN', 'XB_RW_END')
  return { confPath, rewritePath, conf, rewrite, info: parseServerConf(conf) }
}

function sliceBlock(raw: string, begin: string, end: string) {
  const a = raw.indexOf(begin)
  const b = raw.indexOf(end)
  if (a < 0 || b <= a) return ''
  return raw.slice(a + begin.length, b).replace(/^\n/, '')
}

export function parseServerConf(conf: string): SiteConfInfo {
  const names =
    conf
      .match(/server_name\s+([^;]+);/)?.[1]
      .trim()
      .split(/\s+/)
      .filter((n) => n && n !== '_') || []
  const root = conf.match(/^\s*root\s+([^;]+);/m)?.[1]?.trim() || ''
  const index = conf.match(/^\s*index\s+([^;]+);/m)?.[1]?.trim() || 'index.html index.php'
  const phpVersion = conf.match(/enable-php-(\d+)/)?.[1] || '00'
  const sslCert = conf.match(/ssl_certificate\s+([^;]+);/)?.[1]?.trim() || ''
  const sslKey = conf.match(/ssl_certificate_key\s+([^;]+);/)?.[1]?.trim() || ''
  const forceHttps = /return\s+301\s+https:\/\//.test(conf) || /\$scheme\s+!=\s+"https"/.test(conf)
  const listens = [...conf.matchAll(/listen\s+([^;]+);/g)].map((m) => m[1].trim())
  return { path: '', raw: conf, names, root, index, phpVersion, sslCert, sslKey, forceHttps, listens }
}

export function setDirective(conf: string, name: string, value: string) {
  const re = new RegExp(`^(\\s*)${name}\\s+[^;]+;`, 'm')
  if (re.test(conf)) return conf.replace(re, `$1${name} ${value};`)
  return conf.replace(/server\s*\{/, `server {\n  ${name} ${value};`)
}

export function removeDirective(conf: string, name: string) {
  return conf.replace(new RegExp(`^\\s*${name}\\s+[^;]+;\\s*`, 'gm'), '')
}

export type ProxyRule = { path: string; target: string }

export function extraListenPorts(listens: string[]) {
  return [
    ...new Set(
      listens
        .map((l) => l.match(/(?:^|:)(\d+)\b/)?.[1] || '')
        .filter((p) => p && p !== '80' && p !== '443'),
    ),
  ]
}

export function parseProxyRules(conf: string): ProxyRule[] {
  const rules: ProxyRule[] = []
  const re = /location\s+([^\s{]+)\s*\{([\s\S]*?)\}/g
  let m: RegExpExecArray | null
  while ((m = re.exec(conf))) {
    const pass = m[2].match(/proxy_pass\s+([^;]+);/)?.[1]?.trim()
    if (pass) rules.push({ path: m[1].trim(), target: pass.replace(/\/$/, '') })
  }
  return rules
}

export function applyProxyRules(conf: string, rules: ProxyRule[]) {
  let next = conf.replace(/\n?\s*location\s+[^\s{]+\s*\{[\s\S]*?proxy_pass\s+[^;]+;[\s\S]*?\}\s*/g, '\n')
  const blocks = rules
    .filter((r) => r.path.trim() && r.target.trim())
    .map((r) => {
      const path = r.path.trim().startsWith('/') ? r.path.trim() : `/${r.path.trim()}`
      const target = r.target.trim()
      return `  location ${path} {\n    proxy_pass ${target};\n    proxy_set_header Host $host;\n    proxy_set_header X-Real-IP $remote_addr;\n    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n    proxy_set_header X-Forwarded-Proto $scheme;\n  }`
    })
    .join('\n')
  if (!blocks) return next
  if (/\n}\s*$/.test(next)) return next.replace(/\n}\s*$/, `\n${blocks}\n}\n`)
  return `${next.trim()}\n${blocks}\n`
}

export function applySiteEdits(
  conf: string,
  patch: {
    names?: string[]
    root?: string
    index?: string
    phpVersion?: string
    forceHttps?: boolean
    sslCert?: string
    sslKey?: string
    extraPorts?: string[]
    includeRewrite?: string
    proxies?: ProxyRule[]
  },
) {
  let next = conf
  if (patch.names) next = setDirective(next, 'server_name', patch.names.join(' ') || '_')
  if (patch.root) next = setDirective(next, 'root', patch.root)
  if (patch.index) next = setDirective(next, 'index', patch.index)
  if (patch.phpVersion) {
    next = next.replace(/^\s*include\s+enable-php-\d+\.conf;\s*$/gm, '')
    if (patch.phpVersion !== '00' && !next.includes(`enable-php-${patch.phpVersion}.conf`)) {
      const line = `  include enable-php-${patch.phpVersion}.conf;`
      next = /root\s+/.test(next)
        ? next.replace(/root\s+[^;]+;/, (m) => `${m}\n${line}`)
        : next.replace(/server\s*\{/, `server {\n${line}`)
    }
  }
  if (patch.extraPorts) {
    next = next.replace(/^\s*listen\s+(?!80\b)(?!\[::\]:80)(?!443\b)(?!\[::\]:443)[^;]+;\s*$/gm, '')
    for (const port of patch.extraPorts) {
      if (!new RegExp(`listen\\s+${port}\\b`).test(next)) {
        next = next.replace(/listen\s+80[^;]*;/, (m) => `${m}\n  listen ${port};`)
      }
    }
  }
  if (patch.includeRewrite && !next.includes(patch.includeRewrite)) {
    next = next.replace(/server\s*\{/, `server {\n  include ${patch.includeRewrite};`)
  }
  if (patch.proxies) next = applyProxyRules(next, patch.proxies)
  if (patch.sslCert && patch.sslKey) {
    if (!/listen\s+443/.test(next)) {
      next = next.replace(/listen\s+80([^;]*);/, 'listen 80$1;\n  listen 443 ssl http2;')
    }
    next = setDirective(next, 'ssl_certificate', patch.sslCert)
    next = setDirective(next, 'ssl_certificate_key', patch.sslKey)
  }
  if (patch.forceHttps === true && !/return\s+301\s+https:\/\//.test(next)) {
    next = next.replace(/server\s*\{/, 'server {\n  if ($scheme != "https") { return 301 https://$host$request_uri; }')
  }
  if (patch.forceHttps === false) {
    next = next.replace(/\s*if\s*\(\s*\$scheme\s*!=\s*"https"\s*\)\s*\{\s*return\s+301\s+https:\/\/\$host\$request_uri;\s*\}/, '')
    next = next.replace(/\s*return\s+301\s+https:\/\/\$host\$request_uri;/, '')
  }
  return next
}

function shQuote(value: string) {
  return `'${value.replace(/'/g, `'\\''`)}'`
}

export function writeSiteFilesCommand(confPath: string, conf: string, rewritePath: string, rewrite: string) {
  return [
    `C=${shQuote(confPath)}`,
    `R=${shQuote(rewritePath)}`,
    `cp "$C" "$C.bak.xb" 2>/dev/null || true`,
    `printf %s ${shQuote(conf)} > "$C"`,
    `mkdir -p "$(dirname "$R")"`,
    `printf %s ${shQuote(rewrite)} > "$R"`,
    'if nginx -t >/tmp/xb-nginx-t.err 2>&1; then nginx -s reload; echo OK; else mv "$C.bak.xb" "$C" 2>/dev/null; echo FAIL; cat /tmp/xb-nginx-t.err; exit 1; fi',
  ].join('\n')
}
