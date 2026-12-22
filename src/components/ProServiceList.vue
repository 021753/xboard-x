<script setup lang="ts">
import { h, onActivated, onDeactivated, onMounted, onUnmounted, ref } from 'vue'
import { useMessage, NButton, NCard, NDataTable, NTag, type DataTableColumns } from 'naive-ui'
import { api, type ServiceName, type ServiceStatus } from '@/api'
import SoftwareLogo from './SoftwareLogo.vue'

const message = useMessage()
const loadingKey = ref<string | null>(null)

interface ServiceRow {
  key: ServiceName
  name: string
  icon: string
  port: number
  desc: string
  status: ServiceStatus | null
}

const services = ref<ServiceRow[]>([
  { key: 'mysql', name: 'MySQL', icon: 'mysql', port: 3306, desc: '\u5173\u7CFB\u578B\u6570\u636E\u5E93', status: null },
  { key: 'redis', name: 'Redis', icon: 'redis', port: 6379, desc: '\u5185\u5B58\u7F13\u5B58\u6570\u636E\u5E93', status: null },
])

let timer: ReturnType<typeof setInterval> | null = null
let refreshing = false

async function refresh() {
  if (refreshing) return
  refreshing = true
  try {
    for (const svc of services.value) {
      svc.status = await api.getServiceStatus(svc.key)
    }
  } catch {
    /* ignore transient poll failure */
  } finally {
    refreshing = false
  }
}

async function toggle(row: ServiceRow) {
  loadingKey.value = row.key
  try {
    if (row.status?.running) {
      const res = await api.stopService(row.key)
      message[res.running ? 'warning' : 'success'](res.message ?? '')
    } else {
      const res = await api.startService(row.key)
      message.success(res.message ?? '')
    }
    row.status = await api.getServiceStatus(row.key)
  } catch (e) {
    message.error(String(e))
  } finally {
    loadingKey.value = null
  }
}

const columns: DataTableColumns<ServiceRow> = [
  {
    title: '\u670D\u52A1',
    key: 'name',
    render: (row) =>
      h('div', { style: 'display:flex;align-items:center;gap:12px' }, [
        h('div', { class: 'svc-icon' }, [h(SoftwareLogo, { type: row.icon })]),
        h('div', {}, [
          h('div', { style: 'font-weight:600' }, row.name),
          h('div', { class: 'svc-desc' }, row.desc),
        ]),
      ]),
  },
  { title: '\u7AEF\u53E3', key: 'port', width: 80 },
  {
    title: '\u72B6\u6001',
    key: 'status',
    width: 120,
    render: (row) =>
      h(NTag, { type: row.status?.running ? 'success' : 'default', size: 'small', round: true, bordered: false }, () =>
        row.status?.running ? '\u8FD0\u884C\u4E2D' : '\u5DF2\u505C\u6B62',
      ),
  },
  {
    title: '\u64CD\u4F5C',
    key: 'action',
    width: 100,
    render: (row) =>
      h(
        NButton,
        {
          size: 'small',
          type: row.status?.running ? 'error' : 'primary',
          loading: loadingKey.value === row.key,
          onClick: () => toggle(row),
        },
        () => (row.status?.running ? '\u505C\u6B62' : '\u542F\u52A8'),
      ),
  },
]

function startPoll() {
  if (timer) return
  void refresh()
  timer = setInterval(() => void refresh(), 5000)
}

function stopPoll() {
  if (timer) {
    clearInterval(timer)
    timer = null
  }
}

onMounted(startPoll)
onActivated(startPoll)
onDeactivated(stopPoll)
onUnmounted(stopPoll)
</script>

<template>
  <NCard :title="'\u670D\u52A1\u5217\u8868'" size="small" class="pro-list">
    <NDataTable :columns="columns" :data="services" :bordered="false" size="small" />
  </NCard>
</template>

<style scoped>
.pro-list {
  border-radius: var(--xb-radius-md);
  width: 100%;
  border: 1px solid var(--xb-border);
  box-shadow: var(--xb-shadow-sm);
}

.svc-icon :deep(.software-logo) {
  width: 36px;
  height: 36px;
}

.svc-desc {
  font-size: 12px;
  color: var(--n-text-color-3, #9ca3af);
}
</style>
