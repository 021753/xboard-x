<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import {
  CloseCircleOutline,
  FolderOpenOutline,
  RefreshOutline,
  SearchOutline,
  TrashOutline,
} from '@vicons/ionicons5'
import { NButton, NCheckbox, NIcon, NInput, NInputNumber, NTag, useMessage } from 'naive-ui'
import {
  officeCloseWechat,
  officeDetectWechat,
  officeKillPid,
  officeLaunchWechat,
  officeListPorts,
  pickFile,
  type PortProcess,
} from '@/api'

const props = defineProps<{ mode: 'wechat-multi' | 'port-killer' }>()

const message = useMessage()

// --- 微信多开 ---
const wechatPath = ref(localStorage.getItem('xb-office-wechat-path') || '')
const wechatFound = ref(false)
const wechatRunning = ref(0)
const wechatCount = ref(2)
const wechatRestart = ref(true)
const wechatBusy = ref(false)
const wechatDetecting = ref(false)

async function detectWechat(silent = false) {
  wechatDetecting.value = true
  try {
    const info = await officeDetectWechat()
    wechatFound.value = info.found
    wechatRunning.value = info.running_count
    if (info.path && !wechatPath.value.trim()) {
      wechatPath.value = info.path
    } else if (info.path && silent) {
      wechatPath.value = info.path
    }
    if (!silent) {
      if (info.found) message.success(`检测到微信路径，当前运行 ${info.running_count} 个实例`)
      else message.warning('未自动检测到微信安装路径，请手动选择 WeChat.exe')
    }
  } catch (e) {
    if (!silent) message.error(String(e))
  } finally {
    wechatDetecting.value = false
  }
}

async function pickWechatExe() {
  try {
    const picked = await pickFile({
      title: '选择微信主程序 (WeChat.exe / Weixin.exe)',
      filter_name: '微信程序',
      extensions: ['exe', 'app'],
    })
    if (picked) {
      wechatPath.value = picked
      localStorage.setItem('xb-office-wechat-path', picked)
      wechatFound.value = true
    }
  } catch (e) {
    message.error(String(e))
  }
}

async function launchWechat() {
  wechatBusy.value = true
  try {
    if (wechatPath.value.trim()) {
      localStorage.setItem('xb-office-wechat-path', wechatPath.value.trim())
    }
    const msg = await officeLaunchWechat(wechatPath.value.trim(), wechatCount.value, wechatRestart.value)
    message.success(msg)
    window.setTimeout(() => {
      void detectWechat(true)
    }, 1200)
  } catch (e) {
    message.error(String(e))
  } finally {
    wechatBusy.value = false
  }
}

async function closeAllWechat() {
  wechatBusy.value = true
  try {
    const msg = await officeCloseWechat()
    message.success(msg)
    window.setTimeout(() => {
      void detectWechat(true)
    }, 500)
  } catch (e) {
    message.error(String(e))
  } finally {
    wechatBusy.value = false
  }
}

// --- 清除端口 ---
const COMMON_PORTS = [3000, 5173, 5174, 8080, 8000, 3306, 6379, 9000]
const portQuery = ref('')
const ports = ref<PortProcess[]>([])
const portsLoading = ref(false)
const killingPid = ref<number | null>(null)

const numericPort = computed(() => {
  const s = portQuery.value.trim()
  if (!/^\d{1,5}$/.test(s)) return null
  const n = Number(s)
  return n >= 1 && n <= 65535 ? n : null
})

const filteredPorts = computed(() => {
  const q = portQuery.value.trim().toLowerCase()
  if (!q) return ports.value
  return ports.value.filter(
    (item) =>
      String(item.port).includes(q) ||
      item.process_name.toLowerCase().includes(q) ||
      String(item.pid).includes(q) ||
      item.local_addr.toLowerCase().includes(q),
  )
})

async function loadPorts(exactPort?: number | null) {
  portsLoading.value = true
  try {
    ports.value = await officeListPorts(exactPort ?? null)
  } catch (e) {
    message.error(String(e))
  } finally {
    portsLoading.value = false
  }
}

function selectQuickPort(p: number) {
  portQuery.value = String(p)
  void loadPorts(p)
}

function clearPortSearch() {
  portQuery.value = ''
  void loadPorts(null)
}

async function killProcess(item: PortProcess) {
  killingPid.value = item.pid
  try {
    const msg = await officeKillPid(item.pid)
    message.success(`${msg}（端口 ${item.port}）`)
    await loadPorts(numericPort.value)
  } catch (e) {
    message.error(String(e))
  } finally {
    killingPid.value = null
  }
}

async function killAllMatchedPort() {
  if (!numericPort.value) return
  const targets = filteredPorts.value.filter((item) => item.port === numericPort.value)
  if (!targets.length) {
    message.info(`端口 ${numericPort.value} 当前未被占用`)
    return
  }
  const uniquePids = [...new Set(targets.map((t) => t.pid))]
  let ok = 0
  for (const pid of uniquePids) {
    try {
      await officeKillPid(pid)
      ok += 1
    } catch (e) {
      message.error(`PID ${pid} 结束失败：${String(e)}`)
    }
  }
  if (ok > 0) message.success(`已清理端口 ${numericPort.value}（结束 ${ok} 个进程）`)
  await loadPorts(numericPort.value)
}

function initForMode(mode: 'wechat-multi' | 'port-killer') {
  if (mode === 'wechat-multi') void detectWechat(true)
  else void loadPorts(numericPort.value)
}

onMounted(() => initForMode(props.mode))
watch(() => props.mode, (m) => initForMode(m))
</script>

<template>
  <div class="office">
    <!-- 微信多开 -->
    <template v-if="mode === 'wechat-multi'">
      <header class="off-head">
        <div>
          <h2 class="title-with-ico">
            <svg class="wx-title-ico" viewBox="0 0 24 24" aria-hidden="true">
              <rect width="24" height="24" rx="6" fill="#07C160" />
              <path
                fill="#FFFFFF"
                d="M9.6 6.2c-3.1 0-5.6 2.1-5.6 4.7 0 1.5.8 2.8 2.1 3.6l-.5 1.7 1.9-1c.7.2 1.4.3 2.1.3h.4c-.1-.4-.2-.8-.2-1.2 0-2.5 2.4-4.5 5.4-4.5h.4c-.5-2.1-2.9-3.6-6-3.6zm-1.9 3.7a.85.85 0 1 1 0-1.7.85.85 0 0 1 0 1.7zm3.8 0a.85.85 0 1 1 0-1.7.85.85 0 0 1 0 1.7zm3.7.7c-2.6 0-4.7 1.7-4.7 3.9s2.1 3.9 4.7 3.9c.6 0 1.2-.1 1.7-.3l1.6.8-.4-1.4c1.1-.7 1.8-1.8 1.8-3 0-2.2-2.1-3.9-4.7-3.9zm-1.6 3.1a.7.7 0 1 1 0-1.4.7.7 0 0 1 0 1.4zm3.2 0a.7.7 0 1 1 0-1.4.7.7 0 0 1 0 1.4z"
              />
            </svg>
            微信多开
          </h2>
          <p>无需修改微信安装包，一键同时启动多个微信客户端，适合工作号与个人号并行。</p>
        </div>
        <NTag :type="wechatRunning > 0 ? 'success' : 'default'" round size="small">
          当前运行：{{ wechatRunning }} 个实例
        </NTag>
      </header>

      <div class="off-card">
        <div class="field">
          <label>微信程序路径</label>
          <div class="row">
            <NInput
              v-model:value="wechatPath"
              placeholder="例如 C:\Program Files\Tencent\WeChat\WeChat.exe"
              clearable
            />
            <NButton @click="pickWechatExe">
              <template #icon><NIcon><FolderOpenOutline /></NIcon></template>
              选择文件
            </NButton>
            <NButton :loading="wechatDetecting" @click="detectWechat(false)">
              <template #icon><NIcon><RefreshOutline /></NIcon></template>
              自动检测
            </NButton>
          </div>
          <small class="hint">
            {{ wechatFound ? '已识别到本机微信安装路径' : '如未自动识别，请右键桌面微信图标 → 属性 → 复制目标路径' }}
          </small>
        </div>

        <div class="field">
          <label>多开数量</label>
          <div class="row count-row">
            <button
              v-for="n in [2, 3, 4, 5]"
              :key="n"
              type="button"
              class="pill"
              :class="{ on: wechatCount === n }"
              @click="wechatCount = n"
            >
              {{ n }} 个微信
            </button>
            <NInputNumber v-model:value="wechatCount" :min="1" :max="6" size="small" style="width: 96px" />
          </div>
        </div>

        <div class="field">
          <NCheckbox v-model:checked="wechatRestart">
            先关闭已运行的微信进程再重新多开（推荐：若已登录 1 个微信，不关闭可能无法拉起第二个登录框）
          </NCheckbox>
        </div>

        <div class="actions">
          <NButton color="#07C160" text-color="#ffffff" size="large" :loading="wechatBusy" @click="launchWechat">
            <template #icon>
              <svg class="wx-btn-ico" viewBox="0 0 24 24" aria-hidden="true">
                <path
                  fill="currentColor"
                  d="M9.4 4.8c-4 0-7.2 2.7-7.2 6.1 0 1.9 1.1 3.6 2.8 4.7l-.7 2.2 2.5-1.3c.9.2 1.7.4 2.6.4h.5c-.1-.5-.2-1-.2-1.6 0-3.2 3.1-5.8 7-5.8h.5c-.6-2.7-3.8-4.7-7.8-4.7zM6.9 9.6a1.05 1.05 0 1 1 0-2.1 1.05 1.05 0 0 1 0 2.1zm4.9 0a1.05 1.05 0 1 1 0-2.1 1.05 1.05 0 0 1 0 2.1zm4.8.9c-3.4 0-6.1 2.2-6.1 5s2.7 5 6.1 5c.8 0 1.5-.1 2.2-.4l2.1 1.1-.5-1.9c1.4-.9 2.3-2.3 2.3-3.8 0-2.8-2.7-5-6.1-5zm-2.1 4a.9.9 0 1 1 0-1.8.9.9 0 0 1 0 1.8zm4.2 0a.9.9 0 1 1 0-1.8.9.9 0 0 1 0 1.8z"
                />
              </svg>
            </template>
            一键多开 {{ wechatCount }} 个微信
          </NButton>
          <NButton size="large" secondary type="error" :disabled="wechatRunning === 0 || wechatBusy" @click="closeAllWechat">
            <template #icon><NIcon><CloseCircleOutline /></NIcon></template>
            关闭全部微信
          </NButton>
        </div>
      </div>
    </template>

    <!-- 清除端口 -->
    <template v-else>
      <header class="off-head">
        <div>
          <h2>清除端口</h2>
          <p>快速查询本机端口占用进程，一键结束残留服务，解决「Address already in use」冲突。</p>
        </div>
        <NButton size="small" :loading="portsLoading" @click="loadPorts(numericPort)">
          <template #icon><NIcon><RefreshOutline /></NIcon></template>
          刷新
        </NButton>
      </header>

      <div class="off-card port-bar">
        <div class="row">
          <NInput
            v-model:value="portQuery"
            placeholder="输入端口号（如 8080）或进程名（如 node、java、nginx）"
            clearable
            @keydown.enter="loadPorts(numericPort)"
            @clear="clearPortSearch"
          >
            <template #prefix><NIcon><SearchOutline /></NIcon></template>
          </NInput>
          <NButton type="primary" :loading="portsLoading" @click="loadPorts(numericPort)">查询</NButton>
          <NButton
            v-if="numericPort"
            type="error"
            secondary
            :disabled="!filteredPorts.length"
            @click="killAllMatchedPort"
          >
            <template #icon><NIcon><TrashOutline /></NIcon></template>
            一键清除 {{ numericPort }}
          </NButton>
        </div>
        <div class="quick-ports">
          <span>常用端口：</span>
          <button
            v-for="p in COMMON_PORTS"
            :key="p"
            type="button"
            class="pill sm"
            :class="{ on: portQuery.trim() === String(p) }"
            @click="selectQuickPort(p)"
          >
            {{ p }}
          </button>
          <button
            v-if="portQuery"
            type="button"
            class="pill sm"
            @click="clearPortSearch"
          >
            查看全部监听
          </button>
        </div>
      </div>

      <div class="port-table-wrap">
        <div v-if="!filteredPorts.length && !portsLoading" class="empty">
          {{ numericPort ? `端口 ${numericPort} 当前空闲，未被任何进程占用` : '暂无匹配的端口占用记录' }}
        </div>
        <table v-else class="port-table">
          <thead>
            <tr>
              <th>端口</th>
              <th>进程名</th>
              <th>PID</th>
              <th>本地地址</th>
              <th>状态</th>
              <th class="op-col">操作</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="item in filteredPorts" :key="`${item.port}-${item.pid}-${item.state}`">
              <td><strong class="mono port-num">:{{ item.port }}</strong></td>
              <td>{{ item.process_name }}</td>
              <td class="mono muted">{{ item.pid }}</td>
              <td class="mono muted">{{ item.local_addr }}</td>
              <td><NTag size="small" :bordered="false">{{ item.state }}</NTag></td>
              <td class="op-col">
                <NButton
                  size="tiny"
                  type="error"
                  ghost
                  :loading="killingPid === item.pid"
                  @click="killProcess(item)"
                >
                  结束进程
                </NButton>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </template>
  </div>
</template>

<style scoped>
.office {
  display: flex;
  flex-direction: column;
  gap: 16px;
  width: 100%;
  max-width: 980px;
  padding: 22px 26px 28px;
  overflow-y: auto;
  flex: 1;
  min-height: 0;
  box-sizing: border-box;
}

.off-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
}

.off-head h2 {
  margin: 0;
  font-size: 20px;
  font-weight: 600;
}

.title-with-ico {
  display: inline-flex;
  align-items: center;
  gap: 9px;
}

.wx-title-ico {
  width: 24px;
  height: 24px;
  flex-shrink: 0;
  display: block;
}

.wx-btn-ico {
  width: 18px;
  height: 18px;
  display: block;
}

.off-head p {
  margin: 4px 0 0;
  font-size: 13px;
  color: var(--xb-text-muted);
}

.off-card {
  padding: 18px 20px;
  border: 1px solid var(--xb-border);
  border-radius: 12px;
  background: var(--xb-surface);
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.field label {
  font-size: 13px;
  font-weight: 600;
  color: var(--xb-text);
}

.row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.count-row {
  flex-wrap: wrap;
}

.hint {
  font-size: 12px;
  color: var(--xb-text-muted);
}

.pill {
  height: 32px;
  padding: 0 14px;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  background: var(--xb-bg);
  color: var(--xb-text-secondary);
  font-size: 12.5px;
  cursor: pointer;
  transition: border-color 0.15s ease, color 0.15s ease, background 0.15s ease;
}

.pill.sm {
  height: 26px;
  padding: 0 10px;
  font-size: 12px;
}

.pill:hover {
  border-color: var(--xb-primary);
  color: var(--xb-text);
}

.pill.on {
  border-color: var(--xb-primary);
  background: color-mix(in srgb, var(--xb-primary) 10%, var(--xb-surface));
  color: var(--xb-primary);
  font-weight: 600;
}

.actions {
  display: flex;
  align-items: center;
  gap: 12px;
  padding-top: 4px;
}

.port-bar {
  gap: 12px;
}

.quick-ports {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.port-table-wrap {
  border: 1px solid var(--xb-border);
  border-radius: 12px;
  background: var(--xb-surface);
  overflow: auto;
  max-height: 460px;
}

.empty {
  padding: 44px 16px;
  text-align: center;
  font-size: 13px;
  color: var(--xb-text-muted);
}

.port-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
}

.port-table th {
  position: sticky;
  top: 0;
  background: var(--xb-surface);
  text-align: left;
  padding: 11px 14px;
  font-size: 12px;
  font-weight: 600;
  color: var(--xb-text-muted);
  border-bottom: 1px solid var(--xb-border);
}

.port-table td {
  padding: 10px 14px;
  border-bottom: 1px solid var(--xb-border);
}

.port-table tr:last-child td {
  border-bottom: 0;
}

.port-num {
  color: var(--xb-primary);
}

.mono {
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}

.muted {
  color: var(--xb-text-muted);
  font-size: 12.5px;
}

.op-col {
  text-align: right;
  white-space: nowrap;
}

.quick-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
  gap: 16px;
}

.card-title-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.card-title {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 14px;
}

.card-desc {
  margin: 0;
  font-size: 13px;
  color: var(--xb-text-muted);
  line-height: 1.6;
}

.ip-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.ip-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--xb-bg);
}

.ip-row small {
  display: block;
  font-size: 11.5px;
  color: var(--xb-text-muted);
}
</style>
