<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { QuestionCircleOutlined, ReloadOutlined, SearchOutlined } from '@ant-design/icons-vue'
import type { TablePaginationConfig } from 'ant-design-vue'
import { api } from '../../admin/api'
import { formatTime } from '../../admin/types'
import AdminBarChart from '../../components/AdminBarChart.vue'
import AdminDauChart, { type DauPoint } from '../../components/AdminDauChart.vue'
import AdminDonutChart from '../../components/AdminDonutChart.vue'

const COLORS = ['#1677ff', '#22c55e', '#f97316', '#722ed1', '#eab308', '#ef4444', '#06b6d4', '#eb2f96']

interface VisitRow {
  id: string
  path: string
  page: string
  source: string
  referrer: string
  visitorId: string
  username: string
  ip: string
  createdAt: string
}

interface VisitSummary {
  todayPv: number
  todayUv: number
  todayLoginDau: number
  yesterdayPv: number
  yesterdayUv: number
  weekPv: number
  weekUv: number
  monthUv: number
  avgDau7: number
  filteredUv: number
  total: number
  pageNo: number
  pageSize: number
  dauSeries: DauPoint[]
  allPages: string[]
  pages: { page: string; pv: number; uv: number }[]
  visits: VisitRow[]
}

const data = ref<VisitSummary | null>(null)
const loading = ref(false)
const error = ref('')
const range = ref<'today' | 'week' | 'all'>('week')
const dauDays = ref<7 | 14 | 30>(14)
const showDauTable = ref(false)
const page = ref('')
const from = ref('')
const to = ref('')
const pageNo = ref(1)
const pageSize = ref(20)

const columns = [
  { title: '用户', dataIndex: 'username', key: 'username', width: 150 },
  { title: '页面', dataIndex: 'page', key: 'page', width: 120 },
  { title: '路径', dataIndex: 'path', key: 'path', width: 170 },
  { title: '来源', dataIndex: 'referrer', key: 'referrer', ellipsis: true },
  { title: '用户 IP', dataIndex: 'ip', key: 'ip', width: 145 },
  { title: '访客 ID', dataIndex: 'visitorId', key: 'visitorId', width: 140 },
  { title: '访问时间', dataIndex: 'createdAt', key: 'createdAt', width: 165 },
]

const dauColumns = [
  { title: '日期', dataIndex: 'fullDate', key: 'fullDate', width: 140 },
  { title: '设备日活 (DAU)', dataIndex: 'dau', key: 'dau', width: 150 },
  { title: '登录用户日活', dataIndex: 'loginDau', key: 'loginDau', width: 140 },
  { title: '访问量 (PV)', dataIndex: 'pv', key: 'pv', width: 140 },
  { title: '人均访问 (PV/DAU)', key: 'avgPv', width: 160 },
]

const pages = computed(() => data.value?.pages ?? [])
const pageOptions = computed(() => {
  const list = data.value?.allPages ?? []
  return list.length ? list : pages.value.map((item) => item.page)
})
const dauTableRows = computed(() => [...(data.value?.dauSeries ?? [])].reverse())
const stickiness = computed(() => {
  const mau = data.value?.monthUv || 0
  if (!mau) return '0%'
  return `${Math.round(((data.value?.avgDau7 || 0) / mau) * 100)}%`
})
const pvBars = computed(() =>
  pages.value.map((item, index) => ({
    label: item.page,
    value: item.pv,
    color: COLORS[index % COLORS.length],
  })),
)
const uvSlices = computed(() =>
  pages.value.map((item, index) => ({
    label: item.page,
    value: item.uv,
    color: COLORS[index % COLORS.length],
  })),
)

const pagination = computed<TablePaginationConfig>(() => ({
  current: pageNo.value,
  pageSize: pageSize.value,
  total: data.value?.total || 0,
  showSizeChanger: true,
  pageSizeOptions: ['10', '20', '50', '100'],
  showQuickJumper: true,
  showTotal: (t) => `共 ${t} 条`,
}))

let loadSeq = 0

async function load() {
  const seq = ++loadSeq
  loading.value = true
  error.value = ''
  const query = new URLSearchParams({
    source: 'desktop',
    range: range.value,
    dauDays: String(dauDays.value),
    p: String(pageNo.value),
    pageSize: String(pageSize.value),
  })
  if (page.value) query.set('page', page.value)
  if (from.value) query.set('from', from.value)
  if (to.value) query.set('to', to.value)
  try {
    const res = await api<VisitSummary>(`/api/admin/visits?${query}`)
    if (seq !== loadSeq) return
    data.value = res
  } catch (err) {
    if (seq !== loadSeq) return
    error.value = err instanceof Error ? err.message : '加载失败'
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

function onTableChange(pag: TablePaginationConfig) {
  pageNo.value = pag.current || 1
  pageSize.value = pag.pageSize || 20
  void load()
}

function reset() {
  page.value = ''
  from.value = ''
  to.value = ''
  range.value = 'week'
  pageNo.value = 1
}

watch([range, page, from, to], () => {
  pageNo.value = 1
  void load()
})

watch(dauDays, () => {
  void load()
})

onMounted(load)
</script>

<template>
  <div class="adm-page-stack">
    <a-alert v-if="error" :message="error" type="error" show-icon />
    <a-spin v-else-if="loading && !data" size="large" style="padding: 80px 0; display: block" />
    <template v-else-if="data">
      <a-row :gutter="[16, 16]">
        <a-col :xs="12" :md="6">
          <a-card :bordered="false">
            <a-statistic :value="data.todayUv">
              <template #title>
                <span class="adm-stat-title">
                  今日日活 (DAU)
                  <a-tooltip title="今天（00:00 至今）至少活跃过一次的独立桌面端设备数（按设备 ID 去重）。登录用户为今日已登录账号的去重人数。">
                    <QuestionCircleOutlined class="adm-stat-tip" />
                  </a-tooltip>
                </span>
              </template>
            </a-statistic>
            <div class="adm-stat-sub">昨日 {{ data.yesterdayUv }} · 登录用户 {{ data.todayLoginDau }}</div>
          </a-card>
        </a-col>
        <a-col :xs="12" :md="6">
          <a-card :bordered="false">
            <a-statistic :value="data.avgDau7">
              <template #title>
                <span class="adm-stat-title">
                  近 7 日均日活
                  <a-tooltip title="最近 7 天（含今天）每日设备日活 (DAU) 的平均值；WAU 为近 7 天内去重后的总活跃设备数。">
                    <QuestionCircleOutlined class="adm-stat-tip" />
                  </a-tooltip>
                </span>
              </template>
            </a-statistic>
            <div class="adm-stat-sub">7 日活跃设备 (WAU) {{ data.weekUv }}</div>
          </a-card>
        </a-col>
        <a-col :xs="12" :md="6">
          <a-card :bordered="false">
            <a-statistic :value="data.monthUv">
              <template #title>
                <span class="adm-stat-title">
                  近 30 日活跃 (MAU)
                  <a-tooltip title="最近 30 天（含今天）去重后的活跃设备总数。活跃粘性 = 近 7 日均日活 ÷ MAU，用于衡量用户日常留存频率。">
                    <QuestionCircleOutlined class="adm-stat-tip" />
                  </a-tooltip>
                </span>
              </template>
            </a-statistic>
            <div class="adm-stat-sub">活跃粘性 (DAU/MAU) {{ stickiness }}</div>
          </a-card>
        </a-col>
        <a-col :xs="12" :md="6">
          <a-card :bordered="false">
            <a-statistic :value="data.todayPv">
              <template #title>
                <span class="adm-stat-title">
                  今日访问 (PV)
                  <a-tooltip title="今天（00:00 至今）桌面端页面的累计浏览次数，同一设备多次切换页面会重复计数。">
                    <QuestionCircleOutlined class="adm-stat-tip" />
                  </a-tooltip>
                </span>
              </template>
            </a-statistic>
            <div class="adm-stat-sub">昨日 {{ data.yesterdayPv }} · 近 7 日 {{ data.weekPv }}</div>
          </a-card>
        </a-col>
      </a-row>

      <a-card :bordered="false">
        <template #title>
          <span class="adm-stat-title">
            日活 (DAU) 趋势
            <a-tooltip title="按天统计独立设备日活（蓝线）与已登录用户日活（绿线），鼠标悬停可查看当日完整 DAU 与 PV。">
              <QuestionCircleOutlined class="adm-stat-tip" />
            </a-tooltip>
          </span>
        </template>
        <template #extra>
          <a-space>
            <a-radio-group v-model:value="dauDays" size="small" button-style="solid">
              <a-radio-button :value="7">近 7 日</a-radio-button>
              <a-radio-button :value="14">近 14 日</a-radio-button>
              <a-radio-button :value="30">近 30 日</a-radio-button>
            </a-radio-group>
            <a-button size="small" @click="showDauTable = !showDauTable">
              {{ showDauTable ? '收起每日明细' : '查看每日明细' }}
            </a-button>
          </a-space>
        </template>
        <AdminDauChart :series="data.dauSeries" />
        <a-table
          v-if="showDauTable"
          style="margin-top: 16px"
          :columns="dauColumns"
          :data-source="dauTableRows"
          :pagination="{ pageSize: 10, hideOnSinglePage: true }"
          row-key="fullDate"
          size="small"
        >
          <template #bodyCell="{ column, record }">
            <template v-if="column.key === 'avgPv'">
              {{ record.dau > 0 ? (record.pv / record.dau).toFixed(1) : '0.0' }}
            </template>
          </template>
        </a-table>
      </a-card>

      <a-card :bordered="false" class="adm-toolbar-card">
        <div class="adm-toolbar-row">
          <a-radio-group v-model:value="range" button-style="solid">
            <a-radio-button value="today">今天</a-radio-button>
            <a-radio-button value="week">近 7 日</a-radio-button>
            <a-radio-button value="all">全部</a-radio-button>
          </a-radio-group>
          <span class="adm-sub-text">
            当前筛选：<strong>{{ data.total }}</strong> 次访问 · <strong>{{ data.filteredUv }}</strong> 去重设备
          </span>
        </div>
      </a-card>

      <a-row :gutter="[16, 16]">
        <a-col :xs="24" :lg="12">
          <a-card :bordered="false" title="各页面 PV 统计" style="height: 100%">
            <AdminBarChart :items="pvBars" />
          </a-card>
        </a-col>
        <a-col :xs="24" :lg="12">
          <a-card :bordered="false" style="height: 100%">
            <template #title>
              <span class="adm-stat-title">
                各页面 UV 统计
                <a-tooltip title="展示各页面在当前筛选范围内的独立设备数；圆环中心为全站去重总 UV（不是各页面 UV 简单相加）。">
                  <QuestionCircleOutlined class="adm-stat-tip" />
                </a-tooltip>
              </span>
            </template>
            <AdminDonutChart :items="uvSlices" :center-value="data.filteredUv" center-label="去重 UV" />
          </a-card>
        </a-col>
      </a-row>

      <a-card :bordered="false" title="访问记录">
        <template #extra>
          <a-space wrap>
            <a-select v-model:value="page" style="width: 150px" placeholder="全部页面">
              <a-select-option value="">全部页面</a-select-option>
              <a-select-option v-for="item in pageOptions" :key="item" :value="item">{{ item }}</a-select-option>
            </a-select>
            <a-input v-model:value="from" type="date" style="width: 145px" />
            <span class="adm-sub-text">至</span>
            <a-input v-model:value="to" type="date" style="width: 145px" />
            <a-button type="primary" :loading="loading" @click="load">
              <template #icon><SearchOutlined /></template>
              搜索
            </a-button>
            <a-button @click="reset">
              <template #icon><ReloadOutlined /></template>
              重置
            </a-button>
          </a-space>
        </template>

        <a-table
          :columns="columns"
          :data-source="data.visits"
          :loading="loading"
          :pagination="pagination"
          :scroll="{ x: 960 }"
          row-key="id"
          size="middle"
          @change="onTableChange"
        >
          <template #bodyCell="{ column, record }">
            <template v-if="column.key === 'username'">
              {{ record.username || '未登录' }}
            </template>
            <template v-else-if="column.key === 'page'">
              <a-tag>{{ record.page }}</a-tag>
            </template>
            <template v-else-if="column.key === 'path'">
              <span class="adm-mono">{{ record.path }}</span>
            </template>
            <template v-else-if="column.key === 'ip'">
              <span class="adm-mono">{{ record.ip || '—' }}</span>
            </template>
            <template v-else-if="column.key === 'visitorId'">
              <span class="adm-mono">{{ record.visitorId.slice(0, 12) }}</span>
            </template>
            <template v-else-if="column.key === 'createdAt'">
              {{ formatTime(record.createdAt) }}
            </template>
          </template>
        </a-table>
      </a-card>
    </template>
  </div>
</template>

<style scoped>
.adm-stat-title {
  display: inline-flex;
  align-items: center;
  gap: 5px;
}

.adm-stat-tip {
  font-size: 13px;
  color: #9ca3af;
  cursor: help;
}

.adm-stat-tip:hover {
  color: #1677ff;
}
</style>
