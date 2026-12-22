import type { DeployProject } from '@/stores/deployProjects'

function shQuote(value: string) {
  return `'${value.replace(/'/g, `'\\''`)}'`
}

export function startDeployCommand(project: DeployProject) {
  const safeId = project.id.replace(/[^\w.-]/g, '_') || 'job'
  const log = `/tmp/xb-d-${safeId}.log`
  const flag = `/tmp/xb-d-${safeId}.status`
  const job = `/tmp/xb-d-${safeId}.job.sh`
  const name = project.name.replace(/[^\w.-]/g, '_') || 'app'
  const path = project.path.trim() || `/www/wwwroot/${name}`
  const branch = project.branch.trim() || 'main'
  const port = project.port.trim().replace(/[^\d]/g, '') || '8080'
  const steps: string[] = [
    `echo "== xboard deploy $(date '+%F %T') =="`,
    `echo "project=${name} kind=${project.kind}"`,
    `mkdir -p ${shQuote(path)}`,
    `cd ${shQuote(path)}`,
  ]
  if (project.kind !== 'proxy' && project.gitUrl.trim()) {
    steps.push(
      `if [ -d .git ]; then git fetch --all --prune; git checkout ${shQuote(branch)}; git pull --ff-only origin ${shQuote(branch)}; else git clone --branch ${shQuote(branch)} ${shQuote(project.gitUrl.trim())} .; fi`,
    )
  }
  if (project.buildCmd.trim()) {
    steps.push(`echo "== build =="`, project.buildCmd.trim())
  }
  if (project.kind === 'proxy' && project.domain && project.proxyTarget) {
    const conf = [
      'server {',
      '  listen 80;',
      `  server_name ${project.domain};`,
      '  location / {',
      `    proxy_pass ${project.proxyTarget.replace(/\/?$/, '/')};`,
      '    proxy_set_header Host $host;',
      '    proxy_set_header X-Real-IP $remote_addr;',
      '    proxy_http_version 1.1;',
      '    proxy_set_header Upgrade $http_upgrade;',
      '    proxy_set_header Connection "upgrade";',
      '  }',
      '}',
    ].join('\n')
    steps.push(
      `if [ -d /www/server/panel/vhost/nginx ]; then C=/www/server/panel/vhost/nginx/${name}.conf; else mkdir -p /etc/nginx/conf.d; C=/etc/nginx/conf.d/${name}.conf; fi`,
      `printf %s ${shQuote(conf)} > "$C"`,
      `(nginx -t && nginx -s reload) && echo nginx reloaded`,
    )
  }
  if (project.startCmd.trim()) {
    steps.push(`echo "== start =="`, `export NAME=${shQuote(name)} PORT=${shQuote(port)}`, project.startCmd.trim())
  }
  steps.push(`echo "== done $(date '+%F %T') =="`, `echo ok > ${flag}`)
  const body = [`set -e`, `trap 'echo fail > ${flag}; exit 1' ERR`, ...steps].join('\n')
  return [
    `rm -f ${flag}`,
    `echo running > ${flag}`,
    `printf %s ${shQuote(body)} > ${job}`,
    `echo "== $(date '+%F %T') start ==" > ${log}`,
    `setsid nohup bash ${job} >> ${log} 2>&1 < /dev/null &`,
    `echo $!`,
  ].join('; ')
}

export function deployStatusCommand(id: string) {
  const safeId = id.replace(/[^\w.-]/g, '_') || 'job'
  const log = `/tmp/xb-d-${safeId}.log`
  const flag = `/tmp/xb-d-${safeId}.status`
  return `echo XB_STATUS=$(cat ${flag} 2>/dev/null || echo idle); echo XB_LOG_BEGIN; tail -n 160 ${log} 2>/dev/null; echo XB_LOG_END`
}

export function probeProjectCommand(project: DeployProject) {
  const name = project.name.replace(/[^\w.-]/g, '_') || 'app'
  const port = project.port.trim().replace(/[^\d]/g, '')
  const parts = [
    `PID=$(pgrep -af ${shQuote(name)} | grep -v pgrep | awk '{print $1}' | head -1)`,
    `echo XB_PID=$PID`,
  ]
  if (port) parts.push(`echo XB_PORT_OPEN=$(ss -lnt 2>/dev/null | grep -c ":${port} " || netstat -lnt 2>/dev/null | grep -c ":${port} ")`)
  if (project.kind === 'node') parts.push(`echo XB_NODE=$(node -v 2>/dev/null)`)
  if (project.kind === 'php') parts.push(`echo XB_PHP=$(php -v 2>/dev/null | head -1)`)
  return parts.join('; ')
}

export function parseDeployStatus(raw: string) {
  const status = (raw.match(/XB_STATUS=(\w+)/)?.[1] || 'idle') as 'idle' | 'running' | 'ok' | 'fail'
  const begin = raw.indexOf('XB_LOG_BEGIN')
  const end = raw.indexOf('XB_LOG_END')
  const log =
    begin >= 0 && end > begin ? raw.slice(begin + 'XB_LOG_BEGIN'.length, end).trim() : raw.trim()
  const mapped = status === 'ok' ? 'success' : status === 'fail' ? 'fail' : status === 'running' ? 'running' : 'idle'
  return { status: mapped as 'idle' | 'running' | 'success' | 'fail', log }
}

export function parseProbe(raw: string) {
  return {
    pid: raw.match(/XB_PID=(\S+)/)?.[1] || '',
    node: raw.match(/XB_NODE=(\S+)/)?.[1] || '',
    php: raw.match(/XB_PHP=(.+)/)?.[1]?.trim() || '',
    portOpen: /XB_PORT_OPEN=([1-9]\d*)/.test(raw),
  }
}
