<script setup lang="ts">
defineOptions({ name: 'SoftwareView' })

import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import {
  CheckmarkCircleOutline,
  ChevronForwardOutline,
  LayersOutline,
  CloudDownloadOutline,
  DocumentTextOutline,
  FolderOpenOutline,
  GlobeOutline,
  PlayOutline,
  RefreshOutline,
  SaveOutline,
  SearchOutline,
  SettingsOutline,
  StopOutline,
  TerminalOutline,
  TrashOutline,
} from '@vicons/ionicons5'
import {
  NButton,
  NCheckbox,
  NDrawer,
  NDrawerContent,
  NEmpty,
  NIcon,
  NInput,
  NModal,
  NPopconfirm,
  NProgress,
  NSpin,
  NSwitch,
  NTag,
  NTooltip,
  useMessage,
} from 'naive-ui'
import { open as openExternal } from '@tauri-apps/plugin-shell'
import type { UnlistenFn } from '@tauri-apps/api/event'
import WorkspaceLayout from '@/components/WorkspaceLayout.vue'
import {
  api,
  type SoftInstallProgress,
  type SoftModuleInfo,
  type SoftVersionInfo,
} from '@/api'

import apacheSvg from '@/assets/soft-icons/apache.svg?raw'
import nginxSvg from '@/assets/soft-icons/nginx.svg?raw'
import caddySvg from '@/assets/soft-icons/caddy.svg?raw'
import frankenphpSvg from '@/assets/soft-icons/frankenphp.svg?raw'
import httpSvg from '@/assets/soft-icons/http.svg?raw'
import tomcatSvg from '@/assets/soft-icons/tomcat.svg?raw'
import mysqlSvg from '@/assets/soft-icons/mysql.svg?raw'
import mariadbSvg from '@/assets/soft-icons/mariadb.svg?raw'
import redisSvg from '@/assets/soft-icons/redis.svg?raw'
import postgresqlSvg from '@/assets/soft-icons/postgresql.svg?raw'
import mongodbSvg from '@/assets/soft-icons/mongodb.svg?raw'
import neo4jSvg from '@/assets/soft-icons/neo4j.svg?raw'
import qdrantSvg from '@/assets/soft-icons/qdrant.svg?raw'
import memcachedSvg from '@/assets/soft-icons/memcached.svg?raw'
import rabbitmqSvg from '@/assets/soft-icons/rabbitmq.svg?raw'
import nodeSvg from '@/assets/soft-icons/node.svg?raw'
import javaSvg from '@/assets/soft-icons/java.svg?raw'
import golangSvg from '@/assets/soft-icons/golang.svg?raw'
import pythonSvg from '@/assets/soft-icons/python.svg?raw'
import phpSvg from '@/assets/soft-icons/php.svg?raw'
import bunSvg from '@/assets/soft-icons/bun.svg?raw'
import denoSvg from '@/assets/soft-icons/deno.svg?raw'
import dotnetSvg from '@/assets/soft-icons/dotnet.svg?raw'
import gradleSvg from '@/assets/soft-icons/gradle.svg?raw'
import erlangSvg from '@/assets/soft-icons/erlang.svg?raw'
import flutterSvg from '@/assets/soft-icons/flutter.svg?raw'
import perlSvg from '@/assets/soft-icons/perl.svg?raw'
import rubySvg from '@/assets/soft-icons/ruby.svg?raw'
import rustSvg from '@/assets/soft-icons/rust.svg?raw'
import gitSvg from '@/assets/soft-icons/git.svg?raw'
import zigSvg from '@/assets/soft-icons/zig.svg?raw'
import minioSvg from '@/assets/soft-icons/minio.svg?raw'
import rustfsSvg from '@/assets/soft-icons/rustfs.svg?raw'
import antigravitySvg from '@/assets/soft-icons/antigravity.svg?raw'
import claudeCodeSvg from '@/assets/soft-icons/claude-code.svg?raw'
import codexSvg from '@/assets/soft-icons/codex.svg?raw'
import copilotSvg from '@/assets/soft-icons/copilot.svg?raw'
import kimiSvg from '@/assets/soft-icons/kimi.svg?raw'
import opencodeSvg from '@/assets/soft-icons/opencode.svg?raw'

const message = useMessage()

const CATEGORIES: Array<{ key: string; label: string }> = [
  { key: 'all', label: '全部' },
  { key: 'web', label: 'Web 服务器' },
  { key: 'database', label: '数据库服务器' },
  { key: 'cache_mq', label: '缓存 & 消息队列' },
  { key: 'runtime', label: '语言 & 运行时' },
  { key: 'ai_coding', label: 'AI 编码' },
  { key: 'storage', label: '对象存储' },
]

const ICON_META: Record<string, { svg: string; bg: string; fg: string }> = {
  apache: { svg: apacheSvg, bg: 'rgba(210, 33, 40, 0.12)', fg: '#d22128' },
  nginx: { svg: nginxSvg, bg: 'rgba(0, 150, 57, 0.12)', fg: '#009639' },
  caddy: { svg: caddySvg, bg: 'rgba(34, 158, 217, 0.12)', fg: '#1f88c9' },
  frankenphp: { svg: frankenphpSvg, bg: 'rgba(79, 70, 229, 0.12)', fg: '#4f46e5' },
  'http-serve': { svg: httpSvg, bg: 'rgba(14, 165, 233, 0.12)', fg: '#0284c7' },
  tomcat: { svg: tomcatSvg, bg: 'rgba(217, 119, 6, 0.12)', fg: '#d97706' },
  mysql: { svg: mysqlSvg, bg: 'rgba(0, 117, 143, 0.12)', fg: '#00758f' },
  mariadb: { svg: mariadbSvg, bg: 'rgba(79, 70, 229, 0.12)', fg: '#4f46e5' },
  postgresql: { svg: postgresqlSvg, bg: 'rgba(51, 103, 145, 0.14)', fg: '#336791' },
  mongodb: { svg: mongodbSvg, bg: 'rgba(16, 170, 80, 0.12)', fg: '#10aa50' },
  neo4j: { svg: neo4jSvg, bg: 'rgba(1, 139, 255, 0.12)', fg: '#018bff' },
  qdrant: { svg: qdrantSvg, bg: 'rgba(220, 36, 76, 0.12)', fg: '#dc244c' },
  redis: { svg: redisSvg, bg: 'rgba(220, 56, 45, 0.12)', fg: '#dc382d' },
  memcached: { svg: memcachedSvg, bg: 'rgba(14, 116, 144, 0.13)', fg: '#0e7490' },
  rabbitmq: { svg: rabbitmqSvg, bg: 'rgba(255, 102, 0, 0.12)', fg: '#ff6600' },
  node: { svg: nodeSvg, bg: 'rgba(51, 153, 51, 0.12)', fg: '#339933' },
  java: { svg: javaSvg, bg: 'rgba(234, 88, 12, 0.12)', fg: '#ea580c' },
  golang: { svg: golangSvg, bg: 'rgba(0, 173, 216, 0.12)', fg: '#00add8' },
  python: { svg: pythonSvg, bg: 'rgba(55, 118, 171, 0.13)', fg: '#3776ab' },
  php: { svg: phpSvg, bg: 'rgba(119, 123, 180, 0.14)', fg: '#777bb4' },
  bun: { svg: bunSvg, bg: 'rgba(236, 72, 153, 0.12)', fg: '#ec4899' },
  deno: { svg: denoSvg, bg: 'rgba(100, 116, 139, 0.14)', fg: '#64748b' },
  dotnet: { svg: dotnetSvg, bg: 'rgba(81, 43, 212, 0.13)', fg: '#512bd4' },
  gradle: { svg: gradleSvg, bg: 'rgba(2, 48, 58, 0.12)', fg: '#0284c7' },
  erlang: { svg: erlangSvg, bg: 'rgba(169, 5, 51, 0.12)', fg: '#a90533' },
  flutter: { svg: flutterSvg, bg: 'rgba(2, 125, 253, 0.12)', fg: '#027dfd' },
  perl: { svg: perlSvg, bg: 'rgba(57, 69, 126, 0.13)', fg: '#39457e' },
  ruby: { svg: rubySvg, bg: 'rgba(204, 52, 45, 0.12)', fg: '#cc342d' },
  rust: { svg: rustSvg, bg: 'rgba(222, 165, 132, 0.18)', fg: '#c2410c' },
  git: { svg: gitSvg, bg: 'rgba(240, 80, 50, 0.12)', fg: '#f05032' },
  zig: { svg: zigSvg, bg: 'rgba(247, 164, 29, 0.14)', fg: '#d97706' },
  minio: { svg: minioSvg, bg: 'rgba(199, 44, 72, 0.12)', fg: '#c72c48' },
  rustfs: { svg: rustfsSvg, bg: 'rgba(234, 88, 12, 0.12)', fg: '#ea580c' },
  antigravity: { svg: antigravitySvg, bg: 'rgba(37, 99, 235, 0.12)', fg: '#2563eb' },
  'claude-code': { svg: claudeCodeSvg, bg: 'rgba(217, 119, 6, 0.13)', fg: '#d97706' },
  codex: { svg: codexSvg, bg: 'rgba(16, 163, 127, 0.13)', fg: '#10a37f' },
  'copilot-cli': { svg: copilotSvg, bg: 'rgba(99, 102, 241, 0.13)', fg: '#6366f1' },
  kimi: { svg: kimiSvg, bg: 'rgba(14, 165, 233, 0.13)', fg: '#0284c7' },
  opencode: { svg: opencodeSvg, bg: 'rgba(100, 116, 139, 0.14)', fg: '#475569' },
}

const CACHE_KEY = 'xb-soft-modules-v1'
function readCachedModules(): SoftModuleInfo[] {
  try {
    const raw = localStorage.getItem(CACHE_KEY)
    if (raw) {
      const parsed = JSON.parse(raw)
      if (Array.isArray(parsed)) return parsed
    }
  } catch {
    /* ignore */
  }
  return []
}

const modules = ref<SoftModuleInfo[]>(readCachedModules())
const loading = ref(false)
const category = ref('all')
const status = ref('all')
const keyword = ref('')

const drawerOpen = ref(false)
const selectedId = ref('')
const activeTab = ref<'service' | 'versions' | 'config' | 'logs'>('versions')
const busyMap = ref<Record<string, boolean>>({})
const progressMap = ref<Record<string, SoftInstallProgress>>({})

const configText = ref('')
const configLoading = ref(false)
const configSaving = ref(false)

const selectedLogName = ref('')
const logText = ref('')
const logLoading = ref(false)

const authUser = ref('')
const authPass = ref('')
const authSaving = ref(false)

let unlistenProgress: UnlistenFn | null = null

const statusOptions = computed(() => [
  { key: 'all', label: '全部', count: modules.value.length },
  { key: 'installed', label: '已安装', count: modules.value.filter(isModInstalled).length },
  { key: 'running', label: '运行中', count: modules.value.filter(m => m.running).length },
])

const filteredModules = computed(() => {
  const q = keyword.value.trim().toLowerCase()
  return modules.value.filter((m) => {
    if (status.value === 'installed' && !isModInstalled(m)) return false
    if (status.value === 'running' && !m.running) return false
    if (category.value !== 'all' && m.category !== category.value) return false
    return !q || m.name.toLowerCase().includes(q) || m.description.toLowerCase().includes(q)
  })
})

function resetFilters() {
  keyword.value = ''
  category.value = 'all'
  status.value = 'all'
}

function versionLabel(mod: SoftModuleInfo) {
  const running = runningVersionsOf(mod)
  if (running.length > 1) return running.length + ' 个版本'
  const version = mod.running
    ? mod.running_version || running[0]?.version
    : isModInstalled(mod) ? mod.active_version : mod.versions[0]?.version
  if (!version) return ''
  const label = version.replace(/^system:/, '')
  return label === 'system' || !label ? '系统版本' : label.replace(/^(?=\d)/, 'v')
}

const current = computed(() => modules.value.find((m) => m.id === selectedId.value) || null)
const installedVersions = computed(() => current.value?.versions.filter((v) => v.installed) ?? [])
const selectedConfigVersion = ref('')
const selectedLogVersion = ref('')

const selectedConfigVerObj = computed(() => {
  const list = installedVersions.value
  return list.find((v) => v.version === selectedConfigVersion.value) || list[0] || null
})

function runningVersionsOf(mod: SoftModuleInfo) {
  return mod.versions.filter((v) => v.running)
}

function runningPortsLabel(mod: SoftModuleInfo) {
  const running = runningVersionsOf(mod)
  const ports = running.map((v) => v.port).filter((p): p is number => typeof p === 'number' && p > 0)
  if (ports.length > 0) return ports.map((p) => `:${p}`).join(' · ')
  return mod.default_port ? `:${mod.default_port}` : ''
}

const drawerTabs = computed(() => {
  const mod = current.value
  if (!mod) return []
  const list: Array<{ key: 'service' | 'versions' | 'config' | 'logs'; label: string }> = [
    { key: 'service', label: mod.is_service ? '服务' : '已安装' },
    { key: 'versions', label: '版本管理' },
  ]
  if (mod.has_config) list.push({ key: 'config', label: '配置文件' })
  if (mod.is_service && mod.log_files.length > 0) list.push({ key: 'logs', label: '日志' })
  return list
})

function iconOf(id: string) {
  return ICON_META[id] || { svg: '', bg: 'var(--xb-primary-soft)', fg: 'var(--xb-primary)' }
}

function isModInstalled(mod: SoftModuleInfo) {
  return mod.versions.some((v) => v.installed)
}

function activeProgressOf(mod: SoftModuleInfo): SoftInstallProgress | null {
  for (const v of mod.versions) {
    const p = progressMap.value[progressKey(mod.id, v.version)]
    if (p && !p.done) return p
  }
  return null
}

function progressKey(softId: string, version: string) {
  return `${softId}@${version}`
}

function isBusy(key: string) {
  return !!busyMap.value[key]
}

async function refreshList(silent = false) {
  if (!silent) loading.value = true
  try {
    const list = await api.softListAll()
    modules.value = list
    try {
      localStorage.setItem(CACHE_KEY, JSON.stringify(list))
    } catch {
      /* ignore */
    }
  } catch (e) {
    message.error(String(e))
  } finally {
    if (!silent) loading.value = false
  }
}

function openDrawer(mod: SoftModuleInfo, tab?: 'service' | 'versions' | 'config' | 'logs', version?: string) {
  selectedId.value = mod.id
  const installed = mod.versions.filter((v) => v.installed)
  const fallbackVer = version || mod.running_version || mod.active_version || installed[0]?.version || ''
  selectedConfigVersion.value = fallbackVer
  selectedLogVersion.value = fallbackVer
  if (tab) {
    activeTab.value = tab
  } else {
    activeTab.value = isModInstalled(mod) ? 'service' : 'versions'
  }
  drawerOpen.value = true
}

function openVersionConfig(ver: string) {
  selectedConfigVersion.value = ver
  activeTab.value = 'config'
  void loadConfig()
}

async function loadConfig() {
  const mod = current.value
  if (!mod || !mod.has_config) return
  const ver = mod.is_service ? (selectedConfigVersion.value || undefined) : undefined
  configLoading.value = true
  try {
    configText.value = await api.softReadConfig(mod.id, ver)
  } catch (e) {
    message.error(String(e))
  } finally {
    configLoading.value = false
  }
}

async function saveConfig(andRestart = false) {
  const mod = current.value
  if (!mod) return
  const ver = mod.is_service ? (selectedConfigVersion.value || undefined) : undefined
  configSaving.value = true
  try {
    await api.softSaveConfig(mod.id, configText.value, ver)
    const targetRunning = ver
      ? mod.versions.some((v) => v.version === ver && v.running)
      : mod.running
    if (andRestart && targetRunning) {
      const tip = await api.softRestart(mod.id, ver || mod.running_version || mod.active_version || undefined)
      message.success(tip)
      await refreshList(true)
    } else {
      message.success('配置已保存')
      await refreshList(true)
    }
  } catch (e) {
    message.error(String(e))
  } finally {
    configSaving.value = false
  }
}

async function resetConfig() {
  const mod = current.value
  if (!mod) return
  const ver = mod.is_service ? (selectedConfigVersion.value || undefined) : undefined
  configSaving.value = true
  try {
    configText.value = await api.softResetConfig(mod.id, ver)
    message.success('已恢复默认配置')
    await refreshList(true)
  } catch (e) {
    message.error(String(e))
  } finally {
    configSaving.value = false
  }
}

async function loadLog() {
  const mod = current.value
  if (!mod || !mod.log_files.length) return
  if (!mod.log_files.some((l) => l.name === selectedLogName.value)) {
    selectedLogName.value = mod.log_files[0].name
  }
  const ver = mod.is_service ? (selectedLogVersion.value || undefined) : undefined
  logLoading.value = true
  try {
    logText.value = await api.softReadLog(mod.id, selectedLogName.value, ver)
  } catch (e) {
    message.error(String(e))
  } finally {
    logLoading.value = false
  }
}

async function clearLog() {
  const mod = current.value
  if (!mod || !selectedLogName.value) return
  const ver = mod.is_service ? (selectedLogVersion.value || undefined) : undefined
  try {
    await api.softClearLog(mod.id, selectedLogName.value, ver)
    logText.value = ''
    message.success('日志已清空')
  } catch (e) {
    message.error(String(e))
  }
}

const cancelledKeys = ref<Record<string, boolean>>({})
const defaultInstallRoot = ref('')
const installModalOpen = ref(false)
const installTarget = ref<{ mod: SoftModuleInfo; ver: SoftVersionInfo } | null>(null)
const installPathInput = ref('')
const saveAsDefaultRoot = ref(false)

function buildDefaultInstallPath(root: string, softId: string, version: string) {
  const base = root.replace(/[\\/]+$/, '')
  return base ? `${base}\\${softId}\\${version}` : `${softId}\\${version}`
}

async function loadInstallRoot() {
  try {
    defaultInstallRoot.value = await api.softGetInstallRoot()
  } catch {
    /* ignore */
  }
}

async function changeDefaultRoot() {
  try {
    const picked = await api.pickFolder()
    if (!picked) return
    defaultInstallRoot.value = await api.softSetInstallRoot(picked)
    message.success(`默认安装目录已设为：${defaultInstallRoot.value}`)
  } catch (e) {
    message.error(String(e))
  }
}

async function openInstallModal(mod: SoftModuleInfo, ver: SoftVersionInfo) {
  const key = progressKey(mod.id, ver.version)
  if (busyMap.value[key]) return
  if (!defaultInstallRoot.value) {
    await loadInstallRoot()
  }
  installTarget.value = { mod, ver }
  installPathInput.value = buildDefaultInstallPath(defaultInstallRoot.value, mod.id, ver.version)
  saveAsDefaultRoot.value = false
  installModalOpen.value = true
}

async function pickInstallFolder() {
  const target = installTarget.value
  if (!target) return
  try {
    const picked = await api.pickFolder()
    if (!picked) return
    const cleaned = picked.replace(/[\\/]+$/, '')
    const lower = cleaned.toLowerCase()
    if (lower.endsWith(`\\${target.mod.id}\\${target.ver.version}`.toLowerCase()) || lower.endsWith(`\\${target.ver.version}`.toLowerCase())) {
      installPathInput.value = cleaned
    } else {
      installPathInput.value = buildDefaultInstallPath(cleaned, target.mod.id, target.ver.version)
    }
  } catch (e) {
    message.error(String(e))
  }
}

async function confirmInstall() {
  const target = installTarget.value
  if (!target) return
  const dir = installPathInput.value.trim()
  if (!dir) {
    message.warning('请先设置安装路径')
    return
  }
  if (saveAsDefaultRoot.value) {
    const suffix = `\\${target.mod.id}\\${target.ver.version}`
    let root = dir
    if (dir.toLowerCase().endsWith(suffix.toLowerCase())) {
      root = dir.slice(0, dir.length - suffix.length)
    } else {
      const idx = Math.max(dir.lastIndexOf('\\'), dir.lastIndexOf('/'))
      if (idx > 2) root = dir.slice(0, idx)
    }
    if (root && root.length > 2) {
      try {
        defaultInstallRoot.value = await api.softSetInstallRoot(root)
      } catch {
        /* ignore */
      }
    }
  }
  installModalOpen.value = false
  await installVersion(target.mod, target.ver, dir)
}

async function cancelInstall(softId: string, version: string) {
  const key = progressKey(softId, version)
  cancelledKeys.value[key] = true
  try {
    await api.softCancelInstall(softId, version)
  } catch (e) {
    message.error(String(e))
  }
  delete busyMap.value[key]
  delete progressMap.value[key]
  message.info('已取消下载')
}

async function installVersion(mod: SoftModuleInfo, ver: SoftVersionInfo, installDir?: string) {
  const key = progressKey(mod.id, ver.version)
  if (busyMap.value[key]) return
  delete cancelledKeys.value[key]
  busyMap.value[key] = true
  progressMap.value[key] = {
    soft_id: mod.id,
    version: ver.version,
    stage: 'downloading',
    percent: 2,
    done: false,
    success: false,
    message: '准备下载...',
  }
  try {
    await api.softInstall(mod.id, ver.version, installDir)
    if (cancelledKeys.value[key] || progressMap.value[key]?.stage === 'cancelled') {
      return
    }
    message.success(`${mod.name} ${ver.version} 安装成功`)
    await refreshList(true)
  } catch (e) {
    if (!cancelledKeys.value[key]) {
      message.error(String(e))
    }
  } finally {
    delete busyMap.value[key]
    if (cancelledKeys.value[key]) {
      delete progressMap.value[key]
      delete cancelledKeys.value[key]
    } else {
      setTimeout(() => {
        if (progressMap.value[key]?.done) {
          delete progressMap.value[key]
        }
      }, 2500)
    }
  }
}

async function installBrew(mod: SoftModuleInfo) {
  const key = 'brew:' + mod.id
  if (isBusy(key)) return
  busyMap.value[key] = true
  try {
    await api.softInstallBrew(mod.id)
    await refreshList(true)
    message.success(`Homebrew 已完成 ${mod.name} 安装`)
  } catch (e) {
    message.error(String(e))
  } finally {
    delete busyMap.value[key]
  }
}

async function uninstallVersion(mod: SoftModuleInfo, ver: SoftVersionInfo) {
  const key = `rm:${mod.id}@${ver.version}`
  busyMap.value[key] = true
  try {
    await api.softUninstall(mod.id, ver.version)
    message.success(`已卸载 ${mod.name} ${ver.version}`)
    await refreshList(true)
  } catch (e) {
    message.error(String(e))
  } finally {
    delete busyMap.value[key]
  }
}

async function toggleService(mod: SoftModuleInfo, targetRunning: boolean, version?: string) {
  if (!mod.is_service) return
  if (targetRunning && !isModInstalled(mod)) {
    openDrawer(mod, 'versions')
    message.warning(`请先安装 ${mod.name}`)
    return
  }
  const key = version ? `svc:${mod.id}@${version}` : `svc:${mod.id}`
  busyMap.value[key] = true
  try {
    const tip = targetRunning
      ? await api.softStart(mod.id, version || mod.active_version || undefined)
      : await api.softStop(mod.id, version)
    message.success(tip)
    await refreshList(true)
  } catch (e) {
    message.error(String(e))
    await refreshList(true)
  } finally {
    delete busyMap.value[key]
  }
}

async function restartService(mod: SoftModuleInfo, version?: string) {
  const key = version ? `svc:${mod.id}@${version}` : `svc:${mod.id}`
  busyMap.value[key] = true
  try {
    const tip = await api.softRestart(mod.id, version || mod.running_version || mod.active_version || undefined)
    message.success(tip)
    await refreshList(true)
  } catch (e) {
    message.error(String(e))
    await refreshList(true)
  } finally {
    delete busyMap.value[key]
  }
}

async function useVersion(mod: SoftModuleInfo, ver: SoftVersionInfo) {
  const key = `use:${mod.id}@${ver.version}`
  busyMap.value[key] = true
  try {
    const tip = await api.softUseVersion(mod.id, ver.version)
    message.success(tip)
    await refreshList(true)
  } catch (e) {
    message.error(String(e))
  } finally {
    delete busyMap.value[key]
  }
}

async function openDir(path: string) {
  try {
    await api.softOpenDir(path)
  } catch (e) {
    message.error(String(e))
  }
}

async function openWebsite(url: string) {
  try {
    await openExternal(url)
  } catch {
    window.open(url, '_blank')
  }
}

function syncAuthFields() {
  const mod = current.value
  if (!mod) return
  const verObj = selectedConfigVerObj.value
  authUser.value = verObj?.auth_user ?? mod.auth_user ?? ''
  authPass.value = verObj?.auth_pass ?? mod.auth_pass ?? ''
}

async function saveAuth() {
  const mod = current.value
  if (!mod) return
  const ver = mod.is_service ? (selectedConfigVersion.value || undefined) : undefined
  authSaving.value = true
  try {
    const tip = await api.softSaveCredentials(mod.id, authUser.value, authPass.value, ver)
    message.success(tip)
    await refreshList(true)
    syncAuthFields()
    if (activeTab.value === 'config') {
      await loadConfig()
    }
  } catch (e) {
    message.error(String(e))
  } finally {
    authSaving.value = false
  }
}

function copyCred(text: string, label: string) {
  if (!text) return
  void navigator.clipboard.writeText(text).then(() => message.success(`已复制${label}`))
}

watch([drawerOpen, () => current.value?.id, activeTab], () => {
  if (!drawerOpen.value) return
  const mod = current.value
  if (!mod) return
  syncAuthFields()
  if (activeTab.value === 'config' && !mod.has_config) {
    activeTab.value = 'versions'
    return
  }
  if (activeTab.value === 'logs' && (!mod.is_service || !mod.log_files.length)) {
    activeTab.value = 'versions'
    return
  }
  if (activeTab.value === 'config') void loadConfig()
  if (activeTab.value === 'logs') void loadLog()
})

watch(selectedLogName, () => {
  if (drawerOpen.value && activeTab.value === 'logs') void loadLog()
})

watch(selectedConfigVersion, () => {
  syncAuthFields()
  if (drawerOpen.value && activeTab.value === 'config') void loadConfig()
})

watch(selectedLogVersion, () => {
  if (drawerOpen.value && activeTab.value === 'logs') void loadLog()
})

let softDisposed = false

onMounted(async () => {
  const fn = await api.listenSoftInstallProgress((payload) => {
    if (softDisposed) return
    const key = progressKey(payload.soft_id, payload.version)
    if (payload.stage === 'cancelled' || cancelledKeys.value[key]) {
      delete progressMap.value[key]
      delete busyMap.value[key]
      return
    }
    progressMap.value[key] = payload
  })
  if (softDisposed) {
    fn()
    return
  }
  unlistenProgress = fn
  void loadInstallRoot()
  await refreshList()
})

onUnmounted(() => {
  softDisposed = true
  unlistenProgress?.()
  unlistenProgress = null
})
</script>

<template>
  <WorkspaceLayout flat>
    <div class="soft-shell">
      <div class="soft-header">
        <div class="status-tabs" role="group" aria-label="安装和运行状态">
          <button
            v-for="option in statusOptions"
            :key="option.key"
            type="button"
            :aria-pressed="status === option.key"
            @click="status = option.key"
          >
            <NIcon v-if="option.key === 'all'"><LayersOutline /></NIcon>
            <NIcon v-else-if="option.key === 'installed'"><CheckmarkCircleOutline /></NIcon>
            <i v-else class="dot" :class="{ live: option.count }" />
            {{ option.label }} <span>{{ option.count }}</span>
          </button>
        </div>
        <div class="header-right">
          <NInput
            v-model:value="keyword"
            size="small"
            clearable
            placeholder="搜索软件名称或描述"
            class="soft-search"
          >
            <template #prefix>
              <NIcon size="14"><SearchOutline /></NIcon>
            </template>
          </NInput>
          <NTooltip trigger="hover">
            <template #trigger>
              <NButton size="small" quaternary @click="changeDefaultRoot">
                <template #icon><NIcon><FolderOpenOutline /></NIcon></template>
                安装目录
              </NButton>
            </template>
            默认安装目录：{{ defaultInstallRoot || '默认目录' }}（点击修改）
          </NTooltip>
          <NButton size="small" quaternary :loading="loading" @click="refreshList()">
            <template #icon><NIcon><RefreshOutline /></NIcon></template>
            刷新
          </NButton>
        </div>
      </div>

      <div class="cat-tabs" role="group" aria-label="软件分类">
        <button
          v-for="cat in CATEGORIES"
          :key="cat.key"
          type="button"
          :aria-pressed="category === cat.key"
          @click="category = cat.key"
        >{{ cat.key === 'all' ? '全部分类' : cat.label }}</button>
      </div>

      <div class="soft-body xb-scroll">
        <NSpin :show="loading && !modules.length">
          <div v-if="!loading && filteredModules.length === 0" class="empty-wrap">
            <NEmpty description="暂无匹配的软件服务">
              <template #extra>
                <NButton v-if="keyword || category !== 'all' || status !== 'all'" size="small" secondary @click="resetFilters">清除筛选</NButton>
              </template>
            </NEmpty>
          </div>

          <div v-else class="soft-grid">
            <div
              v-for="mod in filteredModules"
              :key="mod.id"
              class="soft-card"
              :class="{ running: mod.running }"
              @click="openDrawer(mod)"
            >
              <div class="card-top">
                <div
                  class="brand-icon"
                  :style="{ background: iconOf(mod.id).bg, color: iconOf(mod.id).fg }"
                  v-html="iconOf(mod.id).svg"
                />

                <div class="card-info">
                  <button type="button" class="card-name" :title="mod.name" @click.stop="openDrawer(mod)">{{ mod.name }}</button>
                  <div class="card-meta">
                    <span v-if="mod.running" class="state live">
                      <i class="dot live" />运行中 {{ runningPortsLabel(mod) }}
                    </span>
                    <span v-else-if="isModInstalled(mod)" class="state">
                      <i class="dot" />{{ mod.is_service ? '已停止' : '已安装' }}
                    </span>
                    <span v-if="versionLabel(mod)" class="version">{{ versionLabel(mod) }}</span>
                  </div>
                </div>

                <div class="card-top-action" @click.stop>
                  <NSwitch
                    v-if="mod.is_service && isModInstalled(mod)"
                    size="small"
                    :aria-label="(mod.running ? '停止 ' : '启动 ') + mod.name"
                    :value="mod.running"
                    :loading="isBusy(`svc:${mod.id}`)"
                    @update:value="(val) => toggleService(mod, val)"
                  />
                  <NTooltip v-else trigger="hover">
                    <template #trigger>
                      <button type="button" class="globe-btn" :aria-label="mod.name + ' 官网'" @click="openWebsite(mod.website)">
                        <NIcon size="15"><GlobeOutline /></NIcon>
                      </button>
                    </template>
                    官网：{{ mod.website }}
                  </NTooltip>
                </div>
              </div>

              <!-- 卡片内联下载进度 -->
              <p class="card-desc" :title="mod.description">{{ mod.description }}</p>
              <div v-if="activeProgressOf(mod)" class="card-progress" @click.stop>
                <NProgress
                  type="line"
                  :percentage="activeProgressOf(mod)!.percent"
                  :height="5"
                  :show-indicator="false"
                />
                <div class="card-progress-row">
                  <span class="card-progress-text">{{ activeProgressOf(mod)!.message }}</span>
                  <NButton
                    size="tiny"
                    text
                    type="error"
                    @click="cancelInstall(mod.id, activeProgressOf(mod)!.version)"
                  >
                    取消
                  </NButton>
                </div>
              </div>

              <!-- 底部快捷操作 -->
              <div class="card-footer" :class="{ available: !isModInstalled(mod) }" @click.stop>
                <template v-if="!mod.versions.length">
                  <NPopconfirm v-if="mod.brew_formula" @positive-click="installBrew(mod)">
                    <template #trigger>
                      <NButton size="tiny" secondary type="primary" :loading="isBusy('brew:' + mod.id)">Homebrew 安装</NButton>
                    </template>
                    将运行 brew install {{ mod.brew_formula }}，由 Homebrew 管理软件及依赖。确认安装？
                  </NPopconfirm>
                  <span v-else class="state">暂无适配包</span>
                  <NButton size="tiny" secondary type="primary" @click="openWebsite(mod.website)">前往官网 ↗</NButton>
                </template>
                <template v-else-if="!isModInstalled(mod)">
                  <NButton
                    size="tiny"
                    type="primary"
                    secondary
                    :disabled="!mod.versions.length"
                    :loading="!!activeProgressOf(mod)"
                    @click="mod.versions[0] && openInstallModal(mod, mod.versions[0])"
                  >
                    <template #icon><NIcon><CloudDownloadOutline /></NIcon></template>
                    一键安装
                  </NButton>
                  <NButton size="tiny" quaternary @click="openDrawer(mod, 'versions')">
                    选择版本 <NIcon size="12"><ChevronForwardOutline /></NIcon>
                  </NButton>
                </template>
                <template v-else>
                  <NButton size="tiny" secondary type="primary" @click="openDrawer(mod, 'service')">
                    管理
                  </NButton>
                  <NButton size="tiny" quaternary @click="openDrawer(mod, 'versions')">
                    版本
                  </NButton>
                  <NButton
                    v-if="mod.has_config"
                    size="tiny"
                    quaternary
                    @click="openDrawer(mod, 'config')"
                  >
                    <template #icon><NIcon><SettingsOutline /></NIcon></template>
                    配置
                  </NButton>
                  <NButton
                    v-if="mod.is_service && mod.log_files.length"
                    size="tiny"
                    quaternary
                    @click="openDrawer(mod, 'logs')"
                  >
                    <template #icon><NIcon><TerminalOutline /></NIcon></template>
                    日志
                  </NButton>
                </template>
              </div>
            </div>
          </div>
        </NSpin>
      </div>
    </div>

    <!-- 右侧滑出管理抽屉：服务 / 版本管理 / 配置文件 / 日志 -->
    <NDrawer v-model:show="drawerOpen" width="min(680px, 100vw)" placement="right">
      <NDrawerContent v-if="current" closable>
        <template #header>
          <div class="drawer-head">
            <div
              class="brand-icon sm"
              :style="{ background: iconOf(current.id).bg, color: iconOf(current.id).fg }"
              v-html="iconOf(current.id).svg"
            />
            <div class="drawer-head-text">
              <div class="drawer-title-row">
                <span>{{ current.name }}</span>
                <NTag v-if="current.is_service && runningVersionsOf(current).length > 1" size="tiny" type="success" :bordered="false">
                  {{ runningVersionsOf(current).length }} 个版本运行中
                </NTag>
                <NTag v-else-if="current.is_service && current.running" size="tiny" type="success" :bordered="false">
                  运行中 · PID {{ current.pid }}
                </NTag>
                <NTag v-else-if="current.is_service" size="tiny" :bordered="false">已停止</NTag>
                <NTag v-if="current.is_service && runningVersionsOf(current).length > 1" size="tiny" :bordered="false">
                  端口 {{ runningVersionsOf(current).map((v) => v.port).filter(Boolean).join(' / ') }}
                </NTag>
                <NTag v-else-if="current.default_port" size="tiny" :bordered="false">
                  端口 {{ current.default_port }}
                </NTag>
              </div>
              <span class="drawer-sub">{{ current.description }}</span>
            </div>
          </div>
        </template>

        <div class="drawer-body">
          <!-- Tab 栏 -->
          <div class="drawer-tabs-row">
            <div class="soft-tabs">
              <button
                v-for="t in drawerTabs"
                :key="t.key"
                type="button"
                class="soft-tab"
                :class="{ active: activeTab === t.key }"
                @click="activeTab = t.key"
              >
                {{ t.label }}
              </button>
            </div>
            <NButton
              v-if="current.console_url && current.running"
              size="tiny"
              type="primary"
              secondary
              @click="openWebsite(current.console_url)"
            >
              打开控制台
            </NButton>
            <NButton size="tiny" quaternary @click="openWebsite(current.website)">
              <template #icon><NIcon><GlobeOutline /></NIcon></template>
              官网
            </NButton>
          </div>

          <!-- Tab 1: 服务 / 已安装 -->
          <div v-if="activeTab === 'service'" class="tab-section">
            <div v-if="installedVersions.length === 0" class="empty-wrap">
              <NEmpty :description="`尚未安装任何 ${current.name} 版本`">
                <template #extra>
                  <NButton type="primary" size="small" @click="activeTab = 'versions'">
                    前往版本管理安装
                  </NButton>
                </template>
              </NEmpty>
            </div>

            <table v-else class="ver-table">
              <thead>
                <tr>
                  <th>版本</th>
                  <th>状态</th>
                  <th style="text-align: right">操作</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="ver in installedVersions" :key="ver.version">
                  <td>
                    <div class="ver-name-cell">
                      <span class="ver-dot" :class="{ on: ver.running }" />
                      <strong>{{ ver.label }}</strong>
                      <NTag v-if="ver.active" size="tiny" type="primary" :bordered="false">默认</NTag>
                      <NTag v-if="current.is_service && ver.port" size="tiny" :type="ver.running ? 'success' : 'default'" :bordered="false">
                        :{{ ver.port }}
                      </NTag>
                    </div>
                    <div class="path-sub" :title="ver.install_dir">{{ ver.install_dir }}</div>
                  </td>
                  <td>
                    <NTag v-if="current.is_service && ver.running" size="small" type="success" :bordered="false">
                      运行中{{ ver.pid ? ` · ${ver.pid}` : '' }}
                    </NTag>
                    <NTag v-else-if="current.is_service" size="small" :bordered="false">未启动</NTag>
                    <NTag v-else-if="ver.active" size="small" type="success" :bordered="false">当前使用</NTag>
                    <NTag v-else size="small" :bordered="false">已安装</NTag>
                  </td>
                  <td class="ops-cell">
                    <template v-if="current.is_service">
                      <NButton
                        v-if="!ver.running"
                        size="tiny"
                        type="primary"
                        secondary
                        :loading="isBusy(`svc:${current.id}@${ver.version}`)"
                        @click="toggleService(current, true, ver.version)"
                      >
                        <template #icon><NIcon><PlayOutline /></NIcon></template>
                        启动
                      </NButton>
                      <template v-else>
                        <NButton
                          size="tiny"
                          type="error"
                          secondary
                          :loading="isBusy(`svc:${current.id}@${ver.version}`)"
                          @click="toggleService(current, false, ver.version)"
                        >
                          <template #icon><NIcon><StopOutline /></NIcon></template>
                          停止
                        </NButton>
                        <NButton
                          size="tiny"
                          secondary
                          :loading="isBusy(`svc:${current.id}@${ver.version}`)"
                          @click="restartService(current, ver.version)"
                        >
                          重启
                        </NButton>
                      </template>
                      <NButton
                        v-if="current.has_config"
                        size="tiny"
                        quaternary
                        @click="openVersionConfig(ver.version)"
                      >
                        <template #icon><NIcon><SettingsOutline /></NIcon></template>
                        配置
                      </NButton>
                    </template>
                    <template v-else>
                      <NButton
                        size="tiny"
                        :type="ver.active ? 'default' : 'primary'"
                        secondary
                        :disabled="ver.active"
                        :loading="isBusy(`use:${current.id}@${ver.version}`)"
                        @click="useVersion(current, ver)"
                      >
                        {{ ver.active ? '当前版本' : '设为默认' }}
                      </NButton>
                    </template>
                    <NButton size="tiny" quaternary @click="openDir(ver.install_dir)">
                      <template #icon><NIcon><FolderOpenOutline /></NIcon></template>
                    </NButton>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>

          <!-- Tab 2: 版本管理 -->
          <div v-else-if="activeTab === 'versions'" class="tab-section">
            <NEmpty v-if="!current.versions.length" :description="current.brew_formula ? '请在软件卡片上使用 Homebrew 安装。' : '当前系统暂无适配包，可从官网安装后刷新。'" />
            <table v-else class="ver-table">
              <thead>
                <tr>
                  <th>库</th>
                  <th style="width: 110px">版本</th>
                  <th style="width: 150px">是否安装</th>
                  <th style="width: 160px; text-align: right">操作</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="ver in current.versions" :key="ver.version">
                  <td>
                    <div class="ver-name-cell">
                      <NIcon size="14" class="muted-icon"><CloudDownloadOutline /></NIcon>
                      <span>{{ ver.label }}</span>
                    </div>
                  </td>
                  <td class="mono">{{ ver.version }}</td>
                  <td>
                    <template
                      v-if="
                        progressMap[progressKey(current.id, ver.version)] &&
                        !progressMap[progressKey(current.id, ver.version)].done
                      "
                    >
                      <div class="prog-wrap">
                        <NProgress
                          type="line"
                          :percentage="progressMap[progressKey(current.id, ver.version)].percent"
                          :height="6"
                          :show-indicator="false"
                        />
                        <span class="prog-msg">
                          {{ progressMap[progressKey(current.id, ver.version)].message }}
                        </span>
                      </div>
                    </template>
                    <span v-else-if="ver.installed" class="installed-flag">
                      <NIcon size="15"><CheckmarkCircleOutline /></NIcon>
                      已安装
                    </span>
                    <span v-else class="not-installed">—</span>
                  </td>
                  <td class="ops-cell">
                    <template v-if="!ver.installed">
                      <NButton
                        v-if="isBusy(progressKey(current.id, ver.version))"
                        size="tiny"
                        text
                        type="error"
                        @click="cancelInstall(current.id, ver.version)"
                      >
                        取消
                      </NButton>
                      <NButton
                        v-else
                        size="tiny"
                        text
                        type="primary"
                        @click="openInstallModal(current, ver)"
                      >
                        安装
                      </NButton>
                    </template>
                    <template v-else>
                      <NButton size="tiny" text @click="openDir(ver.install_dir)">目录</NButton>
                      <NPopconfirm v-if="!ver.version.startsWith('system:') && current.id !== 'kimi'" @positive-click="uninstallVersion(current, ver)">
                        <template #trigger>
                          <NButton
                            size="tiny"
                            text
                            type="error"
                            :loading="isBusy(`rm:${current.id}@${ver.version}`)"
                          >
                            卸载
                          </NButton>
                        </template>
                        确定卸载 {{ ver.label }} 吗？
                      </NPopconfirm>
                    </template>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>

          <!-- Tab 3: 配置文件 -->
          <div v-else-if="activeTab === 'config'" class="tab-section editor-body">
            <div v-if="current.is_service && installedVersions.length > 1" class="ver-switcher">
              <button
                v-for="ver in installedVersions"
                :key="ver.version"
                type="button"
                class="log-pill"
                :class="{ active: selectedConfigVersion === ver.version }"
                @click="selectedConfigVersion = ver.version"
              >
                <span class="ver-dot" :class="{ on: ver.running }" />
                {{ ver.label }}{{ ver.port ? ` (:${ver.port})` : '' }}
              </button>
            </div>

            <!-- 当前版本的账号密码配置 -->
            <div v-if="current.supports_auth" class="auth-box config-auth-box">
              <div class="auth-head">
                <strong>
                  登录账号与密码{{ selectedConfigVerObj ? `（${selectedConfigVerObj.label}）` : '' }}
                </strong>
                <span v-if="current.console_url" class="auth-url" @click="openWebsite(current.console_url)">
                  控制台：{{ current.console_url }}
                </span>
              </div>
              <div class="auth-grid">
                <div v-if="current.id !== 'redis'" class="auth-field">
                  <span class="auth-label">账号</span>
                  <NInput v-model:value="authUser" size="small" placeholder="账号" />
                </div>
                <div class="auth-field">
                  <span class="auth-label">密码</span>
                  <NInput
                    v-model:value="authPass"
                    size="small"
                    type="password"
                    show-password-on="click"
                    :placeholder="current.id === 'redis' ? '留空表示无密码' : '密码（MinIO/RustFS 至少 8 位）'"
                  />
                </div>
              </div>
              <div class="auth-actions">
                <NButton size="tiny" type="primary" :loading="authSaving" @click="saveAuth">
                  {{ (current.is_service ? selectedConfigVerObj?.running : current.running) ? '保存并重启生效' : '保存账号密码' }}
                </NButton>
                <NButton v-if="authUser" size="tiny" quaternary @click="copyCred(authUser, '账号')">
                  复制账号
                </NButton>
                <NButton v-if="authPass" size="tiny" quaternary @click="copyCred(authPass, '密码')">
                  复制密码
                </NButton>
              </div>
            </div>

            <div class="editor-toolbar">
              <span
                class="path-pill"
                :title="selectedConfigVerObj?.config_path || current.config_path || ''"
              >
                {{ selectedConfigVerObj?.config_path || current.config_path }}
              </span>
              <div class="editor-actions">
                <NButton
                  size="tiny"
                  quaternary
                  @click="(selectedConfigVerObj?.config_path || current.config_path) && openDir((selectedConfigVerObj?.config_path || current.config_path)!)"
                >
                  <template #icon><NIcon><FolderOpenOutline /></NIcon></template>
                  目录
                </NButton>
                <NPopconfirm @positive-click="resetConfig">
                  <template #trigger>
                    <NButton size="tiny" quaternary :disabled="configSaving">恢复默认</NButton>
                  </template>
                  将覆盖当前配置文件为默认模板，确定吗？
                </NPopconfirm>
                <NButton size="tiny" type="primary" :loading="configSaving" @click="saveConfig(false)">
                  <template #icon><NIcon><SaveOutline /></NIcon></template>
                  保存
                </NButton>
                <NButton
                  v-if="current.is_service ? selectedConfigVerObj?.running : current.running"
                  size="tiny"
                  type="primary"
                  secondary
                  :loading="configSaving"
                  @click="saveConfig(true)"
                >
                  保存并重启
                </NButton>
              </div>
            </div>
            <NSpin :show="configLoading">
              <NInput
                v-model:value="configText"
                type="textarea"
                :autosize="{ minRows: 18, maxRows: 28 }"
                class="code-area"
                placeholder="配置文件内容..."
              />
            </NSpin>
          </div>

          <!-- Tab 4: 日志 -->
          <div v-else-if="activeTab === 'logs'" class="tab-section editor-body">
            <div v-if="current.is_service && installedVersions.length > 1" class="ver-switcher">
              <button
                v-for="ver in installedVersions"
                :key="ver.version"
                type="button"
                class="log-pill"
                :class="{ active: selectedLogVersion === ver.version }"
                @click="selectedLogVersion = ver.version"
              >
                <span class="ver-dot" :class="{ on: ver.running }" />
                {{ ver.label }}{{ ver.port ? ` (:${ver.port})` : '' }}
              </button>
            </div>
            <div class="editor-toolbar">
              <div class="log-switcher">
                <button
                  v-for="lf in current.log_files"
                  :key="lf.name"
                  type="button"
                  class="log-pill"
                  :class="{ active: selectedLogName === lf.name }"
                  @click="selectedLogName = lf.name"
                >
                  <NIcon size="12"><DocumentTextOutline /></NIcon>
                  {{ lf.label }}
                </button>
              </div>
              <div class="editor-actions">
                <NButton size="tiny" quaternary :loading="logLoading" @click="loadLog">
                  <template #icon><NIcon><RefreshOutline /></NIcon></template>
                  刷新
                </NButton>
                <NButton size="tiny" quaternary @click="clearLog">
                  <template #icon><NIcon><TrashOutline /></NIcon></template>
                  清空
                </NButton>
                <NButton
                  v-if="current.log_files[0]"
                  size="tiny"
                  quaternary
                  @click="openDir(current.log_files[0].path)"
                >
                  <template #icon><NIcon><FolderOpenOutline /></NIcon></template>
                  目录
                </NButton>
              </div>
            </div>
            <NSpin :show="logLoading">
              <pre class="log-viewer">{{ logText || '暂无日志输出' }}</pre>
            </NSpin>
          </div>
        </div>
      </NDrawerContent>
    </NDrawer>

    <!-- 安装路径确认弹窗 -->
    <NModal
      v-model:show="installModalOpen"
      preset="card"
      :title="installTarget ? `安装 ${installTarget.mod.name} ${installTarget.ver.version}` : '设置安装路径'"
      style="width: 520px; max-width: 92vw"
      :bordered="false"
    >
      <div class="install-modal-body">
        <div class="install-modal-label">安装路径</div>
        <div class="install-path-row">
          <NInput
            v-model:value="installPathInput"
            size="small"
            placeholder="请输入或选择安装目录（例如 D:\Softwares\java\17.0.14）"
          />
          <NButton size="small" secondary @click="pickInstallFolder">
            <template #icon><NIcon><FolderOpenOutline /></NIcon></template>
            选择目录
          </NButton>
        </div>
        <div class="install-modal-hint">
          软件将直接解压安装到此目录，后续启动、切换默认版本与卸载均关联该路径。
        </div>
        <NCheckbox v-model:checked="saveAsDefaultRoot" size="small">
          同时将该目录的上级目录设为所有软件的默认安装根目录
        </NCheckbox>
      </div>
      <template #footer>
        <div class="install-modal-footer">
          <NButton size="small" @click="installModalOpen = false">取消</NButton>
          <NButton size="small" type="primary" @click="confirmInstall">
            <template #icon><NIcon><CloudDownloadOutline /></NIcon></template>
            开始安装
          </NButton>
        </div>
      </template>
    </NModal>
  </WorkspaceLayout>
</template>

<style scoped>
.soft-shell {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: var(--xb-bg);
  color: var(--xb-text);
  overflow: hidden;
}

.soft-header, .header-right, .status-tabs, .cat-tabs, .status-tabs button {
  display: flex;
  align-items: center;
}
.soft-header {
  flex-wrap: wrap;
  justify-content: space-between;
  padding: 14px 20px 6px;
  gap: 10px;
  background: var(--xb-surface);
}
.status-tabs {
  background: var(--xb-surface-inset);
  padding: 3px;
  gap: 2px;
  border-radius: 10px;
  border: 1px solid var(--xb-border-soft);
  max-width: 100%;
  overflow-x: auto;
}
.status-tabs button, .cat-tabs button {
  white-space: nowrap;
  color: var(--xb-text-secondary);
  background: transparent;
  border: 0;
  cursor: pointer;
  font-size: 13px;
  font-weight: 500;
}
.status-tabs button {
  height: 30px;
  padding: 0 12px;
  gap: 7px;
  border-radius: 7px;
}
.status-tabs .n-icon { font-size: 15px; }
.status-tabs span { font-size: 12px; font-variant-numeric: tabular-nums; opacity: .8; }
.status-tabs button[aria-pressed=true] {
  color: var(--xb-primary);
  background: var(--xb-surface-raised);
  font-weight: 600;
  box-shadow: 0 1px 4px #0001, 0 0 0 1px var(--xb-border-soft);
}
.header-right { gap: 8px; max-width: 100%; }
.soft-search { width: clamp(155px, 21vw, 300px); min-width: 0; }
.cat-tabs {
  flex-shrink: 0;
  gap: clamp(16px, 2vw, 32px);
  padding: 0 22px;
  overflow-x: auto;
  background: var(--xb-surface);
  border-bottom: 1px solid var(--xb-border);
}
.cat-tabs button { padding: 12px 0 10px; border-bottom: 2px solid transparent; }
.cat-tabs button[aria-pressed=true] { border-color: currentColor; font-weight: 600; }
.cat-tabs button[aria-pressed=true], .cat-tabs button:hover, .status-tabs button:hover { color: var(--xb-primary); }
.soft-body {
  flex: 1;
  min-height: 0;
  padding: 16px 20px 24px;
  background: var(--xb-surface-inset);
}
.empty-wrap { padding: 12vh 0; }
.soft-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 276px), 1fr));
  gap: 14px;
}
.soft-card {
  background: var(--xb-surface);
  border: 1px solid var(--xb-border);
  border-radius: 14px;
  box-shadow: 0 2px 4px #00000004;
  padding: 14px 16px 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  cursor: pointer;
  transition: border-color .16s, box-shadow .16s;
}
.soft-card.running { border-color: #10b98159; }
.soft-card:hover, .soft-card:focus-within {
  border-color: color-mix(in srgb, var(--xb-primary) 32%, var(--xb-border));
  box-shadow: 0 5px 16px #0000000a;
}
.card-top { display: flex; align-items: center; gap: 12px; }
@media (max-width: 820px) {
  .soft-header { padding: 10px 12px 2px; }
  .soft-body { padding: 12px; }
  .cat-tabs { padding: 0 12px; }
  .header-right { flex: 1 1 300px; }
  .soft-search { flex: 1; }
  .status-tabs button { padding: 0 8px; }
}

.brand-icon {
  width: 42px;
  height: 42px;
  border-radius: 10px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}

.brand-icon.sm {
  width: 34px;
  height: 34px;
  border-radius: 8px;
}

.brand-icon :deep(svg) {
  width: 24px;
  height: 24px;
  fill: currentColor;
  display: block;
}

.brand-icon.sm :deep(svg) {
  width: 20px;
  height: 20px;
}

.card-info {
  flex: 1;
  min-width: 0;
}

.card-name {
  display: block;
  max-width: 100%;
  background: none;
  border: 0;
  padding: 0;
  font-size: 15px;
  font-weight: 650;
  color: var(--xb-text);
  cursor: pointer;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.card-meta, .state { display: flex; align-items: center; gap: 6px; }
.card-meta {
  flex-wrap: wrap;
  margin-top: 3px;
  font-size: 11px;
  color: var(--xb-text-secondary);
  overflow-wrap: anywhere;
}
.version { font-family: ui-monospace, monospace; }
.state + .version { padding-left: 7px; border-left: 1px solid var(--xb-border); }
.dot { width: 7px; height: 7px; flex: none; border-radius: 50%; background: var(--xb-text-muted); }
.dot.live { background: #10b981; box-shadow: 0 0 0 3px #10b9811c; }
.state.live { color: #07845c; }
:global(html.dark .soft-card .state.live) { color: #34d399; }

.card-desc {
  margin: 0;
  font-size: 12px;
  line-height: 1.45;
  color: var(--xb-text-secondary);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.card-top-action {
  flex-shrink: 0;
  display: flex;
  align-items: center;
}

.globe-btn {
  border: none;
  background: transparent;
  color: var(--xb-text-muted);
  cursor: pointer;
  padding: 4px;
  border-radius: 6px;
  display: inline-flex;
}

.globe-btn:hover {
  color: var(--xb-primary);
  background: var(--xb-primary-soft);
}

.card-progress {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.card-progress-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.card-progress-text {
  font-size: 11px;
  color: var(--xb-text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.card-footer.available { justify-content: space-between; }
.card-footer :deep(.n-button) { height: 26px; border-radius: 7px; }
.card-footer :deep(.n-button:first-child) {
  padding: 0 10px;
  background: var(--xb-primary-soft);
  color: var(--xb-primary);
  font-weight: 600;
}
.card-footer :deep(.n-button:first-child:not(.n-button--disabled):hover) {
  background: var(--xb-primary);
  color: var(--xb-on-primary);
}
.card-footer {
  flex-wrap: wrap;
  display: flex;
  align-items: center;
  gap: 6px;
  padding-top: 9px;
  border-top: 1px solid var(--xb-border-soft);
  margin-top: auto;
}

.drawer-head {
  display: flex;
  align-items: center;
  gap: 10px;
}

.drawer-head-text {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.drawer-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 15px;
  font-weight: 600;
}

.drawer-sub {
  font-size: 12px;
  color: var(--xb-text-muted);
  font-weight: 400;
}

.drawer-body {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.drawer-tabs-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.soft-tabs {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 3px;
  border-radius: 8px;
  background: var(--xb-surface-inset);
  border: 1px solid var(--xb-border);
}

.soft-tab {
  border: none;
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 12px;
  font-weight: 500;
  padding: 5px 14px;
  border-radius: 6px;
  cursor: pointer;
  transition: all 0.14s ease;
}

.soft-tab:hover {
  color: var(--xb-text);
}

.soft-tab.active {
  background: var(--xb-primary);
  color: var(--xb-on-primary);
}

.tab-section {
  width: 100%;
}

.ver-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
}

.ver-table th {
  text-align: left;
  font-size: 12px;
  font-weight: 600;
  color: var(--xb-text-secondary);
  padding: 8px 6px;
  border-bottom: 1px solid var(--xb-border);
}

.ver-table td {
  padding: 11px 6px;
  border-bottom: 1px solid var(--xb-border-soft);
  color: var(--xb-text);
  vertical-align: middle;
}

.ver-table tr:last-child td {
  border-bottom: none;
}

.ver-name-cell {
  display: inline-flex;
  align-items: center;
  gap: 7px;
}

.ver-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--xb-text-muted);
  opacity: 0.45;
}

.ver-dot.on {
  background: #10b981;
  opacity: 1;
  box-shadow: 0 0 0 3px rgba(16, 185, 129, 0.2);
}

.path-sub {
  margin-top: 3px;
  font-size: 11px;
  color: var(--xb-text-muted);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  max-width: 280px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.muted-icon {
  color: var(--xb-text-muted);
}

.mono {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12px;
}

.ops-cell {
  text-align: right;
  white-space: nowrap;
}

.ops-cell > * + * {
  margin-left: 8px;
}

.auth-box {
  margin-top: 16px;
  padding: 12px 14px;
  border-radius: 9px;
  background: var(--xb-surface-inset);
  border: 1px solid var(--xb-border);
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.auth-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 13px;
}

.auth-url {
  font-size: 12px;
  color: var(--xb-primary);
  cursor: pointer;
  font-family: ui-monospace, Consolas, monospace;
}

.auth-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
  gap: 10px;
}

.auth-field {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.auth-label {
  font-size: 11px;
  color: var(--xb-text-muted);
}

.auth-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.installed-flag {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  color: #10b981;
  font-size: 12px;
  font-weight: 500;
}

.not-installed {
  color: var(--xb-text-muted);
}

.prog-wrap {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.prog-msg {
  font-size: 11px;
  color: var(--xb-text-muted);
}

.editor-body {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.editor-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  flex-wrap: wrap;
}

.path-pill {
  font-size: 11px;
  color: var(--xb-text-muted);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  max-width: 340px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.editor-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}

.code-area :deep(textarea) {
  font-family: 'Cascadia Code', 'JetBrains Mono', Consolas, monospace;
  font-size: 12px;
  line-height: 1.55;
}

.ver-switcher {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-bottom: 10px;
}

.config-auth-box {
  margin-top: 0 !important;
  margin-bottom: 12px;
}

.log-switcher {
  display: inline-flex;
  gap: 6px;
}

.log-pill {
  border: 1px solid var(--xb-border);
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 12px;
  padding: 3px 10px;
  border-radius: 6px;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.log-pill.active {
  background: var(--xb-primary-soft);
  color: var(--xb-primary);
  border-color: var(--xb-primary-border);
}

.log-viewer {
  margin: 0;
  padding: 12px 14px;
  min-height: 360px;
  max-height: 520px;
  overflow: auto;
  background: var(--xb-surface-inset);
  border: 1px solid var(--xb-border-soft);
  border-radius: 8px;
  font-family: 'Cascadia Code', 'JetBrains Mono', Consolas, monospace;
  font-size: 12px;
  line-height: 1.55;
  color: var(--xb-text);
  white-space: pre-wrap;
  word-break: break-all;
}

.install-modal-body {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.install-modal-label {
  font-size: 13px;
  font-weight: 600;
  color: var(--xb-text);
}

.install-path-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.install-modal-hint {
  font-size: 12px;
  color: var(--xb-text-muted);
  line-height: 1.5;
}

.install-modal-footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
