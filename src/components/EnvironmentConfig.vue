<script setup lang="ts">
import { computed, h, onMounted, onUnmounted, ref, watch } from 'vue'
import { listen } from '@tauri-apps/api/event'
import {
  useMessage,
  NButton,
  NCard,
  NDataTable,
  NProgress,
  NSpin,
  NTabPane,
  NTabs,
  NTag,
  NPopconfirm,
  type DataTableColumns,
} from 'naive-ui'
import { api, type EnvRuntime, type EnvVersion, type InstallProgress } from '@/api'

const message = useMessage()

const DEFAULT_TABS: { id: string; label: string }[] = [
  { id: 'java', label: 'Java' },
  { id: 'python', label: 'Python' },
  { id: 'node', label: 'Node.js' },
  { id: 'golang', label: 'Golang' },
  { id: 'php', label: 'PHP' },
  { id: 'rust', label: 'Rust' },
]

/** 本地静态版本列表，API 未返回前先展示 */
const STATIC_RUNTIMES: Record<string, EnvRuntime> = {
  java: {
    id: 'java',
    label: 'Java',
    versions: [
      { id: 'Oracle.JDK.21', label: 'Java 21', version: '21', installed: false, active: false },
      { id: 'Oracle.JDK.17', label: 'Java 17', version: '17', installed: false, active: false },
      { id: 'Oracle.JDK.11', label: 'Java 11', version: '11', installed: false, active: false },
    ],
  },
  python: {
    id: 'python',
    label: 'Python',
    versions: [
      { id: 'Python.Python.3.12', label: 'Python 3.12', version: '3.12', installed: false, active: false },
      { id: 'Python.Python.3.11', label: 'Python 3.11', version: '3.11', installed: false, active: false },
      { id: 'Python.Python.3.10', label: 'Python 3.10', version: '3.10', installed: false, active: false },
    ],
  },
  node: {
    id: 'node',
    label: 'Node.js',
    versions: [
      { id: 'OpenJS.NodeJS.LTS', label: 'Node.js LTS', version: 'LTS', installed: false, active: false },
      { id: 'OpenJS.NodeJS', label: 'Node.js Current', version: 'Current', installed: false, active: false },
    ],
  },
  golang: {
    id: 'golang',
    label: 'Golang',
    versions: [{ id: 'GoLang.Go', label: 'Golang 1.22', version: '1.22', installed: false, active: false }],
  },
  php: {
    id: 'php',
    label: 'PHP',
    versions: [
      { id: 'PHP.PHP.8.3', label: 'PHP 8.3', version: '8.3', installed: false, active: false },
      { id: 'PHP.PHP.8.2', label: 'PHP 8.2', version: '8.2', installed: false, active: false },
    ],
  },
  rust: {
    id: 'rust',
    label: 'Rust',
    versions: [
      { id: 'Rustlang.Rust.MSVC', label: 'Rust stable', version: 'stable', installed: false, active: false },
    ],
  },
}

const runtimes = ref<Record<string, EnvRuntime>>({ ...STATIC_RUNTIMES })
const runtimeTabs = ref([...DEFAULT_TABS])
const loadingRuntime = ref<string | null>(null)
const loadErrors = ref<Record<string, string>>({})
const activeTab = ref('java')
const actionKey = ref<string | null>(null)
const progress = ref<InstallProgress | null>(null)

let unlisten: (() => void) | null = null

const progressTitle = computed(() => {
  if (!progress.value) return ''
  const tab = runtimeTabs.value.find((t) => progress.value!.software_id === `env-${t.id}`)
  return `${tab?.label ?? progress.value.software_id} ${progress.value.version}`
})

function runtime(id: string) {
  return runtimes.value[id]
}

async function loadRuntime(id: string, force = false) {
  loadingRuntime.value = id
  loadErrors.value[id] = ''
  try {
    const data = await api.getEnvRuntime(id, force)
    if (data?.versions?.length) {
      runtimes.value[id] = data
    }
  } catch (e) {
    loadErrors.value[id] = String(e)
    if (!runtimes.value[id] && STATIC_RUNTIMES[id]) {
      runtimes.value[id] = STATIC_RUNTIMES[id]
    }
    if (force) message.error(String(e))
  } finally {
    if (loadingRuntime.value === id) loadingRuntime.value = null
  }
}

async function refreshRuntime(id: string) {
  await loadRuntime(id, true)
}

async function install(runtimeId: string, version: EnvVersion) {
  actionKey.value = `${runtimeId}-${version.id}-install`
  try {
    await api.installEnvVersion(runtimeId, version.id)
    message.success('安装完成')
    await loadRuntime(runtimeId, true)
  } catch (e) {
    message.error(String(e))
  } finally {
    actionKey.value = null
  }
}

async function uninstall(runtimeId: string, version: EnvVersion) {
  actionKey.value = `${runtimeId}-${version.id}-uninstall`
  try {
    await api.uninstallEnvVersion(runtimeId, version.id)
    message.success('卸载完成')
    await loadRuntime(runtimeId, true)
  } catch (e) {
    message.error(String(e))
  } finally {
    actionKey.value = null
  }
}

async function switchVersion(runtimeId: string, version: EnvVersion) {
  actionKey.value = `${runtimeId}-${version.id}-switch`
  try {
    await api.switchEnvVersion(runtimeId, version.id, version.path ?? undefined)
    message.success('切换成功')
    await loadRuntime(runtimeId, true)
  } catch (e) {
    message.error(String(e))
  } finally {
    actionKey.value = null
  }
}

function columns(runtimeId: string): DataTableColumns<EnvVersion> {
  return [
    { title: '版本', key: 'label', minWidth: 140, render: (row) => row.label ?? row.version ?? row.id },
    {
      title: '状态',
      key: 'status',
      width: 120,
      render: (row) => {
        if (row.active) return h('span', { class: 'env-status env-active' }, '当前')
        if (row.installed) return h('span', { class: 'env-status' }, '已安装')
        return h('span', { class: 'env-status env-muted' }, '未安装')
      },
    },
    {
      title: '路径',
      key: 'path',
      ellipsis: { tooltip: true },
      render: (row) => row.path ?? row.bin_path ?? '-',
    },
    {
      title: '操作',
      key: 'action',
      width: 200,
      render: (row) => {
        const btns = []
        if (row.installed) {
          if (!row.active) {
            btns.push(
              h(
                NButton,
                {
                  size: 'small',
                  type: 'primary',
                  style: 'margin-right:6px',
                  loading: actionKey.value === `${runtimeId}-${row.id}-switch`,
                  onClick: () => switchVersion(runtimeId, row),
                },
                () => '切换',
              ),
            )
          }
          btns.push(
            h(
              NPopconfirm,
              { onPositiveClick: () => uninstall(runtimeId, row) },
              {
                trigger: () =>
                  h(
                    NButton,
                    {
                      size: 'small',
                      type: 'error',
                      quaternary: true,
                      loading: actionKey.value === `${runtimeId}-${row.id}-uninstall`,
                    },
                    () => '卸载',
                  ),
                default: () => '确定卸载该版本？',
              },
            ),
          )
        } else {
          btns.push(
            h(
              NButton,
              {
                size: 'small',
                type: 'primary',
                loading: actionKey.value === `${runtimeId}-${row.id}-install`,
                disabled: !!progress.value && !progress.value.done,
                onClick: () => install(runtimeId, row),
              },
              () => '安装',
            ),
          )
        }
        return h('div', { style: 'display:flex;align-items:center' }, btns)
      },
    },
  ]
}

async function initTabs() {
  try {
    const list = await api.listEnvRuntimes()
    if (list.length) {
      runtimeTabs.value = list.map((r) => ({
        id: r.id ?? r.runtime ?? '',
        label: r.label ?? r.name ?? r.id ?? r.runtime ?? '',
      }))
    }
  } catch {
    // 保留默认 tabs
  }
}

watch(activeTab, (id) => {
  if (id) void loadRuntime(id)
})

let disposed = false

onMounted(() => {
  void initTabs()
  void loadRuntime(activeTab.value)
  void listen<InstallProgress>('install-progress', async (event) => {
    if (disposed) return
    const payload = event.payload
    if (!payload.software_id.startsWith('env-')) return
    progress.value = payload
    if (payload.done && payload.success) {
      const runtimeId = payload.software_id.replace('env-', '')
      await loadRuntime(runtimeId, true)
    }
  }).then((fn) => {
    if (disposed) {
      fn()
      return
    }
    unlisten = fn
  })
})

onUnmounted(() => {
  disposed = true
  unlisten?.()
  unlisten = null
})
</script>

<template>
  <div class="env-config">
    <NCard v-if="progress" class="progress-card" size="small" :bordered="false">
      <div class="progress-header">
        <span class="progress-title">正在处理 {{ progressTitle }}</span>
        <NTag
          size="small"
          bordered
          :type="progress.done ? (progress.success ? 'success' : 'error') : 'info'"
        >
          {{ progress.stage }}
        </NTag>
      </div>
      <NProgress
        type="line"
        :percentage="progress.percent ?? 0"
        :status="progress.done ? (progress.success ? 'success' : 'error') : 'default'"
        :processing="!progress.done"
        :height="8"
        style="margin: 10px 0 6px"
      />
      <p class="progress-msg">{{ progress.message }}</p>
    </NCard>

    <NTabs v-model:value="activeTab" type="line" animated class="runtime-tabs">
      <NTabPane v-for="tab in runtimeTabs" :key="tab.id" :name="tab.id" :tab="tab.label">
        <div v-if="runtime(tab.id)" class="runtime-panel">
          <div class="runtime-summary">
            <div class="summary-item">
              <span class="label">PATH 当前版本</span>
              <NTag size="small" bordered type="info">
                {{ runtime(tab.id)!.current_version ? `v${runtime(tab.id)!.current_version}` : '未检测到' }}
              </NTag>
            </div>
            <div class="summary-item">
              <span class="label">已选版本</span>
              <NTag size="small" bordered :type="runtime(tab.id)!.active_version ? 'success' : 'default'">
                {{ runtime(tab.id)!.active_version ? `v${runtime(tab.id)!.active_version}` : '未设置' }}
              </NTag>
            </div>
            <NButton size="tiny" quaternary :loading="loadingRuntime === tab.id" @click="refreshRuntime(tab.id)">
              刷新
            </NButton>
            <span v-if="loadErrors[tab.id]" class="load-hint">（状态可能不是最新，点刷新更新）</span>
          </div>
          <NDataTable
            :columns="columns(tab.id)"
            :data="runtime(tab.id)!.versions"
            :bordered="false"
            size="small"
            :row-key="(row: EnvVersion) => row.id"
          />
        </div>
        <div v-else class="runtime-loading">
          <NSpin size="medium" />
          <span>正在加载 {{ tab.label }} 环境...</span>
        </div>
      </NTabPane>
    </NTabs>
  </div>
</template>

<style scoped>
.env-config {
  flex: 1 1 0;
  min-height: 0;
  height: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  padding: 8px 16px 12px;
  box-sizing: border-box;
}

.progress-card {
  margin-bottom: 12px;
  flex-shrink: 0;
}

.progress-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.progress-title {
  font-size: 14px;
  font-weight: 600;
}

.progress-msg {
  font-size: 12px;
  color: var(--n-text-color-3, #9ca3af);
}

.runtime-tabs {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.runtime-tabs :deep(.n-tabs-nav) {
  flex-shrink: 0;
}

.runtime-tabs :deep(.n-tabs-pane-wrapper) {
  flex: 1 1 0;
  min-height: 0;
  overflow: auto;
}

.runtime-panel {
  padding: 8px 0 16px;
}

.runtime-summary {
  display: flex;
  align-items: center;
  gap: 16px;
  flex-wrap: wrap;
  margin-bottom: 12px;
  padding: 10px 12px;
  border-radius: var(--xb-radius-sm);
  border: 1px solid var(--xb-border-soft);
}

.summary-item {
  display: flex;
  align-items: center;
  gap: 8px;
}

.summary-item .label {
  font-size: 12px;
  color: var(--xb-text-muted);
}

.load-hint {
  font-size: 11px;
  color: var(--xb-text-muted);
}

.env-status {
  font-size: 12px;
  color: var(--xb-text-secondary, #6b7280);
}

.env-status.env-active {
  color: var(--n-color-success, #18a058);
  font-weight: 500;
}

.env-status.env-muted {
  color: var(--xb-text-muted, #9ca3af);
}

.runtime-loading {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: 48px;
  color: var(--xb-text-muted);
}
</style>
