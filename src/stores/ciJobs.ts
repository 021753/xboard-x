import { defineStore } from 'pinia'
import { ref, watch } from 'vue'

export type CiKind = 'java' | 'vue' | 'node' | 'go' | 'custom'
export type CiStatus = 'idle' | 'running' | 'success' | 'fail'

export interface CiJob {
  id: string
  profileId: string
  siteKey?: string
  name: string
  gitUrl: string
  branch: string
  gitUser: string
  gitToken: string
  kind: CiKind
  buildCmd: string
  artifact: string
  remotePath: string
  port: string
  deployScript: string
  healthCheckUrl?: string
  rollbackScript?: string
  autoDeploy: boolean
  webhook: boolean
  webhookUrl?: string
  feishuUrl?: string
  lastStatus: CiStatus
  lastAt: number
  lastLog: string
}

export function ciKindFromSiteKind(siteKind?: string): CiKind {
  if (siteKind === 'java') return 'java'
  if (siteKind === 'node') return 'node'
  if (siteKind === 'go') return 'go'
  if (siteKind === 'html' || siteKind === 'php') return 'vue'
  return 'custom'
}

export function normalizeRemoteDir(path?: string): string {
  const raw = (path || '').trim().replace(/\/+$/, '')
  if (!raw) return ''
  if (/\.jar$/i.test(raw) && raw.includes('/')) {
    return raw.replace(/\/[^/]+$/, '')
  }
  return raw
}

const KEY = 'xb-ci-jobs-v1'

function uid() {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`
}

function load(): CiJob[] {
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) || '[]') as CiJob[]
    return Array.isArray(raw) ? raw.map((job) => ({ ...job, webhook: job.webhook === true })) : []
  } catch {
    return []
  }
}

export function ciKindDefaults(kind: CiKind) {
  if (kind === 'java') {
    return {
      buildCmd: 'mvn -B -DskipTests package',
      artifact: 'target/*.jar',
      port: '8080',
      deployScript: [
        'DIR={{path}}',
        'PORT={{port}}',
        'mkdir -p "$DIR"',
        'cd "$DIR"',
        'NEW=$(ls -t *.jar 2>/dev/null | head -1)',
        'for j in *.jar; do [ -f "$j" ] || continue; [ "$j" = "$NEW" ] && continue; mv "$j" "$j.bak"; done',
        'ls -t *.jar.bak 2>/dev/null | tail -n +4 | while read -r f; do rm -f "$f"; done',
        '[ -n "$NEW" ] || { echo "no jar"; exit 1; }',
        '[ -f /etc/profile ] && . /etc/profile >/dev/null 2>&1 || true',
        'JAVA=$(ls -d /www/server/java/jdk-*/bin/java 2>/dev/null | sort -V | tail -1)',
        '[ -x "$JAVA" ] || JAVA=$(command -v java 2>/dev/null || echo /usr/bin/java)',
        '[ -x "$JAVA" ] || { echo "no java found"; exit 1; }',
        'stop_old() {',
        '  PIDS=$(ps -eo pid=,args= | grep -F "$NEW" | grep -i java | grep -v grep | awk \'{print $1}\')',
        '  if [ -n "$PORT" ]; then',
        '    PP=$(ss -lntp 2>/dev/null | awk -v p=":$PORT" \'$4 ~ p"$" {print $0}\' | grep -oE "pid=[0-9]+" | cut -d= -f2)',
        '    [ -n "$PP" ] || PP=$(lsof -ti :"$PORT" 2>/dev/null || true)',
        '    PIDS="$PIDS $PP"',
        '  fi',
        '  for P in $PIDS; do [ -n "$P" ] && [ "$P" != "$$" ] && [ "$P" != "$PPID" ] && kill "$P" 2>/dev/null || true; done',
        '  for _ in 1 2 3 4 5; do',
        '    ALIVE=""',
        '    for P in $PIDS; do [ -n "$P" ] && [ "$P" != "$$" ] && [ "$P" != "$PPID" ] && kill -0 "$P" 2>/dev/null && ALIVE=1; done',
        '    [ -z "$ALIVE" ] && break',
        '    sleep 1',
        '  done',
        '  for P in $PIDS; do [ -n "$P" ] && [ "$P" != "$$" ] && [ "$P" != "$PPID" ] && kill -0 "$P" 2>/dev/null && kill -9 "$P" 2>/dev/null || true; done',
        '  if [ -n "$PORT" ]; then fuser -k -9 "${PORT}/tcp" >/dev/null 2>&1 || true; fi',
        '  sleep 1',
        '}',
        'stop_old',
        'u=www; id "$u" >/dev/null 2>&1 || u=root',
        'touch "$DIR/app.log"',
        'chown "$u":"$u" "$DIR/$NEW" "$DIR/app.log" 2>/dev/null || true',
        'chmod a+r "$DIR/$NEW" 2>/dev/null || true',
        'cat > "$DIR/.xb-java.sh" << EOF',
        '#!/bin/bash',
        'cd "$DIR"',
        'exec "$JAVA" -Xmx1024M -Xms256M -jar "$DIR/$NEW"',
        'EOF',
        'chmod 755 "$DIR/.xb-java.sh"',
        'chown "$u":"$u" "$DIR/.xb-java.sh" 2>/dev/null || true',
        'su -s /bin/bash "$u" -c "setsid nohup \\"$DIR/.xb-java.sh\\" >> \\"$DIR/app.log\\" 2>&1 < /dev/null &"',
        'echo started',
      ].join('\n'),
    }
  }
  if (kind === 'vue') {
    return {
      buildCmd: 'npm install && npm run build',
      artifact: 'dist',
      port: '',
      deployScript: [
        'DIR={{path}}',
        'NAME={{artifactName}}',
        'mkdir -p "$DIR"',
        'if [ -d "$DIR/$NAME" ]; then cp -a "$DIR/$NAME"/. "$DIR"/ && rm -rf "$DIR/$NAME"; fi',
        'chown -R www:www "$DIR" 2>/dev/null || true',
        'echo deployed',
      ].join('\n'),
    }
  }
  if (kind === 'node') {
    return {
      buildCmd: 'npm install && npm run build --if-present',
      artifact: '',
      port: '3000',
      deployScript: [
        'DIR={{path}}',
        'NAME={{name}}',
        'mkdir -p "$DIR"',
        'cd "$DIR"',
        'if [ -f package.json ]; then npm install --omit=dev; fi',
        'npx pm2 delete "$NAME" >/dev/null 2>&1 || true',
        'npx pm2 start npm --name "$NAME" -- start',
        'echo started',
      ].join('\n'),
    }
  }
  if (kind === 'go') {
    return {
      buildCmd: 'go build -o app .',
      artifact: 'app',
      port: '8080',
      deployScript: [
        'DIR={{path}}',
        'mkdir -p "$DIR"',
        'cd "$DIR"',
        'chmod +x app',
        'pkill -f "$DIR/app" || true',
        'setsid nohup "$DIR/app" > app.log 2>&1 < /dev/null &',
        'echo started',
      ].join('\n'),
    }
  }
  return { buildCmd: '', artifact: '', port: '', deployScript: 'echo deployed' }
}

export const useCiStore = defineStore('ciJobs', () => {
  const jobs = ref<CiJob[]>(load())
  let saveTimer: ReturnType<typeof setTimeout> | null = null
  watch(
    jobs,
    () => {
      if (saveTimer) clearTimeout(saveTimer)
      saveTimer = setTimeout(() => {
        saveTimer = null
        try {
          localStorage.setItem(KEY, JSON.stringify(jobs.value))
        } catch {
          /* ignore quota exceeded */
        }
      }, 400)
    },
    { deep: true },
  )

  function listByProfile(profileId: string) {
    return jobs.value.filter((job) => job.profileId === profileId)
  }

  function findForSite(profileId: string, siteKind: string, siteName: string, remotePath?: string) {
    const key = `${siteKind}:${siteName}`
    const byKey = jobs.value.find((job) => job.profileId === profileId && job.siteKey === key)
    if (byKey) return byKey
    const normPath = normalizeRemoteDir(remotePath)
    return jobs.value.find(
      (job) =>
        job.profileId === profileId &&
        (job.name === siteName || (normPath && normalizeRemoteDir(job.remotePath) === normPath)),
    )
  }

  function add(partial: Partial<CiJob> & { profileId: string; name: string; kind: CiKind }) {
    const defs = ciKindDefaults(partial.kind)
    const item: CiJob = {
      id: uid(),
      gitUrl: '',
      branch: 'main',
      gitUser: '',
      gitToken: '',
      buildCmd: defs.buildCmd,
      artifact: defs.artifact,
      remotePath: `/www/wwwroot/${partial.name}`,
      port: defs.port,
      deployScript: defs.deployScript,
      autoDeploy: true,
      webhook: false,
      lastStatus: 'idle',
      lastAt: 0,
      lastLog: '',
      ...partial,
    }
    jobs.value.push(item)
    return jobs.value[jobs.value.length - 1]!
  }

  function update(id: string, patch: Partial<CiJob>) {
    const item = jobs.value.find((job) => job.id === id)
    if (item) Object.assign(item, patch)
    return item
  }

  function remove(id: string) {
    jobs.value = jobs.value.filter((job) => job.id !== id)
  }

  return { jobs, listByProfile, findForSite, add, update, remove }
})
