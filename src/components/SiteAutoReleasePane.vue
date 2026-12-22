<script setup lang="ts">
import { healthUrl } from '@/utils/deployGuard'
import { computed, nextTick, onActivated, onDeactivated, onMounted, onUnmounted, ref, watch } from 'vue'
import { NButton, NCheckbox, NIcon, NInput, NModal, NProgress, NSelect, NSwitch, useMessage } from 'naive-ui'
import { HelpCircleOutline } from '@vicons/ionicons5'
import { ciCancel, ciFeishuNotify, ciWebhookStatus, ftpExec, listenSshTransfer } from '@/api'
import {
  ciKindDefaults,
  ciKindFromSiteKind,
  normalizeRemoteDir,
  useCiStore,
  type CiJob,
  type CiKind,
} from '@/stores/ciJobs'
import {
  ciRunningId,
  ensureCiAuto,
  pushCiWebhook,
  readCiWebhook,
  saveCiWebhook,
  startCiJob,
} from '@/utils/ciAuto'
import { useSessionsStore } from '@/stores/sessions'
import {
  buildRemoteWebhookPayload,
  installRemoteWebhookCommand,
  readRemoteWebhookLogCommand,
  stopRemoteWebhookCommand,
} from '@/utils/remoteWebhook'

const props = defineProps<{
  profileId: string
  sessionId: string
  siteName: string
  siteKind: string
  remotePath: string
  port?: string
  bt?: boolean
}>()

const message = useMessage()
const store = useCiStore()
const sessions = useSessionsStore()

const effectiveProfileId = computed(() => {
  if (props.sessionId) {
    const tab = sessions.ftpTabs.find((t) => t.backendSessionId === props.sessionId)
    if (tab?.profileId) return tab.profileId
  }
  return props.profileId || sessions.activeFtpTab()?.profileId || ''
})

const serverHost = computed(() => {
  const pid = effectiveProfileId.value
  const profile = sessions.ftpProfiles.find((p) => p.id === pid)
  return (profile?.host || '').trim()
})

function defaultServerWebhookUrl(portVal?: string | number) {
  const p = Number(portVal) >= 1024 && Number(portVal) <= 65535 ? Number(portVal) : 8787
  if (serverHost.value) return `http://${serverHost.value}:${p}/hooks/git`
  return ''
}

const kinds: Array<{ label: string; value: CiKind }> = [
  { label: 'Java', value: 'java' },
  { label: 'Vue / 静态前端', value: 'vue' },
  { label: 'Node', value: 'node' },
  { label: 'Go', value: 'go' },
  { label: '自定义', value: 'custom' },
]

const linkedJob = computed(() =>
  store.findForSite(effectiveProfileId.value, props.siteKind, props.siteName, props.remotePath),
)

const isRunning = computed(() => Boolean(linkedJob.value && ciRunningId.value === linkedJob.value.id))

const form = ref(buildInitialForm())
const savedHook = readCiWebhook()
const hook = ref({
  enabled: savedHook.enabled,
  port: String(savedHook.port),
  secret: savedHook.secret || randomSecret(),
  feishuUrl: savedHook.feishuUrl,
})
const hookMessage = ref('')
const testingNotice = ref(false)
const remoteDirs = ref<string[]>([])
const loadingDirs = ref(false)
const showAdvanced = ref(false)
const showWebhookGuide = ref(false)
const guideTab = ref<'gitee' | 'gitlab' | 'github'>('gitee')
const syncingRemote = ref(false)
const loadingRemoteLog = ref(false)
const liveRemoteLog = ref(true)
const remoteLogText = ref('')
const logEl = ref<HTMLElement | null>(null)
const uploading = ref(false)
const uploadName = ref('')
const uploadTransferred = ref(0)
const uploadTotal = ref(0)
const uploadSpeed = ref(0)
let lastSpeedAt = 0
let lastSpeedBytes = 0
let unlistenTransfer: (() => void) | null = null
let remoteLogTimer: number | null = null

const uploadPercent = computed(() => {
  if (uploadTotal.value > 0) {
    return Math.min(100, Math.round((uploadTransferred.value / uploadTotal.value) * 100))
  }
  return 0
})

function formatSize(bytes: number) {
  if (!bytes || bytes < 0) return '0 B'
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`
}

function randomSecret() {
  return Math.random().toString(36).slice(2, 10) + Math.random().toString(36).slice(2, 8)
}

function defaultRemoteDir() {
  const norm = normalizeRemoteDir(props.remotePath)
  if (norm && norm !== '/www' && norm !== '/www/wwwroot') return norm
  const safeName = (props.siteName || 'app').trim()
  return `/www/wwwroot/${safeName}`
}

function buildInitialForm() {
  const existing = store.findForSite(effectiveProfileId.value, props.siteKind, props.siteName, props.remotePath)
  const saved = readCiWebhook()
  const fallbackUrl = defaultServerWebhookUrl(saved.port)
  if (existing) {
    return {
      kind: existing.kind,
      gitUrl: existing.gitUrl,
      branch: existing.branch || 'main',
      gitUser: existing.gitUser,
      gitToken: existing.gitToken,
      buildCmd: existing.buildCmd,
      artifact: existing.artifact,
      remotePath: existing.remotePath || defaultRemoteDir(),
      port: existing.port || props.port || '',
      deployScript: existing.deployScript,
      healthCheckUrl: existing.healthCheckUrl || '',
      rollbackScript: existing.rollbackScript || '',
      autoDeploy: existing.autoDeploy,
      webhook: existing.webhook,
      webhookUrl: existing.webhookUrl || fallbackUrl,
    }
  }
  const kind = ciKindFromSiteKind(props.siteKind)
  const defs = ciKindDefaults(kind)
  return {
    kind,
    gitUrl: '',
    branch: 'main',
    gitUser: '',
    gitToken: '',
    buildCmd: defs.buildCmd,
    artifact: defs.artifact,
    remotePath: defaultRemoteDir(),
    port: props.port || defs.port,
    deployScript: defs.deployScript,
    healthCheckUrl: '',
    rollbackScript: '',
    autoDeploy: true,
    webhook: false,
    webhookUrl: fallbackUrl,
  }
}

function reloadForm() {
  form.value = buildInitialForm()
  const cur = readCiWebhook()
  hook.value = {
    enabled: cur.enabled,
    port: String(cur.port),
    secret: cur.secret || randomSecret(),
    feishuUrl: cur.feishuUrl,
  }
}

watch(
  () => [effectiveProfileId.value, props.siteKind, props.siteName, props.remotePath] as const,
  () => reloadForm(),
)

watch(
  () => hook.value.port,
  (nextPort, oldPort) => {
    const oldDefault = defaultServerWebhookUrl(oldPort)
    const nextDefault = defaultServerWebhookUrl(nextPort)
    if (nextDefault && (!form.value.webhookUrl.trim() || form.value.webhookUrl.trim() === oldDefault)) {
      form.value.webhookUrl = nextDefault
    }
  },
)

const dirOptions = computed(() => {
  const set = new Set<string>()
  const def = defaultRemoteDir()
  if (def) set.add(def)
  for (const dir of remoteDirs.value) set.add(dir.replace(/\/+$/, ''))
  const current = form.value.remotePath.trim().replace(/\/+$/, '')
  if (current) set.add(current)
  return [...set].sort().map((path) => ({ label: path, value: path }))
})

function onKindChange(val: string | number | null) {
  const next = (val === 'java' || val === 'vue' || val === 'node' || val === 'go' || val === 'custom'
    ? val
    : 'custom') as CiKind
  form.value.kind = next
  if (!linkedJob.value) {
    const defs = ciKindDefaults(next)
    form.value.buildCmd = defs.buildCmd
    form.value.artifact = defs.artifact
    if (!props.port) form.value.port = defs.port
    form.value.deployScript = defs.deployScript
  }
}

function resetKindDefaults() {
  const defs = ciKindDefaults(form.value.kind)
  form.value.buildCmd = defs.buildCmd
  form.value.artifact = defs.artifact
  form.value.deployScript = defs.deployScript
  if (!form.value.port.trim() && defs.port) form.value.port = defs.port
  message.success('已恢复默认构建与部署脚本')
}

async function loadDirs() {
  if (!props.sessionId) {
    message.warning('当前未连接服务器')
    return
  }
  loadingDirs.value = true
  try {
    const out = await ftpExec(
      props.sessionId,
      "find /www/wwwroot -mindepth 1 -maxdepth 3 -type d ! -name '.*' 2>/dev/null | head -n 400",
      20,
    )
    remoteDirs.value = out
      .split('\n')
      .map((line) => line.trim())
      .filter((line) => line.startsWith('/www/wwwroot/'))
  } catch (e) {
    message.error(String(e))
  } finally {
    loadingDirs.value = false
  }
}

async function save(silent = false): Promise<CiJob | null> {
  const gitUrl = form.value.gitUrl.trim()
  if (!gitUrl) {
    message.warning('请填写 Git 仓库地址')
    return null
  }
  const remotePath = normalizeRemoteDir(form.value.remotePath) || defaultRemoteDir()
  if (remotePath === '/www' || remotePath === '/www/wwwroot') {
    message.warning('部署目录需要具体到项目文件夹，例如 /www/wwwroot/your-app')
    return null
  }
  const port = Number(hook.value.port) >= 1024 && Number(hook.value.port) <= 65535 ? Number(hook.value.port) : 8787
  if (!form.value.webhookUrl.trim()) {
    form.value.webhookUrl = defaultServerWebhookUrl(port)
  }
  const siteKey = `${props.siteKind}:${props.siteName}`
  const pid = effectiveProfileId.value
  try { healthUrl(form.value.healthCheckUrl) } catch {
    message.error('请输入有效的 HTTP(S) 健康检查地址')
    return null
  }
  const patch: Partial<CiJob> = {
    profileId: pid,
    siteKey,
    name: props.siteName || 'app',
    kind: form.value.kind,
    gitUrl,
    branch: form.value.branch.trim() || 'main',
    gitUser: form.value.gitUser.trim(),
    gitToken: form.value.gitToken,
    buildCmd: form.value.buildCmd,
    artifact: form.value.artifact.trim(),
    remotePath,
    port: form.value.port.trim(),
    deployScript: form.value.deployScript,
    healthCheckUrl: form.value.healthCheckUrl.trim(),
    rollbackScript: form.value.rollbackScript,
    autoDeploy: form.value.autoDeploy,
    webhook: form.value.webhook,
    webhookUrl: form.value.webhookUrl.trim(),
  }

  let saved: CiJob
  if (linkedJob.value) {
    saved = store.update(linkedJob.value.id, patch) || linkedJob.value
  } else {
    saved = store.add({
      ...patch,
      profileId: pid,
      name: props.siteName || 'app',
      kind: form.value.kind,
    })
  }

  const secret = hook.value.secret.trim().length >= 6 ? hook.value.secret.trim() : randomSecret()
  hook.value.secret = secret
  const profileJobs = store.listByProfile(pid)
  const anyProfileWebhook = profileJobs.some((j) => j.webhook && j.gitUrl.trim())
  const anyGlobalWebhook = store.jobs.some((j) => j.webhook && j.gitUrl.trim())

  const nextHookCfg = {
    enabled: form.value.webhook || anyGlobalWebhook,
    port,
    secret,
    feishuUrl: hook.value.feishuUrl.trim(),
    publicUrl: form.value.webhookUrl.trim(),
  }
  hook.value.enabled = nextHookCfg.enabled
  saveCiWebhook(nextHookCfg)

  // 同步部署到当前远端服务器，使服务器 IP / 域名 Webhook 直接可用
  if (props.sessionId) {
    syncingRemote.value = true
    try {
      if (anyProfileWebhook) {
        const remotePayload = buildRemoteWebhookPayload(profileJobs, port, secret, hook.value.feishuUrl.trim())
        const out = await ftpExec(props.sessionId, installRemoteWebhookCommand(remotePayload), 40)
        if (out.includes('xboard-git-webhook')) {
          hookMessage.value = `服务器 Webhook 服务已运行（端口 ${port}），请确保云服务器安全组已放行 ${port} 端口`
        } else {
          hookMessage.value = `已同步配置到服务器（端口 ${port}）`
        }
      } else {
        await ftpExec(props.sessionId, stopRemoteWebhookCommand(), 20)
        hookMessage.value = '服务器 Webhook 服务已关闭'
      }
    } catch (e) {
      hookMessage.value = `服务器 Webhook 同步失败：${e}`
      if (!silent) message.warning(`配置已保存，但远端 Webhook 同步失败：${e}`)
    } finally {
      syncingRemote.value = false
    }
  }

  // 同时保持本地 webhook 监听同步兼容
  void pushCiWebhook(nextHookCfg).catch(() => undefined)

  if (!silent) {
    message.success(
      form.value.webhook && props.sessionId
        ? `自动发版已保存并同步到服务器（端口 ${port}）`
        : '自动发版配置已保存',
    )
  }
  return saved
}

function useServerIpUrl() {
  const url = defaultServerWebhookUrl(hook.value.port)
  if (!url) {
    message.warning('未识别到当前服务器 IP')
    return
  }
  form.value.webhookUrl = url
}

async function fetchRemoteLog(quiet = false) {
  if (!props.sessionId || !linkedJob.value) return
  if (!quiet) loadingRemoteLog.value = true
  try {
    const out = await ftpExec(props.sessionId, readRemoteWebhookLogCommand(linkedJob.value.id), 15)
    const trimmed = out.trim()
    if (trimmed) remoteLogText.value = trimmed
    else if (!quiet) message.info('服务器暂无自动发版日志')
  } catch (e) {
    if (!quiet) message.error(`读取服务器日志失败：${e}`)
  } finally {
    loadingRemoteLog.value = false
  }
}

function stopRemoteLogPoll() {
  if (remoteLogTimer != null) {
    window.clearInterval(remoteLogTimer)
    remoteLogTimer = null
  }
}

function syncRemoteLogPoll() {
  stopRemoteLogPoll()
  if (liveRemoteLog.value && form.value.webhook && props.sessionId && linkedJob.value) {
    void fetchRemoteLog(true)
    remoteLogTimer = window.setInterval(() => {
      if (!isRunning.value) void fetchRemoteLog(true)
    }, 3000)
  }
}

async function testFeishu() {
  const url = hook.value.feishuUrl.trim()
  if (!url.startsWith('https://')) {
    message.warning('请填写 https 开头的飞书机器人地址')
    return
  }
  testingNotice.value = true
  try {
    const cur = readCiWebhook()
    saveCiWebhook({ ...cur, feishuUrl: url })
    await ciFeishuNotify({
      url,
      title: `自动发版通知已接通 · ${props.siteName}`,
      template: 'green',
      text: '**说明**\n构建开始、成功、失败与部署结果都会实时发送到当前群。',
    })
    message.success('测试通知已发送')
  } catch (e) {
    message.error(String(e))
  } finally {
    testingNotice.value = false
  }
}

async function copyText(text: string, label: string) {
  if (!text.trim()) {
    message.warning(`请先填写${label}`)
    return
  }
  await navigator.clipboard.writeText(text.trim())
  message.success(`已复制${label}`)
}

async function runNow() {
  const job = await save(true)
  if (!job) return
  if (job.autoDeploy && !props.sessionId) {
    message.warning('当前未连接服务器，本次仅在本机构建')
  }
  const result = await startCiJob(job)
  if (result === 'queued') message.info('已有任务在构建，本次已加入队列')
  else if (result === 'started') message.success('已开始构建发版')
  else message.error(result)
}

async function stopNow() {
  if (!linkedJob.value) return
  try {
    await ciCancel(linkedJob.value.id)
    message.info('已发送停止指令')
  } catch (e) {
    message.error(String(e))
  }
}

function removeJob() {
  if (!linkedJob.value) return
  store.remove(linkedJob.value.id)
  reloadForm()
  message.success('已清除该项目的自动发版配置')
}

function statusText(status?: CiJob['lastStatus']) {
  if (status === 'running') return '构建中'
  if (status === 'success') return '最近成功'
  if (status === 'fail') return '最近失败'
  return '未构建'
}

watch(isRunning, (running) => {
  if (!running) {
    uploading.value = false
    uploadTransferred.value = 0
    uploadTotal.value = 0
    uploadSpeed.value = 0
  }
})

watch(
  () => remoteLogText.value || linkedJob.value?.lastLog || '',
  () => {
    void nextTick(() => {
      if (logEl.value) logEl.value.scrollTop = logEl.value.scrollHeight
    })
  },
)

watch(
  () => [liveRemoteLog.value, form.value.webhook, props.sessionId, linkedJob.value?.id] as const,
  () => syncRemoteLogPoll(),
)

let paneDisposed = false

onMounted(async () => {
  ensureCiAuto()
  syncRemoteLogPoll()
  try {
    const status = await ciWebhookStatus()
    if (paneDisposed) return
    hookMessage.value = status.lastMessage
    if (status.running) hook.value.enabled = true
  } catch {
    /* ignore */
  }
  if (paneDisposed) return
  try {
    const fn = await listenSshTransfer((p) => {
      if (!isRunning.value || p.kind !== 'upload') return
      if (props.sessionId && p.session_id !== props.sessionId) return
      uploading.value = p.total <= 0 || p.transferred < p.total
      if (p.name) uploadName.value = p.name
      uploadTransferred.value = p.transferred
      uploadTotal.value = p.total
      const now = Date.now()
      const dt = (now - lastSpeedAt) / 1000
      if (lastSpeedAt === 0) {
        lastSpeedAt = now
        lastSpeedBytes = p.transferred
      } else if (dt >= 0.4) {
        const delta = Math.max(0, p.transferred - lastSpeedBytes)
        uploadSpeed.value = delta / dt
        lastSpeedAt = now
        lastSpeedBytes = p.transferred
      }
      if (p.total > 0 && p.transferred >= p.total) {
        lastSpeedAt = 0
        lastSpeedBytes = 0
      }
    })
    if (paneDisposed) {
      fn()
      return
    }
    unlistenTransfer = fn
  } catch {
    unlistenTransfer = null
  }
})

onActivated(() => {
  syncRemoteLogPoll()
})

onDeactivated(() => {
  stopRemoteLogPoll()
})

onUnmounted(() => {
  paneDisposed = true
  stopRemoteLogPoll()
  if (unlistenTransfer) {
    unlistenTransfer()
    unlistenTransfer = null
  }
})

defineExpose({ save })
</script>

<template>
  <div class="release-pane">
    <div class="top-bar">
      <div class="switch-box">
        <NSwitch v-model:value="form.webhook" />
        <div>
          <div class="switch-title">开启自动发版</div>
          <div class="switch-sub">Git 推送到指定分支时自动拉取、打包并发布到当前服务器</div>
        </div>
      </div>
      <div class="top-actions">
        <span class="status-tag" :class="linkedJob?.lastStatus || 'idle'">
          {{ statusText(linkedJob?.lastStatus) }}
        </span>
        <NButton size="small" type="primary" :disabled="isRunning" @click="runNow">立即发版</NButton>
        <NButton v-if="isRunning" size="small" type="error" @click="stopNow">停止</NButton>
      </div>
    </div>

    <div class="form-body">
      <div class="site-row">
        <label class="req">Git 地址</label>
        <NInput
          v-model:value="form.gitUrl"
          placeholder="https://gitee.com/user/repo.git 或 https://github.com/user/repo.git"
        />
      </div>

      <div class="site-row">
        <label class="req">分支</label>
        <NInput v-model:value="form.branch" placeholder="main / master" />
      </div>

      <div class="site-row">
        <label class="label-help">
          <span>Webhook URL</span>
          <button
            type="button"
            class="help-btn"
            title="查看 Gitee / GitLab / GitHub Webhook 配置说明"
            @click="showWebhookGuide = true"
          >
            <NIcon size="15"><HelpCircleOutline /></NIcon>
          </button>
        </label>
        <div>
          <div class="inline">
            <NInput
              v-model:value="form.webhookUrl"
              :placeholder="defaultServerWebhookUrl(hook.port) || 'http://服务器IP:8787/hooks/git 或 https://你的域名/hooks/git'"
              style="flex: 1"
            />
            <NButton v-if="serverHost && form.webhookUrl !== defaultServerWebhookUrl(hook.port)" size="small" @click="useServerIpUrl">用服务器IP</NButton>
            <NButton size="small" @click="copyText(form.webhookUrl || defaultServerWebhookUrl(hook.port), 'Webhook URL')">复制</NButton>
          </div>
          <p class="hint">
            默认使用当前服务器 IP（<code>{{ defaultServerWebhookUrl(hook.port) || `http://服务器IP:${hook.port || 8787}/hooks/git` }}</code>），也可改为已绑定域名；保存时会自动在服务器启动 Webhook 服务。
          </p>
        </div>
      </div>

      <div v-if="form.webhook" class="site-row">
        <label>Webhook 密钥</label>
        <div>
          <div class="inline">
            <NInput
              v-model:value="hook.secret"
              type="password"
              show-password-on="click"
              placeholder="至少 6 位，与 GitHub / Gitee Webhook 密码一致"
              style="flex: 1"
            />
            <NButton size="small" @click="copyText(hook.secret, 'Webhook 密钥')">复制</NButton>
          </div>
          <p v-if="hookMessage" class="hint status-msg">{{ hookMessage }}</p>
        </div>
      </div>

      <div class="site-row">
        <label>通知 Webhook</label>
        <div class="inline">
          <NInput
            v-model:value="hook.feishuUrl"
            placeholder="可选：飞书机器人 Webhook（https://open.feishu.cn/open-apis/bot/v2/hook/...）"
            style="flex: 1"
          />
          <NButton size="small" :loading="testingNotice" @click="testFeishu">测试</NButton>
        </div>
      </div>
    </div>

    <div class="adv-bar">
      <button type="button" class="link" @click="showAdvanced = !showAdvanced">
        {{ showAdvanced ? '▾ 收起高级配置（私有仓库 / 构建命令 / 部署脚本）' : '▸ 高级配置（私有仓库 / 构建命令 / 部署脚本）' }}
      </button>
      <div class="inline">
        <button v-if="showAdvanced" type="button" class="link" @click="resetKindDefaults">恢复默认脚本</button>
        <button v-if="linkedJob" type="button" class="link danger" @click="removeJob">清除配置</button>
      </div>
    </div>

    <div v-if="showAdvanced" class="adv-box">
      <div class="site-row">
        <label>私有仓库</label>
        <div class="grid-2">
          <NInput v-model:value="form.gitUser" placeholder="用户名（公开仓库留空）" />
          <NInput
            v-model:value="form.gitToken"
            type="password"
            show-password-on="click"
            placeholder="访问令牌或密码"
          />
        </div>
      </div>
      <div class="site-row">
        <label>类型与端口</label>
        <div class="grid-3">
          <NSelect :value="form.kind" :options="kinds" @update:value="onKindChange" />
          <NInput v-model:value="form.port" placeholder="服务端口（如 8080）" />
          <NInput v-model:value="hook.port" placeholder="监听端口 8787" />
        </div>
      </div>
      <div class="site-row">
        <label>构建命令</label>
        <NInput
          v-model:value="form.buildCmd"
          type="textarea"
          :autosize="{ minRows: 2, maxRows: 3 }"
          placeholder="如 mvn -q -DskipTests package 或 npm install && npm run build"
        />
      </div>
      <div class="site-row">
        <label>产物路径</label>
        <NInput v-model:value="form.artifact" placeholder="Java 填 target/*.jar，前端填 dist" />
      </div>
      <div class="site-row">
        <label>部署目录</label>
        <div class="inline">
          <NSelect
            v-model:value="form.remotePath"
            filterable
            tag
            :options="dirOptions"
            :loading="loadingDirs"
            placeholder="/www/wwwroot/your-app"
            style="flex: 1"
          />
          <NButton size="small" :loading="loadingDirs" @click="loadDirs">读取目录</NButton>
        </div>
      </div>
      <div class="site-row">
        <label>部署脚本</label>
        <div>
          <NInput
            v-model:value="form.deployScript"
            type="textarea"
            :autosize="{ minRows: 4, maxRows: 8 }"
          />
          <div style="margin-top: 8px">
            <NCheckbox v-model:checked="form.autoDeploy">构建成功后自动上传产物并执行部署脚本</NCheckbox>
          </div>
        </div>
      </div>
      <div class="site-row">
        <label>健康检查</label>
        <NInput v-model:value="form.healthCheckUrl" placeholder="可选，服务器可访问的 HTTP(S) 地址，返回 2xx 为成功" />
      </div>
      <div class="site-row">
        <label>回滚脚本</label>
        <NInput v-model:value="form.rollbackScript" type="textarea" :autosize="{ minRows: 2, maxRows: 6 }"
          placeholder="可选，部署脚本或检查失败后执行。请在部署前保留上一版本。" />
      </div>
    </div>

    <div class="log-box">
      <div class="log-head-row">
        <span class="log-head">最近构建日志</span>
        <div v-if="linkedJob && sessionId" class="inline">
          <NCheckbox v-model:checked="liveRemoteLog" size="small">实时刷新</NCheckbox>
          <button
            type="button"
            class="link"
            :disabled="loadingRemoteLog"
            @click="fetchRemoteLog(false)"
          >{{ loadingRemoteLog ? '读取中…' : '刷新服务器日志' }}</button>
        </div>
      </div>
      <div v-if="uploading && isRunning" class="upload-progress">
        <div class="upload-meta">
          <span class="upload-name" :title="uploadName">正在上传产物 {{ uploadName || '' }}</span>
          <span class="upload-stats">
            <template v-if="uploadTotal > 0">{{ formatSize(uploadTransferred) }} / {{ formatSize(uploadTotal) }}</template>
            <template v-if="uploadSpeed > 0"> · {{ formatSize(uploadSpeed) }}/s</template>
            <strong> {{ uploadPercent }}%</strong>
          </span>
        </div>
        <NProgress
          type="line"
          :percentage="uploadPercent"
          :processing="uploadPercent < 100"
          :show-indicator="false"
          :height="6"
        />
      </div>
      <pre ref="logEl" class="log">{{ remoteLogText || linkedJob?.lastLog || '暂无构建日志。保存后可点击「立即发版」测试，或等待推送自动触发。' }}</pre>
    </div>

    <NModal v-model:show="showWebhookGuide" preset="card" title="Webhook 配置说明" style="width: 620px">
      <div class="guide">
        <div class="guide-tabs">
          <button type="button" :class="{ on: guideTab === 'gitee' }" @click="guideTab = 'gitee'">Gitee（码云）</button>
          <button type="button" :class="{ on: guideTab === 'gitlab' }" @click="guideTab = 'gitlab'">GitLab</button>
          <button type="button" :class="{ on: guideTab === 'github' }" @click="guideTab = 'github'">GitHub</button>
        </div>

        <div class="guide-quick">
          <div>
            <span class="k">回调地址</span>
            <code>{{ form.webhookUrl.trim() || defaultServerWebhookUrl(hook.port) || 'http://服务器IP:8787/hooks/git' }}</code>
            <button
              type="button"
              class="link"
              @click="copyText(form.webhookUrl.trim() || defaultServerWebhookUrl(hook.port), 'Webhook URL')"
            >复制</button>
          </div>
          <div>
            <span class="k">密钥 Secret</span>
            <code>{{ hook.secret }}</code>
            <button type="button" class="link" @click="copyText(hook.secret, 'Webhook 密钥')">复制</button>
          </div>
        </div>

        <ol v-if="guideTab === 'gitee'" class="guide-steps">
          <li>打开仓库 → <strong>管理</strong> → <strong>WebHooks</strong> → <strong>添加 webHook</strong>。</li>
          <li><strong>URL</strong>：填写上方公网回调地址（以 <code>/hooks/git</code> 结尾）。</li>
          <li><strong>WebHook 密码 / 签名密钥</strong>：选择「<strong>WebHook 密码</strong>」，填入上方密钥（请求头 <code>X-Gitee-Token</code>）。</li>
          <li><strong>选择事件</strong>：勾选 <strong>Push</strong>，点击「添加」并可点击「测试」验证连通。</li>
        </ol>

        <ol v-else-if="guideTab === 'gitlab'" class="guide-steps">
          <li>打开项目 → <strong>Settings</strong> → <strong>Webhooks</strong> → <strong>Add new webhook</strong>。</li>
          <li><strong>URL</strong>：填写上方公网回调地址（以 <code>/hooks/git</code> 结尾）。</li>
          <li><strong>Secret token</strong>：填入上方密钥（请求头 <code>X-Gitlab-Token</code>）。</li>
          <li><strong>Trigger</strong>：勾选 <strong>Push events</strong>（可限定分支为 <code>{{ form.branch || 'main' }}</code>），保存后可点 Test → Push events 验证。</li>
        </ol>

        <ol v-else class="guide-steps">
          <li>打开仓库 → <strong>Settings</strong> → <strong>Webhooks</strong> → <strong>Add webhook</strong>。</li>
          <li><strong>Payload URL</strong>：填写上方公网回调地址（以 <code>/hooks/git</code> 结尾）。</li>
          <li><strong>Content type</strong>：必须选择 <code>application/json</code>。</li>
          <li><strong>Secret</strong>：填入上方密钥（请求头 <code>X-Hub-Signature-256</code>）。</li>
          <li><strong>Which events</strong>：选择 <strong>Just the push event</strong>，勾选 Active 后保存。</li>
        </ol>

        <p class="guide-note">
          <strong>服务器 IP 方式</strong>：直接使用 <code>{{ defaultServerWebhookUrl(hook.port) || `http://服务器IP:${hook.port || 8787}/hooks/git` }}</code>，并在云服务器安全组放行 <code>{{ hook.port || 8787 }}</code> 端口即可。<br />
          <strong>域名方式</strong>：在 Nginx 中将 <code>location /hooks/git</code> 反向代理到 <code>http://127.0.0.1:{{ hook.port || 8787 }}</code>，再把 <code>https://你的域名/hooks/git</code> 填入上方 Webhook URL。
        </p>
      </div>
    </NModal>
  </div>
</template>

<style scoped>
.release-pane {
  display: flex;
  flex-direction: column;
  gap: 12px;
  font-size: 13px;
}
.top-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 14px;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  background: var(--xb-surface);
}
.switch-box {
  display: flex;
  align-items: center;
  gap: 12px;
}
.switch-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--xb-text);
}
.switch-sub {
  font-size: 12px;
  color: var(--xb-text-muted);
  margin-top: 2px;
}
.top-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}
.status-tag {
  font-size: 12px;
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--xb-bg, #f4f4f5);
  color: var(--xb-text-muted);
}
.status-tag.running { color: var(--xb-primary); background: var(--xb-primary-soft); }
.status-tag.success { color: #16a34a; background: rgba(22, 163, 74, 0.12); }
.status-tag.fail { color: #d03050; background: rgba(208, 48, 80, 0.12); }
.form-body {
  display: flex;
  flex-direction: column;
}
.site-row {
  display: grid;
  grid-template-columns: 96px 1fr;
  gap: 10px;
  align-items: start;
  margin-bottom: 12px;
}
.site-row > label {
  padding-top: 6px;
  color: var(--xb-text-secondary);
}
.label-help {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.help-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  background: transparent;
  color: var(--xb-text-muted);
  cursor: pointer;
  padding: 0;
  line-height: 1;
}
.help-btn:hover {
  color: var(--xb-primary);
}
.guide {
  display: flex;
  flex-direction: column;
  gap: 12px;
  font-size: 13px;
}
.guide-tabs {
  display: flex;
  gap: 8px;
  border-bottom: 1px solid var(--xb-border);
  padding-bottom: 8px;
}
.guide-tabs button {
  border: 1px solid var(--xb-border);
  background: transparent;
  color: var(--xb-text-secondary);
  padding: 4px 12px;
  border-radius: 6px;
  font-size: 12px;
  cursor: pointer;
}
.guide-tabs button.on {
  border-color: transparent;
  background: var(--xb-primary);
  color: #fff;
  font-weight: 500;
}
.guide-quick {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 10px 12px;
  border-radius: 8px;
  background: var(--xb-surface);
  border: 1px solid var(--xb-border);
  font-size: 12px;
}
.guide-quick > div {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.guide-quick .k {
  color: var(--xb-text-muted);
  min-width: 68px;
}
.guide-quick code,
.guide-steps code,
.guide-note code {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12px;
  padding: 1px 5px;
  border-radius: 4px;
  background: var(--xb-bg, rgba(128, 128, 128, 0.12));
}
.guide-steps {
  margin: 0;
  padding-left: 20px;
  line-height: 1.9;
  color: var(--xb-text);
}
.guide-note {
  margin: 0;
  padding: 8px 10px;
  border-radius: 6px;
  background: var(--xb-primary-soft);
  color: var(--xb-text-secondary);
  font-size: 12px;
  line-height: 1.6;
}
.req::before {
  content: '*';
  color: #d03050;
  margin-right: 4px;
}
.grid-2 {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
}
.grid-3 {
  display: grid;
  grid-template-columns: 1fr 1fr 1fr;
  gap: 8px;
}
.inline {
  display: flex;
  align-items: center;
  gap: 8px;
}
.hint {
  margin: 6px 0 0;
  font-size: 12px;
  line-height: 1.5;
  color: var(--xb-text-muted);
}
.status-msg {
  color: var(--xb-primary);
}
.adv-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-top: 2px;
}
.adv-box {
  padding: 12px 12px 2px;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  background: var(--xb-surface);
}
.link {
  border: none;
  background: transparent;
  color: var(--xb-primary);
  cursor: pointer;
  padding: 0;
  font-size: 12px;
}
.link.danger {
  color: #d03050;
}
.log-head-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;
}
.log-head {
  font-size: 12px;
  color: var(--xb-text-secondary);
}
.upload-progress {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-bottom: 8px;
  padding: 8px 10px;
  border: 1px solid var(--xb-border);
  border-radius: 6px;
  background: var(--xb-surface);
  font-size: 12px;
}
.upload-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.upload-name {
  color: var(--xb-text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.upload-stats {
  color: var(--xb-text-muted);
  flex-shrink: 0;
}
.upload-stats strong {
  color: var(--xb-primary);
}
.log {
  margin: 0;
  max-height: 180px;
  overflow: auto;
  padding: 10px 12px;
  background: #1e1e1e;
  color: #d4d4d4;
  border-radius: 6px;
  font-size: 12px;
  line-height: 1.45;
  white-space: pre-wrap;
  word-break: break-all;
}
</style>
