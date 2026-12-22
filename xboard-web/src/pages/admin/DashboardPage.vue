<script setup lang="ts">
import { onMounted, ref } from 'vue'
import {
  ApiOutlined,
  EyeOutlined,
  NotificationOutlined,
  PayCircleOutlined,
  ShoppingCartOutlined,
  TeamOutlined,
  ThunderboltOutlined,
  UserOutlined,
} from '@ant-design/icons-vue'
import AdminLineChart from '../../components/AdminLineChart.vue'
import { api } from '../../admin/api'
import { formatTime, type AdminStats } from '../../admin/types'

const stats = ref<AdminStats | null>(null)
const loading = ref(true)
const error = ref('')

const recentUserColumns = [
  { title: '用户', dataIndex: 'nickname', key: 'user' },
  { title: '角色', dataIndex: 'role', key: 'role', width: 110 },
  { title: '状态', dataIndex: 'status', key: 'status', width: 100 },
  { title: '最近登录', dataIndex: 'lastLoginAt', key: 'lastLoginAt', width: 180 },
]

function money(value: number) {
  const amount = Number(value || 0)
  return Number.isInteger(amount) ? String(amount) : amount.toFixed(2)
}

onMounted(async () => {
  loading.value = true
  try {
    stats.value = await api<AdminStats>('/api/admin/stats')
  } catch (err) {
    error.value = err instanceof Error ? err.message : '统计加载失败'
  } finally {
    loading.value = false
  }
})
</script>

<template>
  <div class="adm-page-stack">
    <a-alert v-if="error" :message="error" type="error" show-icon />
    <a-spin v-else-if="loading && !stats" size="large" style="padding: 80px 0; display: block" />
    <template v-else-if="stats">
      <a-row :gutter="[16, 16]">
        <a-col :xs="12" :sm="12" :md="6">
          <a-card :bordered="false">
            <a-statistic title="用户总数" :value="stats.users">
              <template #prefix><TeamOutlined style="color: #1677ff" /></template>
            </a-statistic>
            <div class="adm-stat-sub">{{ stats.activeUsers }} 个启用</div>
          </a-card>
        </a-col>
        <a-col :xs="12" :sm="12" :md="6">
          <a-card :bordered="false">
            <a-statistic title="连接总数" :value="stats.connections">
              <template #prefix><ApiOutlined style="color: #722ed1" /></template>
            </a-statistic>
            <div class="adm-stat-sub">{{ stats.activeConnections }} 个可用</div>
          </a-card>
        </a-col>
        <a-col :xs="12" :sm="12" :md="6">
          <a-card :bordered="false">
            <a-statistic title="订单总数" :value="stats.orders">
              <template #prefix><ShoppingCartOutlined style="color: #fa8c16" /></template>
            </a-statistic>
            <div class="adm-stat-sub">今日 {{ stats.ordersToday }} · 待支付 {{ stats.ordersPending }}</div>
          </a-card>
        </a-col>
        <a-col :xs="12" :sm="12" :md="6">
          <a-card :bordered="false">
            <a-statistic title="累计营收" :value="money(stats.revenue)" prefix="¥" :value-style="{ color: '#16a34a' }">
              <template #suffix><PayCircleOutlined style="font-size: 16px; color: #16a34a" /></template>
            </a-statistic>
            <div class="adm-stat-sub">今日 ¥{{ money(stats.revenueToday) }} · 已支付 {{ stats.ordersPaid }}</div>
          </a-card>
        </a-col>
        <a-col :xs="12" :sm="12" :md="6">
          <a-card :bordered="false">
            <a-statistic title="在投广告" :value="stats.ads">
              <template #prefix><NotificationOutlined style="color: #eb2f96" /></template>
            </a-statistic>
            <div class="adm-stat-sub">启用中的广告位</div>
          </a-card>
        </a-col>
        <a-col :xs="12" :sm="12" :md="6">
          <a-card :bordered="false">
            <a-statistic title="今日广告点击" :value="stats.adClicksToday">
              <template #prefix><ThunderboltOutlined style="color: #faad14" /></template>
            </a-statistic>
            <div class="adm-stat-sub">累计 {{ stats.adClicks }}</div>
          </a-card>
        </a-col>
        <a-col :xs="12" :sm="12" :md="6">
          <a-card :bordered="false">
            <a-statistic title="今日访问 (PV)" :value="stats.visitsToday">
              <template #prefix><EyeOutlined style="color: #13c2c2" /></template>
            </a-statistic>
            <div class="adm-stat-sub">累计 {{ stats.visits }}</div>
          </a-card>
        </a-col>
        <a-col :xs="12" :sm="12" :md="6">
          <a-card :bordered="false">
            <a-statistic title="今日访客 (UV)" :value="stats.visitorsToday">
              <template #prefix><UserOutlined style="color: #52c41a" /></template>
            </a-statistic>
            <div class="adm-stat-sub">独立访客</div>
          </a-card>
        </a-col>
      </a-row>

      <a-card :bordered="false" title="近 14 日趋势">
        <template #extra><span class="adm-sub-text">访问量、独立访客与广告点击（按天汇总）</span></template>
        <div class="adm-chart-wrap">
          <AdminLineChart :series="stats.series" />
        </div>
      </a-card>

      <a-row :gutter="[16, 16]">
        <a-col :xs="24" :lg="12">
          <a-card :bordered="false" title="广告点击排行" style="height: 100%">
            <a-empty v-if="!stats.adRank.length" description="还没有广告点击" />
            <a-space v-else direction="vertical" style="width: 100%" :size="14">
              <div v-for="item in stats.adRank" :key="item.id">
                <div style="display: flex; justify-content: space-between; margin-bottom: 4px; font-size: 13px">
                  <span>
                    <strong>{{ item.title }}</strong>
                    <span class="adm-sub-text" style="margin-left: 8px">{{ item.slot }} · 今日 {{ item.clicksToday }}</span>
                  </span>
                  <strong>{{ item.clicks }}</strong>
                </div>
                <a-progress
                  :percent="Math.round((item.clicks / Math.max(1, stats.adRank[0]?.clicks || 1)) * 100)"
                  :show-info="false"
                  size="small"
                />
              </div>
            </a-space>
          </a-card>
        </a-col>

        <a-col :xs="24" :lg="12">
          <a-card :bordered="false" title="连接类型 & 热门页面" style="height: 100%">
            <div style="margin-bottom: 18px">
              <div class="adm-sub-text" style="margin-bottom: 10px">连接类型分布</div>
              <a-empty v-if="!stats.connectionTypes.length" :image-style="{ height: '40px' }" description="还没有连接" />
              <a-space v-else wrap>
                <a-tag v-for="item in stats.connectionTypes" :key="item.type" color="blue">
                  {{ item.type }}：{{ item.count }}
                </a-tag>
              </a-space>
            </div>
            <a-divider style="margin: 14px 0" />
            <div>
              <div class="adm-sub-text" style="margin-bottom: 10px">热门页面</div>
              <a-empty v-if="!stats.topPaths.length" :image-style="{ height: '40px' }" description="还没有访问" />
              <a-list v-else size="small" :data-source="stats.topPaths" :split="false">
                <template #renderItem="{ item }">
                  <a-list-item style="padding: 5px 0">
                    <span class="adm-mono">{{ item.path }}</span>
                    <template #actions>
                      <a-tag>{{ item.count }}</a-tag>
                    </template>
                  </a-list-item>
                </template>
              </a-list>
            </div>
          </a-card>
        </a-col>
      </a-row>

      <a-card :bordered="false" title="最近用户">
        <a-table
          :columns="recentUserColumns"
          :data-source="stats.recentUsers"
          :pagination="false"
          row-key="id"
          size="middle"
        >
          <template #bodyCell="{ column, record }">
            <template v-if="column.key === 'user'">
              <strong>{{ record.nickname }}</strong>
              <span class="adm-sub-text" style="margin-left: 8px">{{ record.username }}</span>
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
          </template>
        </a-table>
      </a-card>
    </template>
  </div>
</template>
