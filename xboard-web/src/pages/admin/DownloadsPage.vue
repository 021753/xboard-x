<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ReloadOutlined } from '@ant-design/icons-vue'
import type { TablePaginationConfig } from 'ant-design-vue'
import { api } from '../../admin/api'
import { formatTime } from '../../admin/types'
import AdminBarChart from '../../components/AdminBarChart.vue'
import AdminDonutChart from '../../components/AdminDonutChart.vue'

const COLORS = ['#1677ff', '#22c55e', '#f97316', '#722ed1', '#eab308', '#ef4444', '#06b6d4', '#eb2f96']

interface DownloadSummary {
  today: number
  week: number
  total: number
  pageNo: number
  pageSize: number
  versions: { version: string; count: number; windows: number; mac: number; linux: number }[]
  platforms: { platform: string; count: number }[]
  records: {
    id: string
    version: string
    platform: string
    channel: string
    filename: string
    ip: string
    createdAt: string | null
  }[]
}

const data = ref<DownloadSummary | null>(null)
const loading = ref(false)
const error = ref('')
const pageNo = ref(1)
const pageSize = ref(20)

const versionColumns = [
  { title: '版本', dataIndex: 'version', key: 'version', width: 140 },
  { title: '总下载', dataIndex: 'count', key: 'count', width: 120 },
  { title: 'Windows', dataIndex: 'windows', key: 'windows', width: 120 },
  { title: 'Mac', dataIndex: 'mac', key: 'mac', width: 120 },
  { title: 'Linux', dataIndex: 'linux', key: 'linux', width: 120 },
]

const recordColumns = [
  { title: '版本', dataIndex: 'version', key: 'version', width: 110 },
  { title: '平台', dataIndex: 'platform', key: 'platform', width: 110 },
  { title: '类型', dataIndex: 'channel', key: 'channel', width: 120 },
  { title: '文件', dataIndex: 'filename', key: 'filename', ellipsis: true },
  { title: 'IP', dataIndex: 'ip', key: 'ip', width: 150 },
  { title: '时间', dataIndex: 'createdAt', key: 'createdAt', width: 165 },
]

const versionBars = computed(() =>
  (data.value?.versions ?? []).map((item, index) => ({
    label: `v${item.version.replace(/^v/i, '')}`,
    value: item.count,
    color: COLORS[index % COLORS.length],
  })),
)

const platformSlices = computed(() =>
  (data.value?.platforms ?? []).map((item, index) => ({
    label: platformLabel(item.platform),
    value: item.count,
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

function platformLabel(platform: string) {
  if (platform === 'windows') return 'Windows'
  if (platform === 'mac') return 'Mac'
  if (platform === 'linux') return 'Linux'
  return platform || '未知'
}

function channelLabel(channel: string) {
  const map: Record<string, string> = {
    installer: '安装版',
    portable: '便携版',
    apple: 'Apple 芯片',
    intel: 'Intel 芯片',
    deb: 'Deb',
    appimage: 'AppImage',
    rpm: 'RPM',
  }
  return map[channel] || channel
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    data.value = await api<DownloadSummary>(`/api/admin/downloads?p=${pageNo.value}&pageSize=${pageSize.value}`)
  } catch (err) {
    error.value = err instanceof Error ? err.message : '加载失败'
  } finally {
    loading.value = false
  }
}

function onTableChange(pag: TablePaginationConfig) {
  pageNo.value = pag.current || 1
  pageSize.value = pag.pageSize || 20
  void load()
}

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
            <a-statistic title="今日下载" :value="data.today" />
            <div class="adm-stat-sub">官网安装包次数</div>
          </a-card>
        </a-col>
        <a-col :xs="12" :md="6">
          <a-card :bordered="false">
            <a-statistic title="近 7 日下载" :value="data.week" />
            <div class="adm-stat-sub">最近一周累计</div>
          </a-card>
        </a-col>
        <a-col :xs="12" :md="6">
          <a-card :bordered="false">
            <a-statistic title="总下载量" :value="data.total" />
            <div class="adm-stat-sub">所有已发布版本</div>
          </a-card>
        </a-col>
        <a-col :xs="12" :md="6">
          <a-card :bordered="false">
            <a-statistic title="版本数" :value="data.versions.length" />
            <div class="adm-stat-sub">有下载记录的版本</div>
          </a-card>
        </a-col>
      </a-row>

      <a-row :gutter="[16, 16]">
        <a-col :xs="24" :lg="12">
          <a-card :bordered="false" title="各版本下载量" style="height: 100%">
            <AdminBarChart :items="versionBars" />
          </a-card>
        </a-col>
        <a-col :xs="24" :lg="12">
          <a-card :bordered="false" title="各平台下载量" style="height: 100%">
            <AdminDonutChart :items="platformSlices" />
          </a-card>
        </a-col>
      </a-row>

      <a-card :bordered="false" title="版本明细">
        <a-table
          :columns="versionColumns"
          :data-source="data.versions"
          :pagination="{ defaultPageSize: 10, hideOnSinglePage: true, showTotal: (t: number) => `共 ${t} 条` }"
          row-key="version"
          size="middle"
        >
          <template #bodyCell="{ column, record }">
            <template v-if="column.key === 'version'">
              <a-tag color="blue">v{{ record.version.replace(/^v/i, '') }}</a-tag>
            </template>
            <template v-else-if="column.key === 'count'">
              <strong>{{ record.count }}</strong>
            </template>
          </template>
        </a-table>
      </a-card>

      <a-card :bordered="false" title="下载记录">
        <template #extra>
          <a-button :loading="loading" @click="load">
            <template #icon><ReloadOutlined /></template>
            刷新
          </a-button>
        </template>
        <a-table
          :columns="recordColumns"
          :data-source="data.records"
          :loading="loading"
          :pagination="pagination"
          :scroll="{ x: 900 }"
          row-key="id"
          size="middle"
          @change="onTableChange"
        >
          <template #bodyCell="{ column, record }">
            <template v-if="column.key === 'version'">
              <a-tag color="blue">v{{ record.version.replace(/^v/i, '') }}</a-tag>
            </template>
            <template v-else-if="column.key === 'platform'">
              {{ platformLabel(record.platform) }}
            </template>
            <template v-else-if="column.key === 'channel'">
              <a-tag>{{ channelLabel(record.channel) }}</a-tag>
            </template>
            <template v-else-if="column.key === 'ip'">
              <span class="adm-mono">{{ record.ip || '—' }}</span>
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
