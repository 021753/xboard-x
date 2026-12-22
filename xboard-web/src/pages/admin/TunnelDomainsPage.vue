<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import {
  CheckCircleOutlined,
  PlusOutlined,
  ReloadOutlined,
  SafetyCertificateOutlined,
} from '@ant-design/icons-vue'
import { message } from 'ant-design-vue'
import { api } from '../../admin/api'

interface TunnelDomainItem {
  id: number
  name: string
  domain: string
  zoneId: string
  accountId: string
  hasToken: boolean
  apiTokenMasked: string
  isDefault: boolean
  sortOrder: number
  createdAt: string | null
  updatedAt: string | null
}

const loading = ref(false)
const usingExternalDb = ref(false)
const items = ref<TunnelDomainItem[]>([])
const verifyingId = ref<number | null>(null)

const modalOpen = ref(false)
const saving = ref(false)
const editingId = ref<number | null>(null)
const form = reactive({
  name: '',
  domain: '',
  zoneId: '',
  accountId: '',
  apiToken: '',
  isDefault: false,
  sortOrder: 0,
})

const columns = [
  { title: '名称 / 域名', key: 'domain', width: 240 },
  { title: 'Cloudflare Zone ID', dataIndex: 'zoneId', key: 'zoneId', ellipsis: true },
  { title: 'Account ID', dataIndex: 'accountId', key: 'accountId', ellipsis: true },
  { title: 'API Token', key: 'token', width: 150 },
  { title: '默认', key: 'isDefault', width: 90 },
  { title: '排序', dataIndex: 'sortOrder', key: 'sortOrder', width: 70 },
  { title: '更新时间', key: 'updatedAt', width: 160 },
  { title: '操作', key: 'actions', width: 230 },
]

function formatTime(iso: string | null) {
  if (!iso) return '—'
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return '—'
  const p = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`
}

async function load() {
  loading.value = true
  try {
    const data = await api<{ usingExternalDb: boolean; items: TunnelDomainItem[] }>('/api/admin/tunnel-domains')
    usingExternalDb.value = Boolean(data.usingExternalDb)
    items.value = data.items || []
  } catch (err) {
    message.error(err instanceof Error ? err.message : '加载穿透域名失败')
  } finally {
    loading.value = false
  }
}

function openCreate() {
  editingId.value = null
  form.name = ''
  form.domain = ''
  form.zoneId = ''
  form.accountId = ''
  form.apiToken = ''
  form.isDefault = items.value.length === 0
  form.sortOrder = items.value.length
  modalOpen.value = true
}

function openEdit(row: TunnelDomainItem) {
  editingId.value = row.id
  form.name = row.name
  form.domain = row.domain
  form.zoneId = row.zoneId
  form.accountId = row.accountId
  form.apiToken = ''
  form.isDefault = row.isDefault
  form.sortOrder = row.sortOrder
  modalOpen.value = true
}

async function submit() {
  if (!form.domain.trim()) {
    message.warning('请填写根域名，例如 tunnel.example.com')
    return
  }
  if (!form.zoneId.trim()) {
    message.warning('请填写 Cloudflare Zone ID')
    return
  }
  if (!editingId.value && !form.apiToken.trim()) {
    message.warning('请填写 Cloudflare API Token')
    return
  }
  saving.value = true
  try {
    const payload = {
      name: form.name.trim(),
      domain: form.domain.trim(),
      zoneId: form.zoneId.trim(),
      accountId: form.accountId.trim(),
      apiToken: form.apiToken.trim(),
      isDefault: form.isDefault,
      sortOrder: form.sortOrder,
    }
    if (editingId.value) {
      await api(`/api/admin/tunnel-domains/${editingId.value}`, {
        method: 'PUT',
        body: JSON.stringify(payload),
      })
      message.success('穿透域名已更新')
    } else {
      await api('/api/admin/tunnel-domains', {
        method: 'POST',
        body: JSON.stringify(payload),
      })
      message.success('穿透域名已添加')
    }
    modalOpen.value = false
    await load()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '保存失败')
  } finally {
    saving.value = false
  }
}

async function setDefault(row: TunnelDomainItem) {
  try {
    await api(`/api/admin/tunnel-domains/${row.id}/default`, { method: 'POST' })
    message.success(`已将 ${row.domain} 设为默认穿透域名`)
    await load()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '设置失败')
  }
}

async function verify(row: TunnelDomainItem) {
  verifyingId.value = row.id
  try {
    const res = await api<{ ok: boolean; zoneName?: string; status?: string; accountId?: string }>(
      `/api/admin/tunnel-domains/${row.id}/verify`,
      { method: 'POST' },
    )
    message.success(`校验通过：Zone「${res.zoneName || row.domain}」状态 ${res.status || 'active'}`)
    if (res.accountId && !row.accountId) {
      await load()
    }
  } catch (err) {
    message.error(err instanceof Error ? err.message : '校验失败')
  } finally {
    verifyingId.value = null
  }
}

async function remove(row: TunnelDomainItem) {
  try {
    await api(`/api/admin/tunnel-domains/${row.id}`, { method: 'DELETE' })
    message.success('已删除')
    await load()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '删除失败')
  }
}

onMounted(() => {
  void load()
})
</script>

<template>
  <a-space direction="vertical" :size="16" style="width: 100%">
    <a-card :bordered="false">
      <div class="td-toolbar">
        <div class="td-desc">
          客户端「内网穿透」会从此处拉取可用域名与 Cloudflare Tunnel 凭证（数据表 <code>domain_configs</code>）。
          <a-tag v-if="usingExternalDb" color="blue" style="margin-left: 6px">独立穿透库</a-tag>
          <a-tag v-else color="default" style="margin-left: 6px">主库 xboard</a-tag>
        </div>
        <a-space>
          <a-button :loading="loading" @click="load">
            <template #icon><ReloadOutlined /></template>
            刷新
          </a-button>
          <a-button type="primary" @click="openCreate">
            <template #icon><PlusOutlined /></template>
            新增域名
          </a-button>
        </a-space>
      </div>
    </a-card>

    <a-card :bordered="false">
      <a-table
        :columns="columns"
        :data-source="items"
        :loading="loading"
        row-key="id"
        :pagination="false"
        size="middle"
      >
        <template #bodyCell="{ column, record }">
          <template v-if="column.key === 'domain'">
            <div style="font-weight: 600">{{ record.name || record.domain }}</div>
            <div style="font-size: 12px; color: #64748b; font-family: monospace">*.{{ record.domain }}</div>
          </template>
          <template v-else-if="column.key === 'zoneId'">
            <span style="font-family: monospace; font-size: 12px">{{ record.zoneId || '—' }}</span>
          </template>
          <template v-else-if="column.key === 'accountId'">
            <span style="font-family: monospace; font-size: 12px">{{ record.accountId || '自动获取' }}</span>
          </template>
          <template v-else-if="column.key === 'token'">
            <a-tag v-if="record.hasToken" color="success">
              <template #icon><SafetyCertificateOutlined /></template>
              {{ record.apiTokenMasked }}
            </a-tag>
            <a-tag v-else color="error">未配置</a-tag>
          </template>
          <template v-else-if="column.key === 'isDefault'">
            <a-tag v-if="record.isDefault" color="processing">
              <template #icon><CheckCircleOutlined /></template>
              默认
            </a-tag>
            <span v-else style="color: #94a3b8">—</span>
          </template>
          <template v-else-if="column.key === 'updatedAt'">
            <span style="font-size: 12px; color: #64748b">{{ formatTime(record.updatedAt) }}</span>
          </template>
          <template v-else-if="column.key === 'actions'">
            <a-space :size="4">
              <a-button
                type="link"
                size="small"
                :loading="verifyingId === record.id"
                @click="verify(record)"
              >
                测试连通
              </a-button>
              <a-button
                v-if="!record.isDefault"
                type="link"
                size="small"
                @click="setDefault(record)"
              >
                设为默认
              </a-button>
              <a-button type="link" size="small" @click="openEdit(record)">编辑</a-button>
              <a-popconfirm title="确定删除该穿透域名配置吗？" @confirm="remove(record)">
                <a-button type="link" size="small" danger>删除</a-button>
              </a-popconfirm>
            </a-space>
          </template>
        </template>
      </a-table>
    </a-card>

    <a-modal
      v-model:open="modalOpen"
      :title="editingId ? '编辑穿透域名' : '新增穿透域名'"
      :confirm-loading="saving"
      ok-text="保存"
      cancel-text="取消"
      @ok="submit"
    >
      <a-form layout="vertical" style="margin-top: 12px">
        <a-form-item label="展示名称">
          <a-input v-model:value="form.name" placeholder="例如：默认高速节点（留空则显示域名）" />
        </a-form-item>
        <a-form-item label="根域名" required>
          <a-input v-model:value="form.domain" placeholder="例如：tunnel.xboard.com.cn（不要带 https:// 或 *）" />
        </a-form-item>
        <a-form-item label="Cloudflare Zone ID" required>
          <a-input v-model:value="form.zoneId" placeholder="在 Cloudflare 域名概览页右侧复制 Zone ID" />
        </a-form-item>
        <a-form-item label="Cloudflare Account ID（可选，测试连通时会自动补全）">
          <a-input v-model:value="form.accountId" placeholder="留空将自动从 Cloudflare API 获取" />
        </a-form-item>
        <a-form-item
          :label="editingId ? 'Cloudflare API Token（留空则保留原 Token）' : 'Cloudflare API Token'"
          :required="!editingId"
        >
          <a-input-password
            v-model:value="form.apiToken"
            :placeholder="editingId ? '留空不修改，需具备 DNS 与 Cloudflare Tunnel 权限' : '需具备 Zone.DNS:Edit 与 Account.Cloudflare Tunnel:Edit 权限'"
          />
        </a-form-item>
        <a-space :size="24">
          <a-form-item label="设为默认域名" style="margin-bottom: 0">
            <a-switch v-model:checked="form.isDefault" />
          </a-form-item>
          <a-form-item label="排序（越小越靠前）" style="margin-bottom: 0">
            <a-input-number v-model:value="form.sortOrder" :min="0" :max="9999" />
          </a-form-item>
        </a-space>
      </a-form>
    </a-modal>
  </a-space>
</template>

<style scoped>
.td-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}
.td-desc {
  color: #64748b;
  font-size: 13px;
}
</style>
