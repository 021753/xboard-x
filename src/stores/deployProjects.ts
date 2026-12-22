import { defineStore } from 'pinia'
import { ref, watch } from 'vue'
import type { SiteKind } from '@/utils/remoteSites'

export type DeployStatus = 'idle' | 'running' | 'success' | 'fail'

export interface DeployProject {
  id: string
  profileId: string
  name: string
  kind: SiteKind
  gitUrl: string
  branch: string
  path: string
  domain: string
  port: string
  proxyTarget: string
  buildCmd: string
  startCmd: string
  remark: string
  autoDeploy: boolean
  lastStatus: DeployStatus
  lastAt: number
  lastLog: string
  lastPid: string
  lastRuntime: string
}

const KEY = 'xb-ssh-deploy-v1'

function uid() {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`
}

function load(): DeployProject[] {
  try {
    const raw = localStorage.getItem(KEY)
    return raw ? (JSON.parse(raw) as DeployProject[]) : []
  } catch {
    return []
  }
}

export function kindDefaults(kind: SiteKind) {
  switch (kind) {
    case 'php':
      return { buildCmd: 'composer install --no-interaction --prefer-dist || true', startCmd: '' }
    case 'java':
      return { buildCmd: 'mvn -q -DskipTests package', startCmd: 'JAVA=$(ls -d /www/server/java/jdk-*/bin/java 2>/dev/null | sort -V | tail -1); [ -x "$JAVA" ] || JAVA=/usr/bin/java; pkill -f "$NAME" || true; setsid nohup "$JAVA" -Xmx1024M -Xms256M -jar $(ls -t target/*.jar 2>/dev/null | head -1) > app.log 2>&1 &' }
    case 'node':
      return { buildCmd: 'npm install --omit=dev', startCmd: 'npx pm2 delete "$NAME" >/dev/null 2>&1 || true; npx pm2 start npm --name "$NAME" -- start' }
    case 'go':
      return { buildCmd: 'go build -o app .', startCmd: 'pkill -f "./app" || true; nohup ./app > app.log 2>&1 &' }
    case 'python':
      return { buildCmd: 'pip3 install -r requirements.txt -q || true', startCmd: 'pkill -f "$NAME" || true; nohup python3 app.py > app.log 2>&1 &' }
    case 'net':
      return { buildCmd: 'dotnet publish -c Release -o out', startCmd: 'pkill -f "$NAME" || true; nohup dotnet out/*.dll > app.log 2>&1 &' }
    case 'html':
      return { buildCmd: '', startCmd: '' }
    case 'proxy':
      return { buildCmd: '', startCmd: '(nginx -t && nginx -s reload) >/dev/null 2>&1 || true' }
    default:
      return { buildCmd: '', startCmd: '' }
  }
}

export const useDeployStore = defineStore('deployProjects', () => {
  const projects = ref<DeployProject[]>(load())

  let saveTimer: ReturnType<typeof setTimeout> | null = null
  watch(
    projects,
    () => {
      if (saveTimer) clearTimeout(saveTimer)
      saveTimer = setTimeout(() => {
        saveTimer = null
        try {
          localStorage.setItem(KEY, JSON.stringify(projects.value))
        } catch {
          /* ignore quota errors */
        }
      }, 300)
    },
    { deep: true },
  )

  function listByProfile(profileId: string) {
    return projects.value.filter((p) => p.profileId === profileId)
  }

  function add(partial: Partial<DeployProject> & { profileId: string; name: string; kind: SiteKind }) {
    const defs = kindDefaults(partial.kind)
    const item: DeployProject = {
      id: uid(),
      gitUrl: '',
      branch: 'main',
      path: `/www/wwwroot/${partial.name}`,
      domain: partial.kind === 'proxy' ? partial.name : '',
      port: partial.kind === 'java' || partial.kind === 'node' ? '8080' : '',
      proxyTarget: '',
      buildCmd: defs.buildCmd,
      startCmd: defs.startCmd,
      remark: '',
      autoDeploy: true,
      lastStatus: 'idle',
      lastAt: 0,
      lastLog: '',
      lastPid: '',
      lastRuntime: '',
      ...partial,
    }
    projects.value.push(item)
    return projects.value[projects.value.length - 1]!
  }

  function update(id: string, patch: Partial<DeployProject>) {
    const item = projects.value.find((p) => p.id === id)
    if (item) Object.assign(item, patch)
    return item
  }

  function remove(id: string) {
    projects.value = projects.value.filter((p) => p.id !== id)
  }

  return { projects, listByProfile, add, update, remove }
})
