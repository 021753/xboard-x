<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { PlusOutlined, ReloadOutlined, UploadOutlined } from '@ant-design/icons-vue'
import { message } from 'ant-design-vue'
import { api, uploadImage } from '../../admin/api'
import { formatTime, type AdminAd } from '../../admin/types'

const rows = ref<AdminAd[]>([])
const loading = ref(false)
const error = ref('')
const formError = ref('')
const open = ref(false)
const busy = ref(false)
const uploading = ref(false)
const fileInput = ref<HTMLInputElement | null>(null)
const editing = ref<AdminAd | null>(null)
const slots = ['客户端侧栏', '首页横幅', '下载区', '文档页', '定价页']
const form = reactive({
  title: '',
  slot: '客户端侧栏',
  content: '',
  link: '',
  image: '',
  status: 'active',
  startAt: '',
  endAt: '',
})

const columns = [
  { title: '广告图', key: 'image', width: 110 },
  { title: '标题与文案', key: 'title', width: 260 },
  { title: '广告位', dataIndex: 'slot', key: 'slot', width: 120 },
  { title: '状态', dataIndex: 'status', key: 'status', width: 100 },
  { title: '点击统计', key: 'clicks', width: 130 },
  { title: '创建时间', dataIndex: 'createdAt', key: 'createdAt', width: 165 },
  { title: '操作', key: 'action', width: 180, fixed: 'right' as const },
]

const pagination = computed(() => ({
  defaultPageSize: 10,
  showSizeChanger: true,
  pageSizeOptions: ['10', '20', '50'],
  showTotal: (total: number) => `共 ${total} 条`,
}))

async function load() {
  loading.value = true
  error.value = ''
  try {
    const data = await api<{ ads: AdminAd[] }>('/api/admin/ads')
    rows.value = data.ads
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
    title: '',
    slot: '客户端侧栏',
    content: '',
    link: '',
    image: '',
    status: 'active',
    startAt: '',
    endAt: '',
  })
  formError.value = ''
  open.value = true
}

function edit(item: AdminAd) {
  editing.value = item
  Object.assign(form, item)
  formError.value = ''
  open.value = true
}

async function onPick(event: Event) {
  const file = (event.target as HTMLInputElement).files?.[0]
  if (!file) return
  uploading.value = true
  formError.value = ''
  try {
    const data = await uploadImage(file)
    form.image = data.url
    message.success('图片已上传')
  } catch (err) {
    formError.value = err instanceof Error ? err.message : '上传失败'
  } finally {
    uploading.value = false
    if (fileInput.value) fileInput.value.value = ''
  }
}

async function save() {
  if (!form.title.trim() || !form.content.trim()) {
    formError.value = '请填写广告标题和文案'
    return
  }
  busy.value = true
  formError.value = ''
  try {
    if (editing.value) {
      await api(`/api/admin/ads/${editing.value.id}`, { method: 'PUT', body: { ...form } })
      message.success('广告已更新')
    } else {
      await api('/api/admin/ads', { method: 'POST', body: { ...form } })
      message.success('广告已创建')
    }
    open.value = false
    await load()
  } catch (err) {
    formError.value = err instanceof Error ? err.message : '保存失败'
  } finally {
    busy.value = false
  }
}

async function toggle(item: AdminAd) {
  try {
    await api(`/api/admin/ads/${item.id}`, {
      method: 'PUT',
      body: { ...item, status: item.status === 'active' ? 'disabled' : 'active' },
    })
    message.success(item.status === 'active' ? '已停用' : '已启用')
    await load()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '更新失败')
  }
}

async function remove(item: AdminAd) {
  try {
    await api(`/api/admin/ads/${item.id}`, { method: 'DELETE' })
    message.success('广告已删除')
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
        <span class="adm-sub-text">广告图会上传到图床后写入数据库。停用后不再计入在投广告。</span>
        <a-space>
          <a-button :loading="loading" @click="load">
            <template #icon><ReloadOutlined /></template>
            刷新
          </a-button>
          <a-button type="primary" @click="create">
            <template #icon><PlusOutlined /></template>
            新建广告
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
        :scroll="{ x: 1020 }"
        row-key="id"
        size="middle"
      >
        <template #bodyCell="{ column, record }">
          <template v-if="column.key === 'image'">
            <a-image
              v-if="record.image"
              :src="record.image"
              :width="76"
              :height="44"
              style="object-fit: cover; border-radius: 6px"
            />
            <span v-else class="adm-sub-text">暂无图片</span>
          </template>
          <template v-else-if="column.key === 'title'">
            <div><strong>{{ record.title }}</strong></div>
            <div class="adm-sub-text">{{ record.content }}</div>
            <div v-if="record.link" class="adm-sub-text adm-mono">跳转：{{ record.link }}</div>
          </template>
          <template v-else-if="column.key === 'slot'">
            <a-tag color="blue">{{ record.slot }}</a-tag>
          </template>
          <template v-else-if="column.key === 'status'">
            <a-tag :color="record.status === 'active' ? 'success' : 'default'">
              {{ record.status === 'active' ? '投放中' : '已停用' }}
            </a-tag>
          </template>
          <template v-else-if="column.key === 'clicks'">
            <div><strong>{{ record.clicks || 0 }}</strong> 次</div>
            <div class="adm-sub-text">今日 {{ record.clicksToday || 0 }}</div>
          </template>
          <template v-else-if="column.key === 'createdAt'">
            {{ formatTime(record.createdAt) }}
          </template>
          <template v-else-if="column.key === 'action'">
            <a-space :size="4">
              <a-button type="link" size="small" @click="toggle(record)">{{ record.status === 'active' ? '停用' : '启用' }}</a-button>
              <a-button type="link" size="small" @click="edit(record)">编辑</a-button>
              <a-popconfirm :title="`确定删除广告「${record.title}」吗？`" @confirm="remove(record)">
                <a-button type="link" size="small" danger>删除</a-button>
              </a-popconfirm>
            </a-space>
          </template>
        </template>
      </a-table>
    </a-card>

    <a-modal
      v-model:open="open"
      :title="editing ? '编辑广告' : '新建广告'"
      :confirm-loading="busy"
      width="560px"
      ok-text="保存"
      @ok="save"
    >
      <a-alert v-if="formError" :message="formError" type="error" show-icon style="margin-bottom: 16px" />
      <a-form layout="vertical" :model="form">
        <a-row :gutter="12">
          <a-col :span="14">
            <a-form-item label="标题" required>
              <a-input v-model:value="form.title" />
            </a-form-item>
          </a-col>
          <a-col :span="10">
            <a-form-item label="广告位">
              <a-select v-model:value="form.slot">
                <a-select-option v-for="item in slots" :key="item" :value="item">{{ item }}</a-select-option>
              </a-select>
            </a-form-item>
          </a-col>
        </a-row>
        <a-form-item label="文案" required>
          <a-textarea v-model:value="form.content" :rows="3" />
        </a-form-item>
        <a-form-item label="跳转链接">
          <a-input v-model:value="form.link" placeholder="https://example.com 或 /pricing" />
        </a-form-item>
        <a-form-item label="广告图片">
          <a-space>
            <a-button :loading="uploading" @click="fileInput?.click()">
              <template #icon><UploadOutlined /></template>
              {{ form.image ? '更换图片' : '选择图片' }}
            </a-button>
            <a-button v-if="form.image" danger ghost @click="form.image = ''">移除</a-button>
          </a-space>
          <input ref="fileInput" type="file" accept="image/*" style="display: none" @change="onPick" />
          <div v-if="form.image" style="margin-top: 10px">
            <a-image :src="form.image" :height="90" style="border-radius: 8px; object-fit: cover" />
          </div>
        </a-form-item>
        <a-row :gutter="12">
          <a-col :span="8">
            <a-form-item label="开始日期">
              <a-input v-model:value="form.startAt" type="date" />
            </a-form-item>
          </a-col>
          <a-col :span="8">
            <a-form-item label="结束日期">
              <a-input v-model:value="form.endAt" type="date" />
            </a-form-item>
          </a-col>
          <a-col :span="8">
            <a-form-item label="状态">
              <a-select v-model:value="form.status">
                <a-select-option value="active">投放中</a-select-option>
                <a-select-option value="disabled">停用</a-select-option>
              </a-select>
            </a-form-item>
          </a-col>
        </a-row>
      </a-form>
    </a-modal>
  </div>
</template>
