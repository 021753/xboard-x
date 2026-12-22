<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { CloudSyncOutlined, CopyOutlined, PlusOutlined, ReloadOutlined, SearchOutlined } from '@ant-design/icons-vue'
import { message, type TablePaginationConfig } from 'ant-design-vue'
import { api } from '../admin/api'
import { formatTime } from '../admin/types'

interface CatalogItem {
  id: string
  name: string
  category: string
  upstreamApp: string
}

interface SoftVersionRow {
  id: number
  softId: string
  os: string
  arch: string
  version: string
  mVersion: string
  url: string
  mirrorUrl: string
  status: 'active' | 'disabled' | string
  sortOrder: number
  source: 'sync' | 'manual' | string
  updatedAt: string | null
  createdAt: string | null
}

interface SoftVersionsResp {
  total: number
  pageNo: number
  pageSize: number
  catalog: CatalogItem[]
  softCounts: Record<string, number>
  items: SoftVersionRow[]
}

const data = ref<SoftVersionsResp | null>(null)
const loading = ref(false)
const syncing = ref(false)
const error = ref('')
const softId = ref<string | undefined>(undefined)
const statusFilter = ref<'all' | 'active' | 'disabled'>('all')
const query = ref('')
const pageNo = ref(1)
const pageSize = ref(20)

const modalOpen = ref(false)
const saving = ref(false)
const formError = ref('')
const editing = ref<SoftVersionRow | null>(null)
const form = reactive({
  softId: 'postgresql',
  os: 'win',
  arch: 'x86',
  version: '',
  url: '',
  mirrorUrl: '',
  status: 'active' as 'active' | 'disabled',
  sortOrder: 0,
})

const catalog = computed(() => data.value?.catalog ?? [])
const softCounts = computed(() => data.value?.softCounts ?? {})
const nameMap = computed(() => {
  const map: Record<string, string> = {}
  for (const item of catalog.value) map[item.id] = item.name
  return map
})

const columns = [
  { title: '软件', dataIndex: 'softId', key: 'softId', width: 135 },
  { title: '版本', dataIndex: 'version', key: 'version', width: 110 },
  { title: '下载地址 / 镜像', dataIndex: 'url', key: 'url', ellipsis: true },
  { title: '来源', dataIndex: 'source', key: 'source', width: 95 },
  { title: '状态', dataIndex: 'status', key: 'status', width: 85 },
  { title: '排序', dataIndex: 'sortOrder', key: 'sortOrder', width: 70 },
  { title: '更新时间', dataIndex: 'updatedAt', key: 'updatedAt', width: 160 },
  { title: '操作', key: 'action', width: 170, fixed: 'right' as const },
]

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
  const qs = new URLSearchParams({
    os: 'win',
    status: statusFilter.value,
    p: String(pageNo.value),
    pageSize: String(pageSize.value),
  })
  if (softId.value) qs.set('softId', softId.value)
  if (query.value.trim()) qs.set('q', query.value.trim())
  try {
    const res = await api<SoftVersionsResp>(`/api/admin/soft-versions?${qs}`)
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

async function syncFromUpstream(targetSoftId?: string) {
  syncing.value = true
  try {
    const res = await api<{
      ok: boolean
      syncedCount: number
      targetCount: number
      failed: { softId: string; name: string; error: string }[]
    }>('/api/admin/soft-versions/sync', {
      method: 'POST',
      body: targetSoftId ? { softId: targetSoftId, os: 'win', arch: 'x86' } : { os: 'win', arch: 'x86' },
    })
    if (res.failed.length) {
      message.warning(
        `同步完成：入库 ${res.syncedCount} 个版本，${res.failed.length} 个软件同步失败（${res.failed
          .slice(0, 3)
          .map((f) => f.name)
          .join('、')}）`,
      )
    } else {
      message.success(`同步成功：共更新 ${res.syncedCount} 个版本到数据库`)
    }
    pageNo.value = 1
    await load()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '同步失败')
  } finally {
    syncing.value = false
  }
}

function openCreate() {
  editing.value = null
  form.softId = softId.value || 'postgresql'
  form.os = 'win'
  form.arch = 'x86'
  form.version = ''
  form.url = ''
  form.mirrorUrl = ''
  form.status = 'active'
  form.sortOrder = 0
  formError.value = ''
  modalOpen.value = true
}

function openEdit(item: SoftVersionRow) {
  editing.value = item
  form.softId = item.softId
  form.os = item.os
  form.arch = item.arch
  form.version = item.version
  form.url = item.url
  form.mirrorUrl = item.mirrorUrl
  form.status = item.status === 'disabled' ? 'disabled' : 'active'
  form.sortOrder = item.sortOrder
  formError.value = ''
  modalOpen.value = true
}

async function save() {
  if (!form.softId || !form.version.trim() || !form.url.trim()) {
    formError.value = '请填写软件、版本号和下载地址'
    return
  }
  saving.value = true
  formError.value = ''
  try {
    if (editing.value) {
      await api(`/api/admin/soft-versions/${editing.value.id}`, {
        method: 'PUT',
        body: {
          version: form.version.trim(),
          url: form.url.trim(),
          mirrorUrl: form.mirrorUrl.trim(),
          status: form.status,
          sortOrder: form.sortOrder,
        },
      })
      message.success('版本已更新')
    } else {
      await api('/api/admin/soft-versions', {
        method: 'POST',
        body: {
          softId: form.softId,
          os: form.os,
          arch: form.arch,
          version: form.version.trim(),
          url: form.url.trim(),
          mirrorUrl: form.mirrorUrl.trim(),
          status: form.status,
          sortOrder: form.sortOrder,
        },
      })
      message.success('版本已添加')
    }
    modalOpen.value = false
    await load()
  } catch (err) {
    formError.value = err instanceof Error ? err.message : '保存失败'
  } finally {
    saving.value = false
  }
}

async function toggleStatus(item: SoftVersionRow) {
  try {
    await api(`/api/admin/soft-versions/${item.id}`, {
      method: 'PUT',
      body: { status: item.status === 'active' ? 'disabled' : 'active' },
    })
    message.success(item.status === 'active' ? '已停用' : '已启用')
    await load()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '操作失败')
  }
}

async function removeItem(item: SoftVersionRow) {
  try {
    await api(`/api/admin/soft-versions/${item.id}`, { method: 'DELETE' })
    message.success('已删除')
    await load()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '删除失败')
  }
}

async function copyUrl(url: string) {
  try {
    await navigator.clipboard.writeText(url)
    message.success('地址已复制')
  } catch {
    message.error('复制失败')
  }
}

watch([softId, statusFilter], () => {
  pageNo.value = 1
  void load()
})

onMounted(load)
</script>

<template>
  <div class="adm-page-stack">
    <a-card :bordered="false" class="adm-toolbar-card">
      <div class="adm-toolbar-row" style="flex-wrap: wrap; gap: 12px">
        <span class="adm-sub-text">
          客户端「软件服务」优先从此处数据库拉取版本列表与下载地址；支持一键从上游同步最新版本号，也可手动填写自定义国内镜像加速直链。
        </span>
        <a-space wrap>
          <a-button :loading="loading" @click="load">
            <template #icon><ReloadOutlined /></template>
            刷新
          </a-button>
          <a-button
            v-if="softId"
            :loading="syncing"
            @click="syncFromUpstream(softId)"
          >
            <template #icon><CloudSyncOutlined /></template>
            同步当前软件
          </a-button>
          <a-button type="primary" ghost :loading="syncing" @click="syncFromUpstream()">
            <template #icon><CloudSyncOutlined /></template>
            一键同步全部上游版本
          </a-button>
          <a-button type="primary" @click="openCreate">
            <template #icon><PlusOutlined /></template>
            新增版本
          </a-button>
        </a-space>
      </div>
    </a-card>

    <a-card :bordered="false" class="adm-toolbar-card">
      <a-space wrap>
        <a-select
          v-model:value="softId"
          allow-clear
          show-search
          placeholder="全部软件"
          style="width: 200px"
        >
          <a-select-option v-for="item in catalog" :key="item.id" :value="item.id">
            {{ item.name }}（{{ softCounts[item.id] || 0 }}）
          </a-select-option>
        </a-select>
        <a-radio-group v-model:value="statusFilter" button-style="solid">
          <a-radio-button value="all">全部</a-radio-button>
          <a-radio-button value="active">启用</a-radio-button>
          <a-radio-button value="disabled">停用</a-radio-button>
        </a-radio-group>
        <a-input
          v-model:value="query"
          placeholder="搜索版本号 / 下载地址"
          allow-clear
          style="width: 220px"
          @pressEnter="pageNo = 1; load()"
        />
        <a-button @click="pageNo = 1; load()">
          <template #icon><SearchOutlined /></template>
          搜索
        </a-button>
      </a-space>
    </a-card>

    <a-alert v-if="error" :message="error" type="error" show-icon />

    <a-card :bordered="false">
      <a-table
        :columns="columns"
        :data-source="data?.items || []"
        :loading="loading"
        :pagination="pagination"
        :scroll="{ x: 1120 }"
        row-key="id"
        size="middle"
        @change="onTableChange"
      >
        <template #bodyCell="{ column, record }">
          <template v-if="column.key === 'softId'">
            <strong>{{ nameMap[record.softId] || record.softId }}</strong>
            <div class="adm-sub-text adm-mono" style="font-size: 12px">{{ record.softId }}</div>
          </template>
          <template v-else-if="column.key === 'version'">
            <a-tag color="blue">{{ record.version }}</a-tag>
          </template>
          <template v-else-if="column.key === 'url'">
            <div style="display: flex; align-items: center; gap: 6px; min-width: 0">
              <span class="adm-mono" style="overflow: hidden; text-overflow: ellipsis; white-space: nowrap">
                {{ record.url }}
              </span>
              <a-button type="text" size="small" @click="copyUrl(record.url)">
                <template #icon><CopyOutlined /></template>
              </a-button>
            </div>
            <div v-if="record.mirrorUrl" class="adm-sub-text adm-mono" style="font-size: 12px; color: #16a34a">
              镜像优先：{{ record.mirrorUrl }}
            </div>
          </template>
          <template v-else-if="column.key === 'source'">
            <a-tag :color="record.source === 'manual' ? 'purple' : 'default'">
              {{ record.source === 'manual' ? '手动维护' : '上游同步' }}
            </a-tag>
          </template>
          <template v-else-if="column.key === 'status'">
            <a-tag :color="record.status === 'active' ? 'success' : 'default'">
              {{ record.status === 'active' ? '启用' : '停用' }}
            </a-tag>
          </template>
          <template v-else-if="column.key === 'updatedAt'">
            {{ formatTime(record.updatedAt || record.createdAt) }}
          </template>
          <template v-else-if="column.key === 'action'">
            <a-space :size="4">
              <a-button type="link" size="small" @click="toggleStatus(record)">
                {{ record.status === 'active' ? '停用' : '启用' }}
              </a-button>
              <a-button type="link" size="small" @click="openEdit(record)">编辑</a-button>
              <a-popconfirm :title="`确定删除 ${record.softId} ${record.version} 吗？`" @confirm="removeItem(record)">
                <a-button type="link" size="small" danger>删除</a-button>
              </a-popconfirm>
            </a-space>
          </template>
        </template>
      </a-table>
    </a-card>

    <a-modal
      v-model:open="modalOpen"
      :title="editing ? '编辑软件版本' : '新增软件版本'"
      :confirm-loading="saving"
      width="560px"
      ok-text="保存"
      @ok="save"
    >
      <a-alert v-if="formError" :message="formError" type="error" show-icon style="margin-bottom: 16px" />
      <a-form layout="vertical" :model="form">
        <a-row :gutter="12">
          <a-col :span="12">
            <a-form-item label="所属软件" required>
              <a-select v-model:value="form.softId" show-search :disabled="Boolean(editing)">
                <a-select-option v-for="item in catalog" :key="item.id" :value="item.id">
                  {{ item.name }} ({{ item.id }})
                </a-select-option>
              </a-select>
            </a-form-item>
          </a-col>
          <a-col :span="12">
            <a-form-item label="版本号" required>
              <a-input v-model:value="form.version" placeholder="例如 19.0 / 8.4.4" />
            </a-form-item>
          </a-col>
        </a-row>
        <a-form-item label="主下载地址 (URL)" required>
          <a-input v-model:value="form.url" placeholder="https://..." />
        </a-form-item>
        <a-form-item label="自定义国内镜像地址（可选，填写后客户端优先从此地址下载）">
          <a-input v-model:value="form.mirrorUrl" placeholder="例如自己的 OSS / CDN 直链，留空则自动按主地址下载" />
        </a-form-item>
        <a-row :gutter="12">
          <a-col :span="12">
            <a-form-item label="状态">
              <a-select v-model:value="form.status">
                <a-select-option value="active">启用</a-select-option>
                <a-select-option value="disabled">停用</a-select-option>
              </a-select>
            </a-form-item>
          </a-col>
          <a-col :span="12">
            <a-form-item label="排序（越小越靠前）">
              <a-input-number v-model:value="form.sortOrder" style="width: 100%" />
            </a-form-item>
          </a-col>
        </a-row>
      </a-form>
    </a-modal>
  </div>
</template>
