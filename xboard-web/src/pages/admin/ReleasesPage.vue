<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { CloudServerOutlined, PlusOutlined, ReloadOutlined, UploadOutlined } from '@ant-design/icons-vue'
import { message } from 'ant-design-vue'
import { api, uploadRelease } from '../../admin/api'
import { formatTime, type AdminRelease } from '../../admin/types'
import AdminSoftVersionsTab from '../../components/AdminSoftVersionsTab.vue'

const activeTab = ref<'releases' | 'soft'>('releases')

const PLATFORM_LABEL: Record<string, string> = { mac: 'Mac', windows: 'Windows', linux: 'Linux' }
const CHANNELS: Record<string, { id: string; label: string }[]> = {
  mac: [
    { id: 'apple', label: 'Apple 芯片' },
    { id: 'intel', label: 'Intel 芯片' },
  ],
  windows: [
    { id: 'installer', label: '安装版' },
    { id: 'portable', label: '便携版' },
  ],
  linux: [
    { id: 'deb', label: 'Deb' },
    { id: 'appimage', label: 'AppImage' },
    { id: 'rpm', label: 'RPM' },
  ],
}

const rows = ref<AdminRelease[]>([])
const loading = ref(false)
const error = ref('')
const formError = ref('')
const open = ref(false)
const busy = ref(false)
const uploading = ref(false)
const fileInput = ref<HTMLInputElement | null>(null)
const editing = ref<AdminRelease | null>(null)
const pickedName = ref('')
const form = reactive({
  version: '',
  platform: 'mac',
  channel: 'apple',
  filename: '',
  filepath: '',
  sizeBytes: 0,
  sizeLabel: '',
  notes: '',
  forceUpdate: false,
  status: 'active' as 'active' | 'disabled',
})

const columns = [
  { title: '版本', dataIndex: 'version', key: 'version', width: 110 },
  { title: '平台', dataIndex: 'platform', key: 'platform', width: 100 },
  { title: '类型', dataIndex: 'channel', key: 'channel', width: 115 },
  { title: '安装包', dataIndex: 'filename', key: 'filename', width: 260, ellipsis: true },
  { title: '更新策略', dataIndex: 'forceUpdate', key: 'forceUpdate', width: 105 },
  { title: '状态', dataIndex: 'status', key: 'status', width: 100 },
  { title: '发布时间', dataIndex: 'createdAt', key: 'createdAt', width: 165 },
  { title: '操作', key: 'action', width: 180, fixed: 'right' as const },
]

const channelOptions = computed(() => CHANNELS[form.platform] ?? [])

const pagination = computed(() => ({
  defaultPageSize: 10,
  showSizeChanger: true,
  pageSizeOptions: ['10', '20', '50'],
  showTotal: (total: number) => `共 ${total} 条`,
}))

function channelLabel(platform: string, channel: string) {
  return CHANNELS[platform]?.find((item) => item.id === channel)?.label || channel
}

function guessChannel(name: string, platform: string) {
  const lower = name.toLowerCase()
  if (platform === 'mac') return /intel|x64|amd64|x86_64/.test(lower) && !/aarch|arm/.test(lower) ? 'intel' : 'apple'
  if (platform === 'windows') return /portable|zip/.test(lower) ? 'portable' : 'installer'
  if (lower.endsWith('.rpm')) return 'rpm'
  if (lower.endsWith('.appimage')) return 'appimage'
  return 'deb'
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const data = await api<{ releases: AdminRelease[] }>('/api/admin/releases')
    rows.value = data.releases
  } catch (err) {
    error.value = err instanceof Error ? err.message : '加载失败'
  } finally {
    loading.value = false
  }
}

onMounted(load)

function create() {
  editing.value = null
  Object.assign(form, {
    version: '',
    platform: 'mac',
    channel: 'apple',
    filename: '',
    filepath: '',
    sizeBytes: 0,
    sizeLabel: '',
    notes: '',
    forceUpdate: false,
    status: 'active',
  })
  pickedName.value = ''
  formError.value = ''
  open.value = true
}

function edit(item: AdminRelease) {
  editing.value = item
  Object.assign(form, {
    version: item.version,
    platform: item.platform,
    channel: item.channel,
    filename: item.filename,
    filepath: '',
    sizeBytes: item.sizeBytes,
    sizeLabel: item.sizeLabel,
    notes: item.notes,
    forceUpdate: item.forceUpdate,
    status: item.status,
  })
  pickedName.value = item.filename
  formError.value = ''
  open.value = true
}

function onPlatform() {
  const options = CHANNELS[form.platform] ?? []
  if (!options.some((item) => item.id === form.channel)) form.channel = options[0]?.id ?? ''
}

async function onPick(event: Event) {
  const file = (event.target as HTMLInputElement).files?.[0]
  if (!file) return
  uploading.value = true
  formError.value = ''
  try {
    const data = await uploadRelease(file)
    form.filename = data.filename
    form.filepath = data.filepath
    form.sizeBytes = data.sizeBytes
    form.sizeLabel = data.sizeLabel
    pickedName.value = file.name
    form.channel = guessChannel(file.name, form.platform)
    message.success('安装包上传成功')
  } catch (err) {
    formError.value = err instanceof Error ? err.message : '上传失败'
  } finally {
    uploading.value = false
    if (fileInput.value) fileInput.value.value = ''
  }
}

async function save() {
  if (!form.version.trim()) {
    formError.value = '请填写版本号'
    return
  }
  if (!editing.value && !form.filepath) {
    formError.value = '请先上传安装包'
    return
  }
  busy.value = true
  formError.value = ''
  try {
    if (editing.value) {
      await api(`/api/admin/releases/${editing.value.id}`, { method: 'PUT', body: { ...form } })
      message.success('版本已更新')
    } else {
      await api('/api/admin/releases', { method: 'POST', body: { ...form } })
      message.success('版本已发布')
    }
    open.value = false
    await load()
  } catch (err) {
    formError.value = err instanceof Error ? err.message : '保存失败'
  } finally {
    busy.value = false
  }
}

async function toggle(item: AdminRelease) {
  try {
    await api(`/api/admin/releases/${item.id}`, {
      method: 'PUT',
      body: {
        ...item,
        forceUpdate: item.forceUpdate,
        sizeBytes: item.sizeBytes,
        status: item.status === 'active' ? 'disabled' : 'active',
      },
    })
    message.success(item.status === 'active' ? '已下架' : '已发布')
    await load()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '更新失败')
  }
}

async function remove(item: AdminRelease) {
  try {
    await api(`/api/admin/releases/${item.id}`, { method: 'DELETE' })
    message.success('版本已删除')
    await load()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '删除失败')
  }
}
</script>

<template>
  <div class="adm-page-stack">
    <a-card :bordered="false" :body-style="{ padding: '4px 20px 0' }">
      <a-tabs v-model:activeKey="activeTab" style="margin-bottom: -16px">
        <a-tab-pane key="releases" tab="客户端安装包" />
        <a-tab-pane key="soft">
          <template #tab>
            <span>
              <CloudServerOutlined style="margin-right: 6px" />
              软件源版本
            </span>
          </template>
        </a-tab-pane>
      </a-tabs>
    </a-card>

    <AdminSoftVersionsTab v-if="activeTab === 'soft'" />

    <template v-else>
    <a-card :bordered="false" class="adm-toolbar-card">
      <div class="adm-toolbar-row">
        <span class="adm-sub-text">发布后会出现在官网下载区。勾选「强制更新」后，客户端可按此版本要求用户必须升级。</span>
        <a-space>
          <a-button :loading="loading" @click="load">
            <template #icon><ReloadOutlined /></template>
            刷新
          </a-button>
          <a-button type="primary" @click="create">
            <template #icon><PlusOutlined /></template>
            上传版本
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
        :scroll="{ x: 1080 }"
        row-key="id"
        size="middle"
      >
        <template #bodyCell="{ column, record }">
          <template v-if="column.key === 'version'">
            <a-tag color="blue">v{{ record.version }}</a-tag>
          </template>
          <template v-else-if="column.key === 'platform'">
            {{ PLATFORM_LABEL[record.platform] || record.platform }}
          </template>
          <template v-else-if="column.key === 'channel'">
            <a-tag>{{ channelLabel(record.platform, record.channel) }}</a-tag>
          </template>
          <template v-else-if="column.key === 'filename'">
            <a :href="record.url" target="_blank" rel="noreferrer">{{ record.filename }}</a>
            <span class="adm-sub-text" style="margin-left: 6px">{{ record.sizeLabel }}</span>
          </template>
          <template v-else-if="column.key === 'forceUpdate'">
            <a-tag :color="record.forceUpdate ? 'warning' : 'default'">
              {{ record.forceUpdate ? '强制更新' : '可选更新' }}
            </a-tag>
          </template>
          <template v-else-if="column.key === 'status'">
            <a-tag :color="record.status === 'active' ? 'success' : 'default'">
              {{ record.status === 'active' ? '已发布' : '未发布' }}
            </a-tag>
          </template>
          <template v-else-if="column.key === 'createdAt'">
            {{ formatTime(record.createdAt) }}
          </template>
          <template v-else-if="column.key === 'action'">
            <a-space :size="4">
              <a-button type="link" size="small" @click="toggle(record)">{{ record.status === 'active' ? '下架' : '发布' }}</a-button>
              <a-button type="link" size="small" @click="edit(record)">编辑</a-button>
              <a-popconfirm
                :title="`确定删除 ${record.version} / ${channelLabel(record.platform, record.channel)} 吗？`"
                @confirm="remove(record)"
              >
                <a-button type="link" size="small" danger>删除</a-button>
              </a-popconfirm>
            </a-space>
          </template>
        </template>
      </a-table>
    </a-card>

    <a-modal
      v-model:open="open"
      :title="editing ? '编辑版本' : '上传版本'"
      :confirm-loading="busy || uploading"
      width="560px"
      ok-text="保存"
      @ok="save"
    >
      <a-alert v-if="formError" :message="formError" type="error" show-icon style="margin-bottom: 16px" />
      <a-form layout="vertical" :model="form">
        <a-row :gutter="12">
          <a-col :span="12">
            <a-form-item label="版本号" required>
              <a-input v-model:value="form.version" placeholder="1.0.0" />
            </a-form-item>
          </a-col>
          <a-col :span="12">
            <a-form-item label="平台">
              <a-select v-model:value="form.platform" @change="onPlatform">
                <a-select-option value="mac">Mac</a-select-option>
                <a-select-option value="windows">Windows</a-select-option>
                <a-select-option value="linux">Linux</a-select-option>
              </a-select>
            </a-form-item>
          </a-col>
        </a-row>
        <a-form-item label="安装包类型">
          <a-select v-model:value="form.channel">
            <a-select-option v-for="item in channelOptions" :key="item.id" :value="item.id">{{ item.label }}</a-select-option>
          </a-select>
        </a-form-item>
        <a-form-item label="安装包文件" :required="!editing">
          <a-space>
            <a-button :loading="uploading" @click="fileInput?.click()">
              <template #icon><UploadOutlined /></template>
              {{ pickedName ? '重新选择' : '选择文件' }}
            </a-button>
            <span v-if="pickedName" class="adm-sub-text">
              {{ pickedName }}{{ form.sizeLabel ? ` · ${form.sizeLabel}` : '' }}
            </span>
          </a-space>
          <input
            ref="fileInput"
            type="file"
            accept=".dmg,.pkg,.exe,.msi,.zip,.deb,.rpm,.AppImage,.appimage"
            style="display: none"
            @change="onPick"
          />
        </a-form-item>
        <a-form-item label="更新说明">
          <a-textarea v-model:value="form.notes" :rows="3" placeholder="可选，例如修复 SSH 文件右键菜单" />
        </a-form-item>
        <a-row :gutter="12" align="middle">
          <a-col :span="12">
            <a-form-item label="状态" style="margin-bottom: 0">
              <a-select v-model:value="form.status">
                <a-select-option value="active">发布到下载页</a-select-option>
                <a-select-option value="disabled">暂不发布</a-select-option>
              </a-select>
            </a-form-item>
          </a-col>
          <a-col :span="12" style="padding-top: 22px">
            <a-checkbox v-model:checked="form.forceUpdate">强制更新（低于此版本必须升级）</a-checkbox>
          </a-col>
        </a-row>
      </a-form>
    </a-modal>
    </template>
  </div>
</template>
