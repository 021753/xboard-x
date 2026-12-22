<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { NButton, NInput, NModal, NSelect, NSpin, useMessage } from 'naive-ui'
import OpsEmpty from '@/components/ftp/OpsEmpty.vue'
import { lucideIcon } from '@/components/icons/lucideIcons'
import { api } from '@/api'
import {
  composeProject,
  dockerActionCommand,
  dockerComposeFileCommand,
  dockerInspectCommand,
  dockerLogsCommand,
  parseDockerExec,
  dockerPullCommand,
  dockerPushCommand,
  dockerPruneImagesCommand,
  dockerRestartDaemonCommand,
  dockerRmiCommand,
  dockerSnapshotCommand,
  explainDockerError,
  imageRef,
  inspectFields,
  parseDockerSnapshot,
  prettyInspect,
  statusTone,
  type DockerContainer,
  type DockerImage,
  type DockerKind,
  type DockerSnapshot,
} from '@/utils/remoteDocker'

const props = defineProps<{
  sessionId: string
  connected: boolean
}>()

const message = useMessage()
const loading = ref(false)
const busy = ref('')
const query = ref('')
const kind = ref<DockerKind>('containers')
const selected = ref('')
const snapshot = ref<DockerSnapshot>({
  available: true,
  version: '',
  containers: [],
  images: [],
  volumes: [],
  networks: [],
})
const inspectOpen = ref(false)
const inspectTitle = ref('')
const inspectRows = ref<{ label: string; value: string }[]>([])
const inspectRaw = ref('')
const showRaw = ref(false)
const logOpen = ref(false)
const logText = ref('')
const composeOpen = ref(false)
const composeText = ref('')
const composeName = ref('')
const pullOpen = ref(false)
const pullName = ref('nginx:latest')
const pullLog = ref('')
const pushOpen = ref(false)
const pushImage = ref('')
const pushRemote = ref('')
const pushLog = ref('')
const fixOpen = ref(false)
const fixMessage = ref('')
const fixDetail = ref('')
const pendingStart = ref<DockerContainer | null>(null)
const COMMON_PULLS = ['nginx:latest', 'mysql:8.0', 'redis:latest', 'postgres:16']
const imageOptions = computed(() => {
  const names = new Set<string>()
  for (const img of snapshot.value.images) {
    const ref = imageRef(img)
    if (ref && !ref.includes('<none>')) names.add(ref)
  }
  return [...names].map((value) => ({ label: value, value }))
})
const pullOptions = computed(() => {
  const names = new Set(COMMON_PULLS)
  for (const opt of imageOptions.value) names.add(opt.value)
  return [...names].map((value) => ({ label: value, value }))
})

const treeOpen = ref<Record<string, boolean>>({ containers: true, images: true, volumes: true, networks: true })

const projects = computed(() => {
  const map = new Map<string, DockerContainer[]>()
  for (const item of snapshot.value.containers) {
    const key = composeProject(item) || ''
    const list = map.get(key) || []
    list.push(item)
    map.set(key, list)
  }
  return [...map.entries()].sort((a, b) => {
    if (!a[0]) return 1
    if (!b[0]) return -1
    return a[0].localeCompare(b[0])
  })
})

const filteredContainers = computed(() => {
  const q = query.value.trim().toLowerCase()
  let rows = snapshot.value.containers
  if (selected.value.startsWith('proj:')) {
    const name = selected.value.slice(5)
    rows = rows.filter((c) => composeProject(c) === name)
  } else if (selected.value.startsWith('ct:')) {
    rows = rows.filter((c) => c.id === selected.value.slice(3) || c.name === selected.value.slice(3))
  }
  if (!q) return rows
  return rows.filter((c) => `${c.name} ${c.image} ${c.status} ${c.ports}`.toLowerCase().includes(q))
})

const filteredImages = computed(() => {
  const q = query.value.trim().toLowerCase()
  const rows = snapshot.value.images
  if (!q) return rows
  return rows.filter((i) => `${i.repository} ${i.tag} ${i.id}`.toLowerCase().includes(q))
})

const filteredVolumes = computed(() => {
  const q = query.value.trim().toLowerCase()
  const rows = snapshot.value.volumes
  if (!q) return rows
  return rows.filter((v) => `${v.name} ${v.mountpoint}`.toLowerCase().includes(q))
})

const filteredNetworks = computed(() => {
  const q = query.value.trim().toLowerCase()
  const rows = snapshot.value.networks
  if (!q) return rows
  return rows.filter((n) => `${n.name} ${n.driver} ${n.id}`.toLowerCase().includes(q))
})

async function exec(command: string, timeoutSecs = 22) {
  if (!props.sessionId) throw new Error('请先连接服务器')
  return api.ftpExec(props.sessionId, command, timeoutSecs)
}

let refreshSeq = 0

async function refresh() {
  if (!props.connected || !props.sessionId) return
  const seq = ++refreshSeq
  const sid = props.sessionId
  loading.value = true
  try {
    const raw = await api.ftpExec(sid, dockerSnapshotCommand(), 22)
    if (seq !== refreshSeq || sid !== props.sessionId) return
    snapshot.value = parseDockerSnapshot(raw)
    if (!snapshot.value.available) message.warning(snapshot.value.error || '未检测到 Docker')
  } catch (e) {
    if (seq !== refreshSeq || sid !== props.sessionId) return
    message.error(String(e).replace(/^Error:\s*/, ''))
  } finally {
    if (seq === refreshSeq) loading.value = false
  }
}

watch(
  () => [props.connected, props.sessionId] as const,
  ([ok, sid]) => {
    if (ok && sid) void refresh()
  },
  { immediate: true },
)

function selectKind(next: DockerKind) {
  kind.value = next
  selected.value = next
}

function selectContainer(item: DockerContainer) {
  kind.value = 'containers'
  selected.value = `ct:${item.id}`
}

function isRunning(item: DockerContainer) {
  const s = `${item.state} ${item.status}`.toLowerCase()
  return s.includes('running') || s.includes('up')
}

function isPaused(item: DockerContainer) {
  return `${item.state} ${item.status}`.toLowerCase().includes('pause')
}

function actionTarget(item: DockerContainer) {
  return item.name || item.id
}

async function runAction(action: 'start' | 'stop' | 'restart' | 'pause' | 'unpause' | 'kill' | 'rm', item: DockerContainer) {
  const target = actionTarget(item)
  busy.value = `${action}:${item.id}`
  try {
    const parsed = parseDockerExec(await exec(dockerActionCommand(action, target)))
    if (parsed.exitCode !== 0) {
      throw new Error(parsed.output || `操作失败 (exit ${parsed.exitCode})`)
    }
    if ((action === 'start' || action === 'restart' || action === 'unpause') && parsed.status && !parsed.running) {
      let detail = parsed.error || parsed.output
      if (!detail) {
        try {
          detail = (await exec(dockerLogsCommand(target))).trim().split('\n').slice(-12).join('\n')
        } catch {
          detail = ''
        }
      }
      throw new Error(
        `容器未能保持运行（${parsed.status}，exit ${parsed.containerExit || '?'}）${detail ? `\n${detail}` : ''}`,
      )
    }
    message.success(action === 'start' ? '已启动' : action === 'restart' ? '已重启' : '已执行')
    await refresh()
  } catch (e) {
    const explained = explainDockerError(String(e))
    if (explained.iptables && (action === 'start' || action === 'restart')) {
      pendingStart.value = item
      fixMessage.value = explained.message
      fixDetail.value = explained.detail
      fixOpen.value = true
    } else {
      message.error(explained.message, { duration: 8000 })
    }
    await refresh()
  } finally {
    busy.value = ''
  }
}

async function openInspect(id: string, title: string) {
  busy.value = `inspect:${id}`
  try {
    const raw = await exec(dockerInspectCommand(id))
    inspectTitle.value = title
    inspectRaw.value = prettyInspect(raw)
    inspectRows.value = inspectFields(raw)
    showRaw.value = false
    inspectOpen.value = true
  } catch (e) {
    message.error(String(e).replace(/^Error:\s*/, ''))
  } finally {
    busy.value = ''
  }
}

async function openLogs(id: string, title: string) {
  busy.value = `logs:${id}`
  try {
    logText.value = await exec(dockerLogsCommand(id))
    inspectTitle.value = title
    logOpen.value = true
  } catch (e) {
    message.error(String(e).replace(/^Error:\s*/, ''))
  } finally {
    busy.value = ''
  }
}

async function openCompose(item: DockerContainer) {
  busy.value = `compose:${item.id}`
  try {
    const out = await exec(dockerComposeFileCommand(item.id))
    const idx = out.indexOf('XB_FILE')
    if (idx < 0) {
      message.info('没有找到 Compose 文件')
      return
    }
    const [path, ...rest] = out.split('XB_FILE')
    composeName.value = `${item.name}  ·  ${path.trim()}`
    composeText.value = rest.join('XB_FILE').replace(/^\n/, '')
    composeOpen.value = true
  } catch (e) {
    message.error(String(e).replace(/^Error:\s*/, ''))
  } finally {
    busy.value = ''
  }
}

function openPull() {
  pullLog.value = ''
  pullOpen.value = true
}

function openPush(item?: DockerImage) {
  pushLog.value = ''
  pushRemote.value = ''
  pushImage.value = item ? imageRef(item) : imageOptions.value[0]?.value || ''
  pushOpen.value = true
}

async function pullImage() {
  const name = String(pullName.value || '').trim()
  if (!name) return
  busy.value = 'pull'
  pullLog.value = '正在拉取…'
  try {
    pullLog.value = await exec(dockerPullCommand(name), 180)
    message.success('拉取完成')
    await refresh()
  } catch (e) {
    pullLog.value = String(e)
    message.error('拉取超时或失败，可在镜像列表刷新后重试')
  } finally {
    busy.value = ''
  }
}

async function pushImageNow() {
  const src = String(pushImage.value || '').trim()
  if (!src) return
  busy.value = 'push'
  pushLog.value = '正在推送…'
  try {
    pushLog.value = await exec(dockerPushCommand(src, pushRemote.value), 180)
    message.success('推送完成')
  } catch (e) {
    pushLog.value = String(e)
    message.error('推送超时或失败，请确认已 docker login')
  } finally {
    busy.value = ''
  }
}

async function pruneImages() {
  if (!window.confirm('清除未被容器使用的镜像？此操作不可恢复。')) return
  busy.value = 'prune'
  try {
    const out = await exec(dockerPruneImagesCommand(), 60)
    message.success(out.trim() || '已清理未使用镜像')
    await refresh()
  } catch (e) {
    message.error(String(e).replace(/^Error:\s*/, ''))
  } finally {
    busy.value = ''
  }
}

async function repairDockerNet() {
  busy.value = 'fix-net'
  try {
    const out = await exec(dockerRestartDaemonCommand(), 60)
    if (out.includes('XB_FAIL')) {
      message.error(out.replace('XB_FAIL', '').trim() || '修复失败')
      return
    }
    message.success('Docker 服务已重启')
    fixOpen.value = false
    await refresh()
    const item = pendingStart.value
    pendingStart.value = null
    if (item) await runAction('start', item)
  } catch (e) {
    message.error(String(e).replace(/^Error:\s*/, ''))
  } finally {
    busy.value = ''
  }
}

async function removeImage(item: DockerImage) {
  busy.value = `rmi:${item.id}`
  try {
    await exec(dockerRmiCommand(item.id))
    message.success('已删除镜像')
    await refresh()
  } catch (e) {
    message.error(String(e).replace(/^Error:\s*/, ''))
  } finally {
    busy.value = ''
  }
}

function shortId(id: string) {
  return id.replace(/^sha256:/, '').slice(0, 12)
}

const DockIcon = {
  props: { name: { type: String, required: true }, color: { type: String, default: 'currentColor' }, size: { type: Number, default: 14 } },
  setup(p: { name: string; color: string; size: number }) {
    return () => lucideIcon(p.name, p.color, p.size)
  },
}
</script>

<template>
  <div class="docker-panel">
    <OpsEmpty v-if="!connected" kind="docker" title="Docker 管理" description="双击左侧连接，查看容器、镜像、存储卷和网络" />
    <template v-else>
      <aside class="dock-nav">
        <button type="button" class="nav-root" :class="{ on: kind === 'containers' }" @click="selectKind('containers')">
          <DockIcon name="box" color="#3b82f6" />
          <span>Containers <small>容器</small></span>
          <em>{{ snapshot.containers.length }}</em>
        </button>
        <div v-if="treeOpen.containers" class="nav-children">
          <template v-for="[name, list] in projects" :key="name || '_none'">
            <button
              v-if="name"
              type="button"
              class="nav-item group"
              :class="{ on: selected === `proj:${name}` }"
              @click="kind = 'containers'; selected = `proj:${name}`"
            >
              <DockIcon name="folder" color="#f59e0b" />
              <span>{{ name }}</span>
              <em>{{ list.length }}</em>
            </button>
            <button
              v-for="item in list"
              :key="item.id"
              type="button"
              class="nav-item"
              :class="{ on: selected === `ct:${item.id}`, child: !!name }"
              @click="selectContainer(item)"
            >
              <DockIcon name="box" color="#2496ed" :size="13" />
              <span>{{ item.name }}</span>
            </button>
          </template>
        </div>
        <button type="button" class="nav-root" :class="{ on: kind === 'images' }" @click="selectKind('images')">
          <DockIcon name="layers" color="#06b6d4" />
          <span>Images <small>镜像</small></span>
          <em>{{ snapshot.images.length }}</em>
        </button>
        <div v-if="kind === 'images'" class="nav-children">
          <button
            v-for="item in snapshot.images"
            :key="item.id"
            type="button"
            class="nav-item"
            :class="{ on: selected === `im:${item.id}` }"
            @click="selected = `im:${item.id}`"
          >
            <DockIcon name="layers" color="#22d3ee" :size="13" />
            <span>{{ imageRef(item) }}</span>
          </button>
        </div>
        <button type="button" class="nav-root" :class="{ on: kind === 'volumes' }" @click="selectKind('volumes')">
          <DockIcon name="hard-drive" color="#fb923c" />
          <span>Volumes <small>数据卷</small></span>
          <em>{{ snapshot.volumes.length }}</em>
        </button>
        <div v-if="kind === 'volumes'" class="nav-children">
          <button
            v-for="item in snapshot.volumes"
            :key="item.name"
            type="button"
            class="nav-item"
            :class="{ on: selected === `vol:${item.name}` }"
            @click="selected = `vol:${item.name}`"
          >
            <DockIcon name="hard-drive" color="#fdba74" :size="13" />
            <span>{{ item.name }}</span>
          </button>
        </div>
        <button type="button" class="nav-root" :class="{ on: kind === 'networks' }" @click="selectKind('networks')">
          <DockIcon name="network" color="#22c55e" />
          <span>Networks <small>网络</small></span>
          <em>{{ snapshot.networks.length }}</em>
        </button>
        <div v-if="kind === 'networks'" class="nav-children">
          <button
            v-for="item in snapshot.networks"
            :key="item.id"
            type="button"
            class="nav-item"
            :class="{ on: selected === `net:${item.id}` }"
            @click="selected = `net:${item.id}`"
          >
            <DockIcon name="network" color="#4ade80" :size="13" />
            <span>{{ item.name }}</span>
          </button>
        </div>
      </aside>

      <div class="dock-main">
        <div class="dock-toolbar">
          <NButton v-if="kind !== 'images'" size="small" @click="kind = 'containers'; selected = 'containers'">列表</NButton>
          <NButton size="small" :loading="loading" @click="refresh">刷新</NButton>
          <NButton v-if="kind === 'images'" size="small" @click="openPush()">推送镜像</NButton>
          <NButton size="small" type="primary" @click="openPull">拉取镜像</NButton>
          <NButton v-if="kind === 'images'" size="small" :loading="busy === 'prune'" @click="pruneImages">清除未使用</NButton>
          <span class="meta">{{ snapshot.version ? `Docker ${snapshot.version}` : '远程 Docker' }}</span>
          <div class="spacer" />
          <NInput v-model:value="query" size="small" clearable placeholder="搜索名称、镜像、端口" class="dock-search" />
        </div>

        <NSpin :show="loading" class="dock-spin">
          <div v-if="!snapshot.available" class="empty-hint compact">{{ snapshot.error }}</div>

          <div v-else-if="kind === 'containers'" class="table">
            <div class="head c-grid">
              <span>名称</span><span class="col-id">ID</span><span>镜像</span><span>状态</span><span class="col-ip">IP</span><span>端口</span><span>运行状态</span><span class="col-created">创建时间</span><span class="col-ops">操作</span>
            </div>
            <div v-if="!filteredContainers.length" class="empty-hint compact">没有容器</div>
            <div v-for="item in filteredContainers" :key="item.id" class="row c-grid">
              <button type="button" class="name" :title="item.name" @click="openInspect(item.id, item.name)">{{ item.name }}</button>
              <span class="mono col-id" :title="item.id">{{ shortId(item.id) }}</span>
              <span class="muted" :title="item.image">{{ item.image }}</span>
              <span class="badge" :class="statusTone(item.state, item.status)">{{ item.state || item.status }}</span>
              <span class="muted col-ip">-</span>
              <span class="muted" :title="item.ports">{{ item.ports || '-' }}</span>
              <span class="muted" :title="item.status">{{ item.status }}</span>
              <span class="muted col-created" :title="item.created">{{ item.created }}</span>
              <span class="ops col-ops">
                <button type="button" title="Compose" :disabled="!!busy" @click="openCompose(item)">
                  <DockIcon name="file-code" :size="15" />
                </button>
                <button
                  type="button"
                  :title="isPaused(item) ? '继续' : '暂停'"
                  :disabled="!!busy || (!isPaused(item) && !isRunning(item))"
                  @click="runAction(isPaused(item) ? 'unpause' : 'pause', item)"
                >
                  <DockIcon :name="isPaused(item) ? 'play' : 'pause'" :size="15" />
                </button>
                <button type="button" title="重启" :disabled="!!busy" @click="runAction('restart', item)">
                  <DockIcon name="refresh-cw" :size="15" />
                </button>
                <button
                  type="button"
                  class="danger"
                  :title="isRunning(item) || isPaused(item) ? '停止' : '删除'"
                  :disabled="!!busy"
                  @click="runAction(isRunning(item) || isPaused(item) ? 'stop' : 'rm', item)"
                >
                  <DockIcon :name="isRunning(item) || isPaused(item) ? 'square' : 'trash-2'" :size="15" />
                </button>
                <button type="button" title="日志" :disabled="!!busy" @click="openLogs(item.id, item.name)">
                  <DockIcon name="scroll-text" :size="15" />
                </button>
                <button
                  type="button"
                  class="start"
                  title="启动"
                  :disabled="!!busy || isRunning(item)"
                  @click="runAction('start', item)"
                >
                  <DockIcon name="play" :size="15" />
                </button>
              </span>
            </div>
          </div>

          <div v-else-if="kind === 'images'" class="table">
            <div class="head i-grid">
              <span>名称</span><span>Id</span><span>关联容器</span><span>镜像大小</span><span>创建时间</span><span>操作</span>
            </div>
            <div v-if="!filteredImages.length" class="empty-hint compact">没有镜像</div>
            <div v-for="item in filteredImages" :key="item.id" class="row i-grid">
              <button type="button" class="name" @click="openInspect(item.id, imageRef(item))">{{ imageRef(item) }}</button>
              <span class="mono" :title="item.id">{{ shortId(item.id) }}</span>
              <span>{{ item.containers || '-' }}</span>
              <span>{{ item.size || '-' }}</span>
              <span class="muted">{{ item.created }}</span>
              <span class="ops">
                <button type="button" title="推送" :disabled="!!busy" @click="openPush(item)">
                  <DockIcon name="upload" :size="14" />
                </button>
                <button type="button" title="检查" @click="openInspect(item.id, imageRef(item))">
                  <DockIcon name="eye" :size="14" />
                </button>
                <button type="button" class="danger" title="删除" :disabled="!!busy" @click="removeImage(item)">
                  <DockIcon name="trash-2" :size="14" />
                </button>
              </span>
            </div>
          </div>

          <div v-else-if="kind === 'volumes'" class="table">
            <div class="head v-grid">
              <span>名称</span><span>挂载点</span><span>Driver</span><span>Scope</span><span>创建时间</span>
            </div>
            <div v-if="!filteredVolumes.length" class="empty-hint compact">没有数据卷</div>
            <div v-for="item in filteredVolumes" :key="item.name" class="row v-grid">
              <span class="name">{{ item.name }}</span>
              <span class="muted" :title="item.mountpoint">{{ item.mountpoint }}</span>
              <span>{{ item.driver }}</span>
              <span>{{ item.scope }}</span>
              <span class="muted">{{ item.created || '-' }}</span>
            </div>
          </div>

          <div v-else class="table">
            <div class="head n-grid">
              <span>名称</span><span>Id</span><span>Driver</span><span>Scope</span><span>IPv6</span><span>创建时间</span>
            </div>
            <div v-if="!filteredNetworks.length" class="empty-hint compact">没有网络</div>
            <div v-for="item in filteredNetworks" :key="item.id" class="row n-grid">
              <span class="name">{{ item.name }}</span>
              <span class="mono">{{ shortId(item.id) }}</span>
              <span>{{ item.driver }}</span>
              <span>{{ item.scope }}</span>
              <span>{{ item.ipv6 || 'No' }}</span>
              <span class="muted">{{ item.created || '-' }}</span>
            </div>
          </div>
        </NSpin>
      </div>
    </template>

    <NModal v-model:show="inspectOpen" preset="card" :title="inspectTitle" style="width: min(920px, 92vw)">
      <div class="inspect">
        <div class="inspect-toolbar">
          <NButton size="tiny" @click="showRaw = !showRaw">{{ showRaw ? '概览' : 'Inspect' }}</NButton>
        </div>
        <pre v-if="showRaw" class="code">{{ inspectRaw }}</pre>
        <div v-else class="kv">
          <div v-for="row in inspectRows" :key="row.label" class="kv-row">
            <label>{{ row.label }}</label>
            <span>{{ row.value }}</span>
          </div>
        </div>
      </div>
    </NModal>

    <NModal v-model:show="logOpen" preset="card" :title="`${inspectTitle} 日志`" style="width: min(860px, 92vw)">
      <pre class="code">{{ logText || '暂无日志' }}</pre>
    </NModal>

    <NModal v-model:show="composeOpen" preset="card" :title="composeName || 'Compose'" style="width: min(760px, 92vw)">
      <pre class="code">{{ composeText }}</pre>
    </NModal>

    <NModal v-model:show="pullOpen" preset="card" title="拉取镜像" style="width: 480px">
      <p class="hint">从仓库拉取镜像到这台服务器，超时可稍后刷新列表确认</p>
      <label class="field">镜像名称</label>
      <NSelect
        v-model:value="pullName"
        filterable
        tag
        clearable
        placeholder="nginx:latest"
        :options="pullOptions"
        :consistent-menu-width="true"
      />
      <pre v-if="pullLog" class="code mini">{{ pullLog }}</pre>
      <template #footer>
        <div class="modal-actions">
          <NButton @click="pullOpen = false">取消</NButton>
          <NButton type="primary" :loading="busy === 'pull'" :disabled="!String(pullName || '').trim()" @click="pullImage">拉取</NButton>
        </div>
      </template>
    </NModal>

    <NModal v-model:show="pushOpen" preset="card" title="推送镜像" style="width: 480px">
      <p class="hint">推送到仓库前请确认服务器已 docker login。可填写新标签后先 tag 再 push。</p>
      <label class="field">本地镜像</label>
      <NSelect
        v-model:value="pushImage"
        filterable
        tag
        placeholder="redis:7.4.0"
        :options="imageOptions"
        :consistent-menu-width="true"
      />
      <label class="field" style="margin-top: 12px">仓库地址 / 标签（可选）</label>
      <NInput v-model:value="pushRemote" placeholder="registry.example.com/app/redis:7.4.0" />
      <pre v-if="pushLog" class="code mini">{{ pushLog }}</pre>
      <template #footer>
        <div class="modal-actions">
          <NButton @click="pushOpen = false">取消</NButton>
          <NButton type="primary" :loading="busy === 'push'" :disabled="!String(pushImage || '').trim()" @click="pushImageNow">推送</NButton>
        </div>
      </template>
    </NModal>

    <NModal v-model:show="fixOpen" preset="card" title="启动失败" style="width: 560px">
      <p class="hint">{{ fixMessage }}</p>
      <pre class="code mini">{{ fixDetail }}</pre>
      <template #footer>
        <div class="modal-actions">
          <NButton @click="fixOpen = false">关闭</NButton>
          <NButton type="primary" :loading="busy === 'fix-net'" @click="repairDockerNet">修复网络并重试启动</NButton>
        </div>
      </template>
    </NModal>
  </div>
</template>

<style scoped>
.docker-panel {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  overflow: hidden;
  background: var(--xb-surface);
}
.empty-hint {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--xb-text-muted);
}
.empty-hint.compact {
  min-height: 160px;
  padding: 24px;
}
.dock-nav {
  width: clamp(172px, 18vw, 220px);
  flex-shrink: 0;
  border-right: 1px solid var(--xb-border);
  overflow: auto;
  padding: 8px 6px;
  overscroll-behavior: none;
}
.nav-root,
.nav-item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  border: 0;
  background: transparent;
  color: var(--xb-text);
  text-align: left;
  cursor: pointer;
  padding: 7px 8px;
  border-radius: 6px;
  font-size: 13px;
}

.nav-root :deep(svg),
.nav-item :deep(svg) {
  flex-shrink: 0;
}

.nav-item span,
.nav-root span {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.nav-root small {
  margin-left: 4px;
  color: var(--xb-text-muted);
  font-size: 11px;
  font-weight: 400;
}
.nav-root { font-weight: 600; }
.nav-item { font-size: 12px; color: var(--xb-text-secondary); }
.nav-item.child { padding-left: 28px; }
.nav-root.on,
.nav-item.on,
.nav-root:hover,
.nav-item:hover {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}
.nav-root.on, .nav-item.on { color: var(--xb-primary); }
.nav-root em,
.nav-item em {
  margin-left: auto;
  min-width: 18px;
  height: 18px;
  padding: 0 5px;
  border-radius: 9px;
  background: var(--xb-surface-inset);
  color: var(--xb-text-muted);
  font-style: normal;
  font-size: 11px;
  text-align: center;
  line-height: 18px;
}
.dock-main {
  flex: 1 1 0;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  container-type: inline-size;
}
.dock-toolbar {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  padding: 10px 12px;
  flex-shrink: 0;
}
.dock-search {
  width: min(220px, 100%);
  min-width: 140px;
}
.dock-spin {
  flex: 1 1 0;
  min-height: 0;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.dock-spin :deep(.n-spin-content) {
  flex: 1 1 0;
  min-height: 0;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.meta { font-size: 12px; color: var(--xb-text-muted); }
.spacer { flex: 1; min-width: 8px; }
.table {
  flex: 1 1 0;
  min-height: 0;
  min-width: 0;
  overflow: auto;
  margin: 0 12px 12px;
  border-radius: 8px;
  border: 1px solid var(--xb-border);
}
.head,
.row {
  display: grid;
  gap: 8px;
  align-items: center;
  padding: 8px 10px;
  font-size: 12px;
  min-width: 100%;
  box-sizing: border-box;
}
.row:hover { background: var(--xb-surface-inset); }
.head {
  color: var(--xb-text-secondary);
  font-weight: 600;
  position: sticky;
  top: 0;
  background: var(--xb-surface-inset);
  z-index: 2;
}
.row { border-top: 1px solid var(--xb-border-soft); }
.c-grid {
  grid-template-columns: minmax(110px, 1.35fr) 76px minmax(88px, 1fr) 68px 64px minmax(96px, 1.1fr) minmax(76px, 0.85fr) minmax(110px, 1fr) 156px;
}
.i-grid { grid-template-columns: minmax(130px, 1.6fr) 96px 68px 84px minmax(110px, 1fr) 92px; }
.v-grid { grid-template-columns: minmax(120px, 1.2fr) minmax(150px, 2fr) 84px 76px minmax(110px, 1fr); }
.n-grid { grid-template-columns: minmax(110px, 1.2fr) 96px 84px 76px 64px minmax(110px, 1fr); }
.col-ops {
  position: sticky;
  right: 0;
  background: var(--xb-surface);
  padding-left: 6px;
  text-align: right;
  z-index: 1;
}
.head .col-ops {
  z-index: 3;
}

@container (max-width: 980px) {
  .col-ip,
  .col-created {
    display: none;
  }
  .c-grid {
    grid-template-columns: minmax(100px, 1.35fr) 74px minmax(84px, 1fr) 66px minmax(92px, 1.1fr) minmax(72px, 0.85fr) 156px;
  }
}

@container (max-width: 740px) {
  .col-id {
    display: none;
  }
  .c-grid {
    grid-template-columns: minmax(96px, 1.4fr) minmax(80px, 1fr) 64px minmax(84px, 1.1fr) minmax(68px, 0.85fr) 156px;
  }
}
.name {
  border: 0;
  background: none;
  color: var(--xb-primary);
  cursor: pointer;
  text-align: left;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.mono { font-family: ui-monospace, Consolas, monospace; color: var(--xb-text-muted); overflow: hidden; text-overflow: ellipsis; }
.muted { color: var(--xb-text-muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.badge {
  display: inline-flex;
  justify-content: center;
  border-radius: 999px;
  padding: 1px 8px;
  font-size: 11px;
}
.badge.ok { background: #dcfce7; color: #166534; }
.badge.warn { background: #fef3c7; color: #92400e; }
.badge.bad { background: #fee2e2; color: #991b1b; }
.badge.pause { background: #e0e7ff; color: #3730a3; }
.badge.muted { background: var(--xb-surface-inset); color: var(--xb-text-muted); }
.ops { display: flex; gap: 2px; justify-content: flex-end; align-items: center; min-width: 0; }
.ops button {
  border: 0;
  background: transparent;
  color: var(--xb-text);
  cursor: pointer;
  width: 24px;
  height: 24px;
  border-radius: 6px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}
.ops button.danger {
  color: #d03050;
}
.ops button :deep(svg) { pointer-events: none; }
.ops button:disabled {
  opacity: 0.32;
  cursor: not-allowed;
}
.ops button:hover:not(:disabled) {
  color: var(--xb-text);
  background: var(--xb-primary-soft);
}
.ops button.start:hover:not(:disabled) {
  color: #16a34a;
  background: rgba(22, 163, 74, 0.1);
}
.ops button.danger:hover:not(:disabled) {
  color: #d03050;
  background: rgba(208, 48, 80, 0.08);
}
.inspect-toolbar { margin-bottom: 10px; }
.kv { display: flex; flex-direction: column; gap: 8px; max-height: 62vh; overflow: auto; }
.kv-row { display: grid; grid-template-columns: 120px 1fr; gap: 12px; font-size: 13px; }
.kv-row label { color: var(--xb-text-muted); }
.kv-row span { white-space: pre-wrap; word-break: break-all; }
.code {
  margin: 0;
  max-height: 62vh;
  overflow: auto;
  padding: 12px;
  border-radius: 8px;
  background: var(--xb-surface-inset);
  font-size: 12px;
  line-height: 1.55;
  white-space: pre-wrap;
  word-break: break-word;
}
.code.mini { max-height: 180px; margin-top: 10px; }
.hint { font-size: 12px; color: var(--xb-text-muted); margin: 0 0 10px; }
.field { display: block; font-size: 12px; color: var(--xb-text-secondary); margin-bottom: 6px; }
.modal-actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 16px; }
</style>
