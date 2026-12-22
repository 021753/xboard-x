export type DockerKind = 'containers' | 'images' | 'volumes' | 'networks'

export interface DockerContainer {
  id: string
  name: string
  image: string
  status: string
  state: string
  ports: string
  created: string
  labels: Record<string, string>
  command: string
  size: string
  networks: string
  mounts: string
  runningFor: string
}

export interface DockerImage {
  id: string
  repository: string
  tag: string
  created: string
  size: string
  containers: string
}

export interface DockerVolume {
  name: string
  driver: string
  mountpoint: string
  labels: string
  scope: string
  created: string
}

export interface DockerNetwork {
  id: string
  name: string
  driver: string
  scope: string
  ipv6: string
  created: string
  containers: string
}

export interface DockerSnapshot {
  available: boolean
  version: string
  error?: string
  containers: DockerContainer[]
  images: DockerImage[]
  volumes: DockerVolume[]
  networks: DockerNetwork[]
}

export function shQuote(value: string) {
  return `'${value.replace(/'/g, `'\\''`)}'`
}

export function dockerSnapshotCommand() {
  return [
    'if ! command -v docker >/dev/null 2>&1; then echo XB_NO_DOCKER; exit 0; fi',
    'echo XB_OK',
    'docker version --format "{{.Server.Version}}" 2>/dev/null || echo unknown',
    'echo XB_C',
    "docker ps -a --format '{{json .}}' 2>/dev/null || true",
    'echo XB_I',
    "docker images --format '{{json .}}' 2>/dev/null || true",
    'echo XB_V',
    "docker volume ls --format '{{json .}}' 2>/dev/null || true",
    'echo XB_N',
    "docker network ls --format '{{json .}}' 2>/dev/null || true",
  ].join('; ')
}

export function dockerInspectCommand(id: string) {
  return `docker inspect --format '{{json .}}' ${shQuote(id)} 2>&1`
}

export function dockerLogsCommand(id: string) {
  return `docker logs --tail 200 ${shQuote(id)} 2>&1`
}

export function dockerActionCommand(action: 'start' | 'stop' | 'restart' | 'pause' | 'unpause' | 'kill' | 'rm', target: string) {
  const t = shQuote(target)
  const inspect =
    action === 'start' || action === 'restart' || action === 'unpause'
      ? `; sleep 1; docker inspect --format 'XB_STATE:{{.State.Status}}|{{.State.Running}}|{{.State.ExitCode}}|{{.State.Error}}' ${t} 2>/dev/null || true`
      : ''
  if (action === 'rm') return `docker rm -f ${t} 2>&1; printf '\\nXB_EC:%s\\n' $?`
  return `docker ${action} ${t} 2>&1; printf '\\nXB_EC:%s\\n' $?${inspect}`
}

export function parseDockerExec(out: string) {
  const text = out.replace(/\r/g, '')
  const exitCode = Number((text.match(/XB_EC:(-?\d+)/) || [])[1] ?? 'NaN')
  const stateLine = (text.match(/XB_STATE:([^\n]*)/) || [])[1] || ''
  const [status = '', runningRaw = '', containerExit = '', ...rest] = stateLine.split('|')
  const output = text
    .replace(/\n?XB_EC:.*$/m, '')
    .replace(/\n?XB_STATE:.*$/m, '')
    .replace(/^\(无输出，exit -?\d+\)$/m, '')
    .trim()
  return {
    exitCode: Number.isFinite(exitCode) ? exitCode : 0,
    output,
    status,
    running: runningRaw === 'true',
    containerExit,
    error: rest.join('|').trim(),
  }
}

export function dockerPullCommand(image: string) {
  return `docker pull ${shQuote(image)} 2>&1`
}

export function dockerPushCommand(image: string, remote?: string) {
  const src = shQuote(image)
  const dest = String(remote || '').trim()
  if (!dest) return `docker push ${src} 2>&1`
  const tag = shQuote(dest)
  return `docker tag ${src} ${tag} 2>&1 && docker push ${tag} 2>&1`
}

export function dockerPruneImagesCommand() {
  return 'docker image prune -f 2>&1'
}

export function dockerRestartDaemonCommand() {
  const script = [
    'if command -v systemctl >/dev/null 2>&1; then',
    '  if sudo -n systemctl restart docker >/tmp/xb-dock-fix.log 2>&1; then echo XB_OK; cat /tmp/xb-dock-fix.log; exit 0; fi',
    '  if systemctl restart docker >/tmp/xb-dock-fix.log 2>&1; then echo XB_OK; cat /tmp/xb-dock-fix.log; exit 0; fi',
    'fi',
    'if command -v service >/dev/null 2>&1; then',
    '  if sudo -n service docker restart >/tmp/xb-dock-fix.log 2>&1; then echo XB_OK; cat /tmp/xb-dock-fix.log; exit 0; fi',
    '  if service docker restart >/tmp/xb-dock-fix.log 2>&1; then echo XB_OK; cat /tmp/xb-dock-fix.log; exit 0; fi',
    'fi',
    'echo XB_FAIL',
    'echo 需要 sudo 权限才能重启 Docker。请在服务器执行: sudo systemctl restart docker',
  ].join('\n')
  return `sh -c ${shQuote(script)}`
}

export function dockerRmiCommand(id: string) {
  return `docker rmi ${shQuote(id)} 2>&1`
}

export function explainDockerError(raw: string) {
  const text = raw.replace(/^Error:\s*/, '').trim()
  if (/iptables|No chain\/target\/match|programming external connectivity/i.test(text)) {
    return {
      iptables: true,
      message:
        '端口映射失败：Docker 的 iptables 规则链丢失（常见于防火墙重启后）。可先「修复网络」重启 Docker 服务，再启动容器。',
      detail: text,
    }
  }
  return { iptables: false, message: text, detail: text }
}

export function dockerComposeFileCommand(id: string) {
  const script = [
    `ID=${shQuote(id)}`,
    `FILE=$(docker inspect --format '{{index .Config.Labels "com.docker.compose.project.config_files"}}' "$ID" 2>/dev/null | awk -F, '{print $1}')`,
    'if [ -n "$FILE" ] && [ -f "$FILE" ]; then echo "$FILE"; echo XB_FILE; cat -- "$FILE"; exit 0; fi',
    `WD=$(docker inspect --format '{{index .Config.Labels "com.docker.compose.project.working_dir"}}' "$ID" 2>/dev/null)`,
    'for f in docker-compose.yml docker-compose.yaml compose.yml compose.yaml; do',
    '  if [ -n "$WD" ] && [ -f "$WD/$f" ]; then echo "$WD/$f"; echo XB_FILE; cat -- "$WD/$f"; exit 0; fi',
    'done',
    'echo XB_NONE',
  ].join('; ')
  return `sh -c ${shQuote(script)}`
}

function jsonLines<T>(chunk: string): T[] {
  const rows: T[] = []
  for (const line of chunk.split('\n')) {
    const text = line.trim()
    if (!text.startsWith('{')) continue
    try {
      rows.push(JSON.parse(text) as T)
    } catch {
      /* skip */
    }
  }
  return rows
}

function pick(row: Record<string, unknown>, ...keys: string[]) {
  for (const key of keys) {
    const value = row[key]
    if (value != null && String(value) !== '') return String(value)
  }
  return ''
}

function parseLabels(raw: string) {
  const map: Record<string, string> = {}
  if (!raw) return map
  if (raw.trim().startsWith('{')) {
    try {
      const obj = JSON.parse(raw) as Record<string, string>
      return obj
    } catch {
      /* csv */
    }
  }
  for (const part of raw.split(',')) {
    const i = part.indexOf('=')
    if (i > 0) map[part.slice(0, i).trim()] = part.slice(i + 1).trim()
  }
  return map
}

export function parseDockerSnapshot(out: string): DockerSnapshot {
  const text = out.replace(/\r/g, '')
  if (text.includes('XB_NO_DOCKER')) {
    return { available: false, version: '', error: '服务器未安装 Docker', containers: [], images: [], volumes: [], networks: [] }
  }
  const parts = text.split(/^XB_[A-Z]+$/m)
  const markers = [...text.matchAll(/^XB_[A-Z]+$/gm)].map((m) => m[0])
  const map = new Map<string, string>()
  markers.forEach((mark, i) => {
    map.set(mark, parts[i + 1] || '')
  })
  const version = (map.get('XB_OK') || '').trim().split('\n')[0]?.trim() || ''
  const containers = jsonLines<Record<string, unknown>>(map.get('XB_C') || '').map((row) => {
    const labels = parseLabels(pick(row, 'Labels'))
    const name = pick(row, 'Names', 'Name').replace(/^\//, '').split(',')[0]
    return {
      id: pick(row, 'ID', 'Id'),
      name,
      image: pick(row, 'Image'),
      status: pick(row, 'Status'),
      state: pick(row, 'State') || (pick(row, 'Status').toLowerCase().includes('up') ? 'running' : 'exited'),
      ports: pick(row, 'Ports'),
      created: pick(row, 'CreatedAt', 'Created'),
      labels,
      command: pick(row, 'Command'),
      size: pick(row, 'Size'),
      networks: pick(row, 'Networks'),
      mounts: pick(row, 'Mounts'),
      runningFor: pick(row, 'RunningFor'),
    } satisfies DockerContainer
  })
  const images = jsonLines<Record<string, unknown>>(map.get('XB_I') || '').map((row) => ({
    id: pick(row, 'ID', 'Id'),
    repository: pick(row, 'Repository'),
    tag: pick(row, 'Tag'),
    created: pick(row, 'CreatedAt', 'CreatedSince'),
    size: pick(row, 'Size'),
    containers: pick(row, 'Containers'),
  }))
  const volumes = jsonLines<Record<string, unknown>>(map.get('XB_V') || '').map((row) => ({
    name: pick(row, 'Name'),
    driver: pick(row, 'Driver'),
    mountpoint: pick(row, 'Mountpoint'),
    labels: pick(row, 'Labels'),
    scope: pick(row, 'Scope'),
    created: pick(row, 'CreatedAt'),
  }))
  const networks = jsonLines<Record<string, unknown>>(map.get('XB_N') || '').map((row) => ({
    id: pick(row, 'ID', 'Id'),
    name: pick(row, 'Name'),
    driver: pick(row, 'Driver'),
    scope: pick(row, 'Scope'),
    ipv6: pick(row, 'IPv6', 'EnableIPv6'),
    created: pick(row, 'CreatedAt'),
    containers: pick(row, 'Containers'),
  }))
  return { available: true, version, containers, images, volumes, networks }
}

export function composeProject(item: DockerContainer) {
  return item.labels['com.docker.compose.project'] || item.labels['com.docker.compose.project.working_dir'] || ''
}

export function imageRef(item: DockerImage) {
  if (!item.repository || item.repository === '<none>') return item.id.slice(0, 12)
  return `${item.repository}:${item.tag || 'latest'}`
}

export function statusTone(state: string, status = '') {
  const s = `${state} ${status}`.toLowerCase()
  if (s.includes('pause')) return 'pause'
  if (s.includes('run') || s.includes('up') || s.includes('1/1')) return 'ok'
  if (s.includes('creat')) return 'warn'
  if (s.includes('restart') || s.includes('dead') || s.includes('exit')) return 'bad'
  return 'muted'
}

export function prettyInspect(raw: string) {
  const text = raw.trim()
  try {
    return JSON.stringify(JSON.parse(text), null, 2)
  } catch {
    return text
  }
}

export function inspectFields(raw: string): { label: string; value: string }[] {
  try {
    const data = JSON.parse(raw.trim()) as Record<string, unknown>
    const cfg = (data.Config || {}) as Record<string, unknown>
    const host = (data.HostConfig || {}) as Record<string, unknown>
    const net = (data.NetworkSettings || {}) as Record<string, unknown>
    const state = (data.State || {}) as Record<string, unknown>
    const mounts = Array.isArray(data.Mounts) ? (data.Mounts as { Source?: string; Destination?: string }[]) : []
    const env = Array.isArray(cfg.Env) ? (cfg.Env as string[]) : []
    const rows: { label: string; value: string }[] = [
      { label: 'Id', value: String(data.Id || data.ID || '') },
      { label: '内存', value: String(host.Memory || state.Memory || '-') },
      { label: '创建时间', value: String(data.Created || '') },
      { label: '启动时间', value: String(state.StartedAt || '') },
      { label: '镜像', value: String(cfg.Image || data.Image || '') },
      { label: 'CMD', value: JSON.stringify(cfg.Cmd || data.Command || '') },
      { label: '重启策略', value: JSON.stringify(host.RestartPolicy || '') },
      { label: 'EntryPoint', value: JSON.stringify(cfg.Entrypoint || '') },
      { label: '网络模式', value: String(host.NetworkMode || net.NetworkMode || '') },
      { label: 'Privileged', value: String(host.Privileged ?? '否') },
    ]
    if (net.Ports) rows.push({ label: '映射端口', value: JSON.stringify(net.Ports) })
    if (host.PortBindings) rows.push({ label: '端口绑定', value: JSON.stringify(host.PortBindings) })
    if (mounts.length) {
      rows.push({ label: '挂载', value: mounts.map((m) => `${m.Source || ''} -> ${m.Destination || ''}`).join('\n') })
    }
    if (env.length) rows.push({ label: '环境变量', value: env.join('\n') })
    return rows.filter((r) => r.value && r.value !== '""' && r.value !== '-' && r.value !== 'null')
  } catch {
    return [{ label: '原始数据', value: raw }]
  }
}
