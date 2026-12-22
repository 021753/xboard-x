<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import {
  BellOutlined,
  CheckCircleOutlined,
  ClockCircleOutlined,
  CopyOutlined,
  PayCircleOutlined,
  PlusOutlined,
  ReloadOutlined,
  ShoppingCartOutlined,
} from '@ant-design/icons-vue'
import { message } from 'ant-design-vue'
import { api } from '../../admin/api'
import { formatTime, type AdminOrder, type AdminPlan } from '../../admin/types'
import FeishuNotifyModal, { type FeishuConfig } from '../../components/FeishuNotifyModal.vue'

const rows = ref<AdminOrder[]>([])
const plans = ref<AdminPlan[]>([])
const loading = ref(false)
const error = ref('')
const formError = ref('')
const open = ref(false)
const busy = ref(false)
const keyword = ref('')
const statusFilter = ref<string>('all')
const payFilter = ref<string>('all')
const created = ref<{ licenseCode: string; orderNo: string } | null>(null)
const form = reactive({ planId: 0, email: '', note: '' })
const notifyOpen = ref(false)
const notifyOrder = ref(true)
const notifyToggling = ref(false)

async function loadNotifyConfig() {
  try {
    const res = await api<{ config: FeishuConfig }>('/api/admin/notify-config')
    notifyOrder.value = Boolean(res.config.notifyOrder)
  } catch {
    /* ignore */
  }
}

async function toggleNotifyOrder(checked: boolean | string | number) {
  const next = Boolean(checked)
  notifyToggling.value = true
  try {
    const res = await api<{ config: FeishuConfig }>('/api/admin/notify-config', {
      method: 'PUT',
      body: { notifyOrder: next },
    })
    notifyOrder.value = Boolean(res.config.notifyOrder)
    message.success(notifyOrder.value ? '已开启订单支付飞书推送' : '已关闭订单支付飞书推送')
  } catch (err) {
    message.error(err instanceof Error ? err.message : '更新开关失败')
  } finally {
    notifyToggling.value = false
  }
}

function onNotifyUpdated(cfg: FeishuConfig) {
  notifyOrder.value = Boolean(cfg.notifyOrder)
}

const columns = [
  { title: '订单号', dataIndex: 'orderNo', key: 'orderNo', width: 210 },
  { title: '套餐', dataIndex: 'planName', key: 'planName', width: 120 },
  { title: '邮箱', dataIndex: 'email', key: 'email', width: 200 },
  { title: '金额', dataIndex: 'amount', key: 'amount', width: 95 },
  { title: '支付方式', dataIndex: 'payType', key: 'payType', width: 100 },
  { title: '激活码', dataIndex: 'licenseCode', key: 'licenseCode', width: 220 },
  { title: '状态', dataIndex: 'status', key: 'status', width: 100 },
  { title: '时间', key: 'time', width: 165 },
  { title: '操作', key: 'action', width: 90, fixed: 'right' as const },
]

const sellable = computed(() => plans.value.filter((item) => item.price > 0 && item.status === 'active'))

const filtered = computed(() => {
  const q = keyword.value.trim().toLowerCase()
  return rows.value.filter((item) => {
    if (statusFilter.value !== 'all' && item.status !== statusFilter.value) return false
    if (payFilter.value !== 'all') {
      const pt = item.payType || 'manual'
      if (pt !== payFilter.value) return false
    }
    if (!q) return true
    return `${item.orderNo} ${item.email} ${item.planName} ${item.licenseCode}`.toLowerCase().includes(q)
  })
})

const orderStats = computed(() => {
  const today = new Date()
  const isToday = (val?: string | null) => {
    if (!val) return false
    const d = new Date(val)
    return (
      !Number.isNaN(d.getTime()) &&
      d.getFullYear() === today.getFullYear() &&
      d.getMonth() === today.getMonth() &&
      d.getDate() === today.getDate()
    )
  }
  let paid = 0
  let pending = 0
  let cancelled = 0
  let todayOrders = 0
  let revenue = 0
  let todayRevenue = 0
  for (const item of rows.value) {
    const amount = Number(item.amount || 0)
    if (isToday(item.createdAt)) todayOrders += 1
    if (item.status === 'paid') {
      paid += 1
      revenue += amount
      if (isToday(item.paidAt || item.createdAt)) todayRevenue += amount
    } else if (item.status === 'pending') {
      pending += 1
    } else if (item.status === 'cancelled') {
      cancelled += 1
    }
  }
  const total = rows.value.length
  const payRate = total ? Math.round((paid / total) * 100) : 0
  return { total, paid, pending, cancelled, todayOrders, revenue, todayRevenue, payRate }
})

function moneyText(val: number) {
  return Number.isInteger(val) ? String(val) : val.toFixed(2)
}

const pagination = computed(() => ({
  defaultPageSize: 10,
  showSizeChanger: true,
  pageSizeOptions: ['10', '20', '50', '100'],
  showQuickJumper: true,
  showTotal: (total: number) => `共 ${total} 条`,
}))

async function load() {
  loading.value = true
  error.value = ''
  try {
    const [orderData, planData] = await Promise.all([
      api<{ orders: AdminOrder[] }>('/api/admin/orders'),
      api<{ plans: AdminPlan[] }>('/api/admin/plans'),
    ])
    rows.value = orderData.orders
    plans.value = planData.plans
    if (!form.planId) form.planId = sellable.value[0]?.id || 0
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
  form.email = ''
  form.note = ''
  form.planId = sellable.value[0]?.id || 0
  formError.value = ''
  created.value = null
  open.value = true
}

async function save() {
  if (!form.planId || !form.email.trim()) {
    formError.value = '请选择套餐并填写接收邮箱'
    return
  }
  busy.value = true
  formError.value = ''
  try {
    const data = await api<{ licenseCode: string; orderNo: string }>('/api/admin/orders', {
      method: 'POST',
      body: { ...form },
    })
    created.value = data
    message.success('开单成功，激活码已生成')
    await load()
  } catch (err) {
    formError.value = err instanceof Error ? err.message : '开单失败'
  } finally {
    busy.value = false
  }
}

async function revoke(item: AdminOrder) {
  try {
    await api(`/api/admin/orders/${item.id}/revoke`, { method: 'POST' })
    message.success('订单已作废')
    await load()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '作废失败')
  }
}

async function copy(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    message.success('已复制激活码')
  } catch {
    message.error('复制失败，请手动选择激活码')
  }
}

function statusMeta(status: string) {
  if (status === 'paid') return { color: 'success', text: '已出码' }
  if (status === 'pending') return { color: 'warning', text: '待支付' }
  if (status === 'cancelled') return { color: 'default', text: '已作废' }
  return { color: 'default', text: status }
}

function payMeta(value?: string) {
  if (value === 'wxpay') return { color: 'green', text: '微信' }
  if (value === 'alipay') return { color: 'blue', text: '支付宝' }
  return { color: 'default', text: value || '后台' }
}
</script>

<template>
  <div class="adm-page-stack">
    <a-row :gutter="[16, 16]">
      <a-col :xs="12" :md="6">
        <a-card :bordered="false" hoverable style="cursor: pointer" @click="statusFilter = 'all'">
          <a-statistic title="订单总数" :value="orderStats.total">
            <template #prefix><ShoppingCartOutlined style="color: #111827" /></template>
          </a-statistic>
          <div class="adm-stat-sub">今日新增 {{ orderStats.todayOrders }} 单</div>
        </a-card>
      </a-col>
      <a-col :xs="12" :md="6">
        <a-card :bordered="false" hoverable style="cursor: pointer" @click="statusFilter = 'paid'">
          <a-statistic title="已支付 / 已出码" :value="orderStats.paid" :value-style="{ color: '#16a34a' }">
            <template #prefix><CheckCircleOutlined style="color: #16a34a" /></template>
          </a-statistic>
          <div class="adm-stat-sub">支付转化率 {{ orderStats.payRate }}%</div>
        </a-card>
      </a-col>
      <a-col :xs="12" :md="6">
        <a-card :bordered="false" hoverable style="cursor: pointer" @click="statusFilter = 'pending'">
          <a-statistic title="待支付订单" :value="orderStats.pending" :value-style="{ color: '#d97706' }">
            <template #prefix><ClockCircleOutlined style="color: #d97706" /></template>
          </a-statistic>
          <div class="adm-stat-sub">已作废 {{ orderStats.cancelled }} 单</div>
        </a-card>
      </a-col>
      <a-col :xs="12" :md="6">
        <a-card :bordered="false">
          <a-statistic title="累计实收金额" :value="moneyText(orderStats.revenue)" prefix="¥" :value-style="{ color: '#111827' }">
            <template #suffix><PayCircleOutlined style="font-size: 16px; color: #16a34a" /></template>
          </a-statistic>
          <div class="adm-stat-sub">今日营收 ¥{{ moneyText(orderStats.todayRevenue) }}</div>
        </a-card>
      </a-col>
    </a-row>

    <a-card :bordered="false" class="adm-toolbar-card">
      <div class="adm-toolbar-row">
        <a-space wrap>
          <a-input-search
            v-model:value="keyword"
            placeholder="搜索订单号、邮箱、激活码"
            style="width: 280px"
            allow-clear
          />
          <a-select v-model:value="statusFilter" style="width: 130px">
            <a-select-option value="all">全部状态</a-select-option>
            <a-select-option value="paid">已出码</a-select-option>
            <a-select-option value="pending">待支付</a-select-option>
            <a-select-option value="cancelled">已作废</a-select-option>
          </a-select>
          <a-select v-model:value="payFilter" style="width: 130px">
            <a-select-option value="all">全部支付方式</a-select-option>
            <a-select-option value="wxpay">微信</a-select-option>
            <a-select-option value="alipay">支付宝</a-select-option>
            <a-select-option value="manual">后台开单</a-select-option>
          </a-select>
        </a-space>
        <a-space wrap>
          <span style="display: inline-flex; align-items: center; gap: 6px; font-size: 13px; color: #4b5563">
            支付推送
            <a-switch
              :checked="notifyOrder"
              :loading="notifyToggling"
              size="small"
              @change="toggleNotifyOrder"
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
            后台开单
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
        :scroll="{ x: 1120 }"
        row-key="id"
        size="middle"
      >
        <template #bodyCell="{ column, record }">
          <template v-if="column.key === 'orderNo'">
            <span class="adm-mono">{{ record.orderNo }}</span>
          </template>
          <template v-else-if="column.key === 'amount'">
            <strong>¥{{ record.amount }}</strong>
          </template>
          <template v-else-if="column.key === 'payType'">
            <a-tag :color="payMeta(record.payType).color">{{ payMeta(record.payType).text }}</a-tag>
          </template>
          <template v-else-if="column.key === 'licenseCode'">
            <a-space v-if="record.licenseCode" :size="4">
              <code class="adm-mono">{{ record.licenseCode }}</code>
              <a-button type="link" size="small" @click="copy(record.licenseCode)">
                <template #icon><CopyOutlined /></template>
                复制
              </a-button>
            </a-space>
            <span v-else class="adm-sub-text">—</span>
          </template>
          <template v-else-if="column.key === 'status'">
            <a-tag :color="statusMeta(record.status).color">{{ statusMeta(record.status).text }}</a-tag>
          </template>
          <template v-else-if="column.key === 'time'">
            {{ formatTime(record.paidAt || record.createdAt) }}
          </template>
          <template v-else-if="column.key === 'action'">
            <a-popconfirm
              v-if="record.status === 'paid'"
              :title="`确定作废订单 ${record.orderNo} 吗？未兑换的激活码将失效。`"
              @confirm="revoke(record)"
            >
              <a-button type="link" size="small" danger>作废</a-button>
            </a-popconfirm>
            <span v-else class="adm-sub-text">—</span>
          </template>
        </template>
      </a-table>
    </a-card>

    <a-modal
      v-model:open="open"
      title="后台开单"
      :confirm-loading="busy"
      :ok-text="created ? '继续开单' : '生成激活码'"
      @ok="save"
    >
      <a-alert
        message="会立即生成激活码并尝试发送到填写的邮箱，用户可在客户端直接兑换。"
        type="info"
        show-icon
        style="margin-bottom: 16px"
      />
      <a-alert v-if="formError" :message="formError" type="error" show-icon style="margin-bottom: 16px" />
      <a-form layout="vertical" :model="form">
        <a-form-item label="套餐" required>
          <a-select v-model:value="form.planId" placeholder="请选择套餐">
            <a-select-option v-for="item in sellable" :key="item.id" :value="item.id">
              {{ item.name }} · ¥{{ item.price }}
            </a-select-option>
          </a-select>
        </a-form-item>
        <a-form-item label="接收邮箱" required>
          <a-input v-model:value="form.email" type="email" placeholder="user@example.com" />
        </a-form-item>
        <a-form-item label="备注">
          <a-input v-model:value="form.note" placeholder="对公转账 / 补偿" />
        </a-form-item>
      </a-form>
      <a-alert v-if="created" type="success" show-icon style="margin-top: 8px">
        <template #message>订单 {{ created.orderNo }} 已生成</template>
        <template #description>
          <a-space>
            <strong class="adm-mono">{{ created.licenseCode }}</strong>
            <a-button size="small" type="primary" ghost @click="copy(created.licenseCode)">
              <template #icon><CopyOutlined /></template>
              复制激活码
            </a-button>
          </a-space>
        </template>
      </a-alert>
    </a-modal>

    <FeishuNotifyModal v-model:open="notifyOpen" @updated="onNotifyUpdated" />
  </div>
</template>
