<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { BellOutlined, PlusOutlined, ReloadOutlined } from '@ant-design/icons-vue'
import { message } from 'ant-design-vue'
import { api } from '../../admin/api'
import { formatTime, type AdminPlan, type AdminUser } from '../../admin/types'
import FeishuNotifyModal, { type FeishuConfig } from '../../components/FeishuNotifyModal.vue'

const users = ref<AdminUser[]>([])
const plans = ref<AdminPlan[]>([])
const loading = ref(false)
const keyword = ref('')
const roleFilter = ref<string>('all')
const statusFilter = ref<string>('all')
const error = ref('')
const formError = ref('')
const open = ref(false)
const busy = ref(false)
const editing = ref<AdminUser | null>(null)
const detailOpen = ref(false)
const detailLoading = ref(false)
const detailError = ref('')
const detailTab = ref<'connections' | 'logs' | 'devices'>('connections')

interface UserDetailConnection {
  id: string
  type: string
  category: 'dev' | 'ops'
  name: string
  host: string
  port: number
  username: string
  databaseName: string
  updatedAt: string | null
}

interface UserDetailDevice {
  id: string
  deviceName: string
  platform: string
  ip: string
  location: string
  createdAt: string | null
  lastSeen: string | null
}

interface UserDetailLog {
  id: number | string
  action: string
  deviceName: string
  platform: string
  ip: string
  location: string
  createdAt: string | null
}

interface UserDetailResponse {
  user: AdminUser
  summary: {
    totalConnections: number
    devConnections: number
    opsConnections: number
    activeDevices: number
    loginLogCount: number
  }
  connections: UserDetailConnection[]
  devices: UserDetailDevice[]
  loginLogs: UserDetailLog[]
}

const detailData = ref<UserDetailResponse | null>(null)
const detailTarget = ref<AdminUser | null>(null)
const notifyOpen = ref(false)
const notifyRegister = ref(true)
const notifyToggling = ref(false)

async function loadNotifyConfig() {
  try {
    const res = await api<{ config: FeishuConfig }>('/api/admin/notify-config')
    notifyRegister.value = Boolean(res.config.notifyRegister)
  } catch {
    /* ignore */
  }
}

async function toggleNotifyRegister(checked: boolean | string | number) {
  const next = Boolean(checked)
  notifyToggling.value = true
  try {
    const res = await api<{ config: FeishuConfig }>('/api/admin/notify-config', {
      method: 'PUT',
      body: { notifyRegister: next },
    })
    notifyRegister.value = Boolean(res.config.notifyRegister)
    message.success(notifyRegister.value ? '已开启新用户注册飞书推送' : '已关闭新用户注册飞书推送')
  } catch (err) {
    message.error(err instanceof Error ? err.message : '更新开关失败')
  } finally {
    notifyToggling.value = false
  }
}

function onNotifyUpdated(cfg: FeishuConfig) {
  notifyRegister.value = Boolean(cfg.notifyRegister)
}

const connColumns = [
  { title: '名称', dataIndex: 'name', key: 'name', width: 170 },
  { title: '分类', dataIndex: 'category', key: 'category', width: 85 },
  { title: '类型', dataIndex: 'type', key: 'type', width: 100 },
  { title: '地址', key: 'endpoint', width: 200 },
  { title: '账号 / 库', key: 'meta', width: 150 },
  { title: '更新时间', dataIndex: 'updatedAt', key: 'updatedAt', width: 155 },
]

const logColumns = [
  { title: '时间', dataIndex: 'createdAt', key: 'createdAt', width: 165 },
  { title: '操作', dataIndex: 'action', key: 'action', width: 100 },
  { title: '设备', dataIndex: 'deviceName', key: 'deviceName', width: 170 },
  { title: '平台', dataIndex: 'platform', key: 'platform', width: 90 },
  { title: '公网 IP', dataIndex: 'ip', key: 'ip', width: 135 },
  { title: '归属地', dataIndex: 'location', key: 'location', width: 160 },
]

const deviceColumns = [
  { title: '设备名称', dataIndex: 'deviceName', key: 'deviceName', width: 180 },
  { title: '平台', dataIndex: 'platform', key: 'platform', width: 90 },
  { title: '公网 IP', dataIndex: 'ip', key: 'ip', width: 135 },
  { title: '归属地', dataIndex: 'location', key: 'location', width: 160 },
  { title: '最近活跃', dataIndex: 'lastSeen', key: 'lastSeen', width: 165 },
  { title: '登录时间', dataIndex: 'createdAt', key: 'createdAt', width: 165 },
]

const form = reactive({
  username: '',
  nickname: '',
  email: '',
  role: 'user',
  status: 'active',
  planSlug: 'free',
  planExpiresAt: '',
  password: '',
})

const columns = [
  { title: '用户', dataIndex: 'nickname', key: 'user', width: 220 },
  { title: '邮箱', dataIndex: 'email', key: 'email', width: 220 },
  { title: '套餐', dataIndex: 'planSlug', key: 'plan', width: 120 },
  { title: '角色', dataIndex: 'role', key: 'role', width: 100 },
  { title: '状态', dataIndex: 'status', key: 'status', width: 100 },
  { title: '最近登录', dataIndex: 'lastLoginAt', key: 'lastLoginAt', width: 170 },
  { title: '操作', key: 'action', width: 180, fixed: 'right' as const },
]

const filtered = computed(() => {
  const q = keyword.value.trim().toLowerCase()
  return users.value.filter((user) => {
    if (roleFilter.value !== 'all' && user.role !== roleFilter.value) return false
    if (statusFilter.value !== 'all' && user.status !== statusFilter.value) return false
    if (!q) return true
    return `${user.username} ${user.nickname} ${user.email}`.toLowerCase().includes(q)
  })
})

const pagination = computed(() => ({
  defaultPageSize: 10,
  showSizeChanger: true,
  pageSizeOptions: ['10', '20', '50', '100'],
  showQuickJumper: true,
  showTotal: (total: number) => `共 ${total} 条`,
}))

function planColor(slug?: string) {
  const s = slug || 'free'
  if (s === 'life' || s.startsWith('ultra_')) return 'gold'
  if (s === 'year' || s.startsWith('pro_')) return 'blue'
  if (s === 'month') return 'purple'
  return 'default'
}

function platformLabel(platform?: string) {
  const p = (platform || '').toLowerCase()
  if (p === 'mac' || p === 'macos') return 'macOS'
  if (p === 'windows' || p === 'win') return 'Windows'
  if (p === 'linux') return 'Linux'
  return platform || '—'
}

function logActionMeta(action?: string) {
  switch (action) {
    case 'register':
      return { label: '注册登录', color: 'green' }
    case 'logout':
      return { label: '退出登录', color: 'default' }
    case 'kick':
      return { label: '踢出设备', color: 'red' }
    default:
      return { label: '密码登录', color: 'blue' }
  }
}

async function fetchDetail(userId: string | number) {
  detailLoading.value = true
  detailError.value = ''
  try {
    detailData.value = await api<UserDetailResponse>(`/api/admin/users/${encodeURIComponent(String(userId))}/detail`)
  } catch (err) {
    detailError.value = err instanceof Error ? err.message : '加载用户详情失败'
  } finally {
    detailLoading.value = false
  }
}

function openDetail(user: AdminUser) {
  detailTarget.value = user
  detailData.value = null
  detailTab.value = 'connections'
  detailOpen.value = true
  void fetchDetail(user.id)
}

function toLocalInput(isoVal: string | null | undefined) {
  if (!isoVal) return ''
  const d = new Date(isoVal)
  if (Number.isNaN(d.getTime())) return ''
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`
}

function planLabel(slug?: string) {
  const s = slug || 'free'
  const found = plans.value.find((p) => p.slug === s)
  if (found) return found.name
  const fallback: Record<string, string> = {
    free: '免费版',
    pro_month: '专业版（按月）',
    pro_year: '专业版（按年）',
    pro_life: '专业版（永久）',
    ultra_month: '旗舰版（按月）',
    ultra_year: '旗舰版（按年）',
    ultra_life: '旗舰版（永久）',
    month: '月度会员',
    year: '年度会员',
    life: '终身会员',
  }
  return fallback[s] || s
}

function onPlanChange(slug: string) {
  const target = plans.value.find((p) => p.slug === slug)
  if (slug === 'free' || !target || target.durationDays == null || target.durationDays <= 0) {
    form.planExpiresAt = ''
    return
  }
  if (!form.planExpiresAt) {
    const dt = new Date(Date.now() + target.durationDays * 86400_000)
    form.planExpiresAt = toLocalInput(dt.toISOString())
  }
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const [uRes, pRes] = await Promise.all([
      api<{ users: AdminUser[] }>('/api/admin/users'),
      api<{ plans: AdminPlan[] }>('/api/admin/plans').catch(() => ({ plans: [] })),
    ])
    users.value = uRes.users
    plans.value = pRes.plans
  } catch (err) {
    error.value = err instanceof Error ? err.message : '加载失败'
  } finally {
    loading.value = false
  }
}

onMounted(() => {
  void load()
  void loadNotifyConfig()
})

function create() {
  editing.value = null
  Object.assign(form, {
    username: '',
    nickname: '',
    email: '',
    role: 'user',
    status: 'active',
    planSlug: 'free',
    planExpiresAt: '',
    password: '',
  })
  formError.value = ''
  open.value = true
}

function edit(user: AdminUser) {
  editing.value = user
  Object.assign(form, {
    username: user.username,
    nickname: user.nickname,
    email: user.email,
    role: user.role,
    status: user.status,
    planSlug: user.planSlug || 'free',
    planExpiresAt: toLocalInput(user.planExpiresAt),
    password: '',
  })
  formError.value = ''
  open.value = true
}

async function save() {
  if (!form.username.trim() || !form.nickname.trim()) {
    formError.value = '请填写用户名和昵称'
    return
  }
  busy.value = true
  formError.value = ''
  const payload = {
    ...form,
    planExpiresAt: form.planSlug === 'free' || !form.planExpiresAt ? null : new Date(form.planExpiresAt).toISOString(),
  }
  try {
    if (editing.value) {
      await api(`/api/admin/users/${editing.value.id}`, { method: 'PUT', body: payload })
      message.success('用户已更新')
    } else {
      await api('/api/admin/users', { method: 'POST', body: payload })
      message.success('用户已创建')
    }
    open.value = false
    await load()
  } catch (err) {
    formError.value = err instanceof Error ? err.message : '保存失败'
  } finally {
    busy.value = false
  }
}

async function remove(user: AdminUser) {
  try {
    await api(`/api/admin/users/${user.id}`, { method: 'DELETE' })
    message.success('已删除用户')
    await load()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '删除失败')
  }
}
</script>

<template>
  <div class="adm-page-stack">
    <a-card :bordered="false" class="adm-toolbar-card">
      <div class="adm-toolbar-row">
        <a-space wrap>
          <a-input-search
            v-model:value="keyword"
            placeholder="搜索用户名、昵称、邮箱"
            style="width: 260px"
            allow-clear
          />
          <a-select v-model:value="roleFilter" style="width: 120px">
            <a-select-option value="all">全部角色</a-select-option>
            <a-select-option value="admin">管理员</a-select-option>
            <a-select-option value="user">用户</a-select-option>
          </a-select>
          <a-select v-model:value="statusFilter" style="width: 120px">
            <a-select-option value="all">全部状态</a-select-option>
            <a-select-option value="active">启用</a-select-option>
            <a-select-option value="disabled">停用</a-select-option>
          </a-select>
        </a-space>
        <a-space wrap>
          <span style="display: inline-flex; align-items: center; gap: 6px; font-size: 13px; color: #4b5563">
            注册推送
            <a-switch
              :checked="notifyRegister"
              :loading="notifyToggling"
              size="small"
              @change="toggleNotifyRegister"
            />
          </span>
          <a-button @click="notifyOpen = true">
            <template #icon><BellOutlined /></template>
            飞书推送
          </a-button>
          <a-button :loading="loading" @click="load">
            <template #icon><ReloadOutlined /></template>
            刷新
          </a-button>
          <a-button type="primary" @click="create">
            <template #icon><PlusOutlined /></template>
            新建用户
          </a-button>
        </a-space>
      </div>
    </a-card>

    <a-alert v-if="error" :message="error" type="error" show-icon />

    <a-card :bordered="false">
      <a-table
        :columns="columns"
        :data-source="filtered"
        :loading="loading"
        :pagination="pagination"
        :scroll="{ x: 960 }"
        row-key="id"
        size="middle"
      >
        <template #bodyCell="{ column, record }">
          <template v-if="column.key === 'user'">
            <div><strong>{{ record.nickname }}</strong></div>
            <div class="adm-sub-text">{{ record.username }}</div>
          </template>
          <template v-else-if="column.key === 'email'">
            {{ record.email || '—' }}
          </template>
          <template v-else-if="column.key === 'plan'">
            <a-tag :color="planColor(record.planSlug)">
              {{ planLabel(record.planSlug) }}
            </a-tag>
            <div v-if="record.planExpiresAt && record.planSlug && record.planSlug !== 'free'" class="adm-sub-text">
              {{ formatTime(record.planExpiresAt) }} 到期
            </div>
          </template>
          <template v-else-if="column.key === 'role'">
            <a-tag :color="record.role === 'admin' ? 'blue' : 'default'">
              {{ record.role === 'admin' ? '管理员' : '用户' }}
            </a-tag>
          </template>
          <template v-else-if="column.key === 'status'">
            <a-badge :status="record.status === 'active' ? 'success' : 'default'" :text="record.status === 'active' ? '启用' : '停用'" />
          </template>
          <template v-else-if="column.key === 'lastLoginAt'">
            {{ formatTime(record.lastLoginAt) }}
          </template>
          <template v-else-if="column.key === 'action'">
            <a-space :size="4">
              <a-button type="link" size="small" @click="openDetail(record)">详情</a-button>
              <a-button type="link" size="small" @click="edit(record)">编辑</a-button>
              <a-popconfirm :title="`确定删除用户 ${record.username} 吗？`" @confirm="remove(record)">
                <a-button type="link" size="small" danger>删除</a-button>
              </a-popconfirm>
            </a-space>
          </template>
        </template>
      </a-table>
    </a-card>

    <a-modal
      v-model:open="open"
      :title="editing ? '编辑用户' : '新建用户'"
      :confirm-loading="busy"
      ok-text="保存"
      @ok="save"
    >
      <a-alert v-if="formError" :message="formError" type="error" show-icon style="margin-bottom: 16px" />
      <a-form layout="vertical" :model="form">
        <a-form-item label="用户名" required>
          <a-input v-model:value="form.username" placeholder="登录用户名" />
        </a-form-item>
        <a-form-item label="昵称" required>
          <a-input v-model:value="form.nickname" placeholder="展示昵称" />
        </a-form-item>
        <a-form-item label="邮箱">
          <a-input v-model:value="form.email" type="email" placeholder="user@example.com" />
        </a-form-item>
        <a-row :gutter="12">
          <a-col :span="12">
            <a-form-item label="角色">
              <a-select v-model:value="form.role">
                <a-select-option value="admin">管理员</a-select-option>
                <a-select-option value="user">用户</a-select-option>
              </a-select>
            </a-form-item>
          </a-col>
          <a-col :span="12">
            <a-form-item label="状态">
              <a-select v-model:value="form.status">
                <a-select-option value="active">启用</a-select-option>
                <a-select-option value="disabled">停用</a-select-option>
              </a-select>
            </a-form-item>
          </a-col>
        </a-row>
        <a-row :gutter="12">
          <a-col :span="12">
            <a-form-item label="会员套餐">
              <a-select v-model:value="form.planSlug" @change="onPlanChange">
                <a-select-option v-for="p in plans" :key="p.slug" :value="p.slug">
                  {{ p.name }} ({{ p.slug }})
                </a-select-option>
                <a-select-option v-if="!plans.length" value="free">免费版 (free)</a-select-option>
              </a-select>
            </a-form-item>
          </a-col>
          <a-col :span="12">
            <a-form-item label="到期时间（留空表示永久）">
              <a-input
                v-model:value="form.planExpiresAt"
                type="datetime-local"
                :disabled="form.planSlug === 'free'"
              />
            </a-form-item>
          </a-col>
        </a-row>
        <a-form-item label="密码">
          <a-input-password v-model:value="form.password" :placeholder="editing ? '留空则不修改' : '至少 6 位'" />
        </a-form-item>
      </a-form>
    </a-modal>

    <a-modal
      v-model:open="detailOpen"
      :title="`用户详情 · ${detailTarget?.nickname || detailTarget?.username || ''}`"
      :footer="null"
      width="920px"
      destroy-on-close
    >
      <a-alert v-if="detailError" :message="detailError" type="error" show-icon style="margin-bottom: 14px" />
      <a-spin :spinning="detailLoading">
        <template v-if="detailData">
          <div style="display: flex; justify-content: flex-end; margin-bottom: 10px">
            <a-button size="small" :loading="detailLoading" @click="detailTarget && fetchDetail(detailTarget.id)">
              <template #icon><ReloadOutlined /></template>
              刷新详情
            </a-button>
          </div>
          <a-descriptions bordered size="small" :column="3" style="margin-bottom: 16px">
            <a-descriptions-item label="用户名">{{ detailData.user.username }}</a-descriptions-item>
            <a-descriptions-item label="昵称">{{ detailData.user.nickname || '—' }}</a-descriptions-item>
            <a-descriptions-item label="邮箱">{{ detailData.user.email || '—' }}</a-descriptions-item>
            <a-descriptions-item label="会员套餐">
              <a-tag :color="planColor(detailData.user.planSlug)">
                {{ planLabel(detailData.user.planSlug) }}
              </a-tag>
              <span
                v-if="detailData.user.planExpiresAt && detailData.user.planSlug && detailData.user.planSlug !== 'free'"
                style="font-size: 12px; color: #8c8c8c"
              >
                {{ formatTime(detailData.user.planExpiresAt) }} 到期
              </span>
            </a-descriptions-item>
            <a-descriptions-item label="状态 / 角色">
              <a-badge
                :status="detailData.user.status === 'active' ? 'success' : 'default'"
                :text="detailData.user.status === 'active' ? '启用' : '停用'"
              />
              <a-tag :color="detailData.user.role === 'admin' ? 'blue' : 'default'" style="margin-left: 8px">
                {{ detailData.user.role === 'admin' ? '管理员' : '用户' }}
              </a-tag>
            </a-descriptions-item>
            <a-descriptions-item label="连接统计">
              开发 <strong>{{ detailData.summary.devConnections }}</strong> · 运维
              <strong>{{ detailData.summary.opsConnections }}</strong>
            </a-descriptions-item>
            <a-descriptions-item label="注册时间">{{ formatTime(detailData.user.createdAt) }}</a-descriptions-item>
            <a-descriptions-item label="最近活跃">{{ formatTime(detailData.user.lastLoginAt) }}</a-descriptions-item>
            <a-descriptions-item label="在线设备">
              <strong>{{ detailData.summary.activeDevices }}</strong> 台
            </a-descriptions-item>
          </a-descriptions>

          <a-tabs v-model:activeKey="detailTab">
            <a-tab-pane key="connections" :tab="`连接情况 (${detailData.summary.totalConnections})`">
              <a-table
                :columns="connColumns"
                :data-source="detailData.connections"
                :pagination="{ pageSize: 8, hideOnSinglePage: true }"
                :scroll="{ x: 800 }"
                row-key="id"
                size="small"
              >
                <template #bodyCell="{ column, record }">
                  <template v-if="column.key === 'category'">
                    <a-tag :color="record.category === 'ops' ? 'orange' : 'blue'">
                      {{ record.category === 'ops' ? '运维' : '开发' }}
                    </a-tag>
                  </template>
                  <template v-else-if="column.key === 'type'">
                    <a-tag>{{ record.type || '—' }}</a-tag>
                  </template>
                  <template v-else-if="column.key === 'endpoint'">
                    <span style="font-family: ui-monospace, monospace; font-size: 12px">
                      {{ record.host ? `${record.host}${record.port ? `:${record.port}` : ''}` : '—' }}
                    </span>
                  </template>
                  <template v-else-if="column.key === 'meta'">
                    {{ [record.username, record.databaseName].filter(Boolean).join(' / ') || '—' }}
                  </template>
                  <template v-else-if="column.key === 'updatedAt'">
                    {{ formatTime(record.updatedAt) }}
                  </template>
                </template>
              </a-table>
            </a-tab-pane>

            <a-tab-pane key="logs" :tab="`登录日志 (${detailData.summary.loginLogCount})`">
              <a-table
                :columns="logColumns"
                :data-source="detailData.loginLogs"
                :pagination="{ pageSize: 8, hideOnSinglePage: true }"
                :scroll="{ x: 780 }"
                row-key="id"
                size="small"
              >
                <template #bodyCell="{ column, record }">
                  <template v-if="column.key === 'createdAt'">
                    {{ formatTime(record.createdAt) }}
                  </template>
                  <template v-else-if="column.key === 'action'">
                    <a-tag :color="logActionMeta(record.action).color">
                      {{ logActionMeta(record.action).label }}
                    </a-tag>
                  </template>
                  <template v-else-if="column.key === 'platform'">
                    {{ platformLabel(record.platform) }}
                  </template>
                  <template v-else-if="column.key === 'ip'">
                    <span style="font-family: ui-monospace, monospace; font-size: 12px">
                      {{ record.ip || '—' }}
                    </span>
                  </template>
                  <template v-else-if="column.key === 'location'">
                    {{ record.location || '—' }}
                  </template>
                </template>
              </a-table>
            </a-tab-pane>

            <a-tab-pane key="devices" :tab="`在线设备 (${detailData.summary.activeDevices})`">
              <a-table
                :columns="deviceColumns"
                :data-source="detailData.devices"
                :pagination="{ pageSize: 8, hideOnSinglePage: true }"
                :scroll="{ x: 820 }"
                row-key="id"
                size="small"
              >
                <template #bodyCell="{ column, record }">
                  <template v-if="column.key === 'platform'">
                    {{ platformLabel(record.platform) }}
                  </template>
                  <template v-else-if="column.key === 'ip'">
                    <span style="font-family: ui-monospace, monospace; font-size: 12px">
                      {{ record.ip || '—' }}
                    </span>
                  </template>
                  <template v-else-if="column.key === 'location'">
                    {{ record.location || '—' }}
                  </template>
                  <template v-else-if="column.key === 'lastSeen'">
                    {{ formatTime(record.lastSeen) }}
                  </template>
                  <template v-else-if="column.key === 'createdAt'">
                    {{ formatTime(record.createdAt) }}
                  </template>
                </template>
              </a-table>
            </a-tab-pane>
          </a-tabs>
        </template>
        <div v-else style="min-height: 160px" />
      </a-spin>
    </a-modal>

    <FeishuNotifyModal v-model:open="notifyOpen" @updated="onNotifyUpdated" />
  </div>
</template>
