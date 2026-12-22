<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { PlusOutlined, ReloadOutlined } from '@ant-design/icons-vue'
import { message, type TablePaginationConfig } from 'ant-design-vue'
import { api } from '../../admin/api'
import { formatShortTime, type AdminConnection } from '../../admin/types'

const rows = ref<AdminConnection[]>([])
const loading = ref(false)
const total = ref(0)
const pageNo = ref(1)
const pageSize = ref(20)
const type = ref('全部')
const keyword = ref('')
const error = ref('')
const formError = ref('')
const open = ref(false)
const busy = ref(false)
const editing = ref<AdminConnection | null>(null)
const types = ['mysql', 'redis', 'ssh', 'mongodb', 'sqlite', 'sqlserver', 'postgres']
const form = reactive({ name: '', type: 'mysql', host: '', port: 3306, username: '', owner: '', remark: '' })

const labels: Record<string, string> = {
  mysql: 'MySQL',
  mariadb: 'MySQL',
  redis: 'Redis',
  ssh: 'SSH',
  ftp: 'SSH',
  telnet: 'SSH',
  serial: 'SSH',
  'ssh-tunnel': 'SSH',
  rdp: 'SSH',
  mongodb: 'MongoDB',
  sqlite: 'SQLite',
  sqlserver: 'SQL Server',
  postgres: 'PostgreSQL',
}

const typeColors: Record<string, string> = {
  mysql: 'blue',
  mariadb: 'blue',
  redis: 'red',
  ssh: 'green',
  mongodb: 'lime',
  sqlite: 'cyan',
  sqlserver: 'purple',
  postgres: 'geekblue',
}

const columns = [
  { title: '类型', dataIndex: 'type', key: 'type', width: 110 },
  { title: '名称', dataIndex: 'name', key: 'name', width: 200 },
  { title: '地址', key: 'address', width: 240, ellipsis: true },
  { title: '所属用户', dataIndex: 'owner', key: 'owner', width: 150 },
  { title: '账号', dataIndex: 'username', key: 'username', width: 130 },
  { title: '创建时间', dataIndex: 'createdAt', key: 'createdAt', width: 140 },
  { title: '操作', key: 'action', width: 130, fixed: 'right' as const },
]

function typeName(value: string) {
  return labels[value] || value
}

const typeOptions = computed(() => ['全部', ...new Set(types.map(typeName))])

const pagination = computed<TablePaginationConfig>(() => ({
  current: pageNo.value,
  pageSize: pageSize.value,
  total: total.value,
  showSizeChanger: true,
  pageSizeOptions: ['10', '20', '50', '100'],
  showQuickJumper: true,
  showTotal: (t) => `共 ${t} 条`,
}))

function address(item: AdminConnection) {
  if (item.type === 'sqlite') return item.host || item.remark || '—'
  if (!item.port) return item.host
  return `${item.host}:${item.port}`
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const params = new URLSearchParams({
      p: String(pageNo.value),
      pageSize: String(pageSize.value),
    })
    if (type.value && type.value !== '全部') params.set('type', type.value)
    if (keyword.value.trim()) params.set('q', keyword.value.trim())
    const data = await api<{ connections: AdminConnection[]; total: number; pageNo: number }>(`/api/admin/connections?${params}`)
    rows.value = data.connections
    total.value = data.total || 0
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

watch(type, () => {
  pageNo.value = 1
  void load()
})

let searchTimer = 0
watch(keyword, () => {
  window.clearTimeout(searchTimer)
  searchTimer = window.setTimeout(() => {
    pageNo.value = 1
    void load()
  }, 280)
})

function create() {
  editing.value = null
  Object.assign(form, { name: '', type: 'mysql', host: '', port: 3306, username: '', owner: '', remark: '' })
  formError.value = ''
  open.value = true
}

function edit(item: AdminConnection) {
  editing.value = item
  Object.assign(form, {
    name: item.name,
    type: item.type,
    host: item.host,
    port: item.port || 3306,
    username: item.username,
    owner: item.owner || '',
    remark: item.remark?.startsWith('{') ? '' : item.remark,
  })
  formError.value = ''
  open.value = true
}

async function save() {
  if (!form.name.trim() || !form.host.trim()) {
    formError.value = '请填写连接名称和主机地址'
    return
  }
  busy.value = true
  formError.value = ''
  try {
    const body = { ...form, port: Number(form.port) }
    if (editing.value) {
      await api(`/api/admin/connections/${encodeURIComponent(editing.value.id)}`, { method: 'PUT', body })
      message.success('连接已更新')
    } else {
      await api('/api/admin/connections', { method: 'POST', body })
      message.success('连接已创建')
    }
    open.value = false
    await load()
  } catch (err) {
    formError.value = err instanceof Error ? err.message : '保存失败'
  } finally {
    busy.value = false
  }
}

async function remove(item: AdminConnection) {
  try {
    await api(`/api/admin/connections/${encodeURIComponent(item.id)}`, { method: 'DELETE' })
    message.success('连接已删除')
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
          <a-select v-model:value="type" style="width: 140px">
            <a-select-option v-for="item in typeOptions" :key="item" :value="item">{{ item }}</a-select-option>
          </a-select>
          <a-input-search
            v-model:value="keyword"
            placeholder="搜索名称、主机、用户"
            style="width: 260px"
            allow-clear
            @search="load"
          />
        </a-space>
        <a-space>
          <a-button :loading="loading" @click="load">
            <template #icon><ReloadOutlined /></template>
            刷新
          </a-button>
          <a-button type="primary" @click="create">
            <template #icon><PlusOutlined /></template>
            新建连接
          </a-button>
        </a-space>
      </div>
    </a-card>

    <a-alert v-if="error" :message="error" type="error" show-icon />

    <a-card :bordered="false">
      <a-table
        :columns="columns"
        :data-source="rows"
        :loading="loading"
        :pagination="pagination"
        :scroll="{ x: 960 }"
        row-key="id"
        size="middle"
        @change="onTableChange"
      >
        <template #bodyCell="{ column, record }">
          <template v-if="column.key === 'type'">
            <a-tag :color="typeColors[record.type] || 'default'">{{ typeName(record.type) }}</a-tag>
          </template>
          <template v-else-if="column.key === 'name'">
            <strong>{{ record.name }}</strong>
          </template>
          <template v-else-if="column.key === 'address'">
            <span class="adm-mono" :title="address(record)">{{ address(record) }}</span>
          </template>
          <template v-else-if="column.key === 'owner'">
            {{ record.owner || '—' }}
          </template>
          <template v-else-if="column.key === 'username'">
            {{ record.username || '—' }}
          </template>
          <template v-else-if="column.key === 'createdAt'">
            {{ formatShortTime(record.createdAt) }}
          </template>
          <template v-else-if="column.key === 'action'">
            <a-space :size="4">
              <a-button type="link" size="small" @click="edit(record)">编辑</a-button>
              <a-popconfirm :title="`确定删除连接「${record.name}」吗？`" @confirm="remove(record)">
                <a-button type="link" size="small" danger>删除</a-button>
              </a-popconfirm>
            </a-space>
          </template>
        </template>
      </a-table>
    </a-card>

    <a-modal
      v-model:open="open"
      :title="editing ? '编辑连接' : '新建连接'"
      :confirm-loading="busy"
      ok-text="保存"
      @ok="save"
    >
      <a-alert v-if="formError" :message="formError" type="error" show-icon style="margin-bottom: 16px" />
      <a-form layout="vertical" :model="form">
        <a-row :gutter="12">
          <a-col :span="14">
            <a-form-item label="名称" required>
              <a-input v-model:value="form.name" placeholder="连接名称" />
            </a-form-item>
          </a-col>
          <a-col :span="10">
            <a-form-item label="类型">
              <a-select v-model:value="form.type">
                <a-select-option v-for="item in types" :key="item" :value="item">{{ typeName(item) }}</a-select-option>
                <a-select-option v-if="form.type && !types.includes(form.type)" :value="form.type">{{ typeName(form.type) }}</a-select-option>
              </a-select>
            </a-form-item>
          </a-col>
        </a-row>
        <a-form-item label="所属用户">
          <a-input v-model:value="form.owner" placeholder="对应用户名，默认当前管理员" />
        </a-form-item>
        <a-row :gutter="12">
          <a-col :span="16">
            <a-form-item label="主机" required>
              <a-input v-model:value="form.host" placeholder="127.0.0.1" />
            </a-form-item>
          </a-col>
          <a-col :span="8">
            <a-form-item label="端口" required>
              <a-input-number v-model:value="form.port" :min="0" :max="65535" style="width: 100%" />
            </a-form-item>
          </a-col>
        </a-row>
        <a-form-item label="账号">
          <a-input v-model:value="form.username" placeholder="数据库或服务器用户名" />
        </a-form-item>
        <a-form-item label="库名 / 备注">
          <a-input v-model:value="form.remark" placeholder="可选备注" />
        </a-form-item>
      </a-form>
    </a-modal>
  </div>
</template>
