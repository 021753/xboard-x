<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { api } from '../../admin/api'
import { formatTime } from '../../admin/types'

interface Feedback {
  id: number
  content: string
  contact: string
  imageUrl: string | null
  createdAt: string
}

const rows = ref<Feedback[]>([])
const page = ref(1)
const total = ref(0)
const loading = ref(false)
const error = ref('')

async function load(next = 1) {
  if (loading.value) return
  loading.value = true
  error.value = ''
  try {
    const data = await api<{ items: Feedback[]; total: number }>('/api/admin/feedback?page=' + next)
    rows.value = data.items
    total.value = data.total
    page.value = next
  } catch (err) {
    error.value = err instanceof Error ? err.message : '反馈加载失败'
  } finally {
    loading.value = false
  }
}
onMounted(() => load())
</script>

<template>
  <a-card :bordered="false" :title="'问题反馈 · ' + total">
    <template #extra><a-button :loading="loading" @click="load()">刷新</a-button></template>
    <a-alert v-if="error" type="error" :message="error" show-icon />
    <a-table row-key="id" :data-source="rows" :loading="loading" :pagination="false" :scroll="{ x: 760 }">
      <a-table-column title="提交时间" :width="180">
        <template #default="{ record }">{{ formatTime(record.createdAt) }}</template>
      </a-table-column>
      <a-table-column title="反馈内容">
        <template #default="{ record }"><div class="text">{{ record.content }}</div></template>
      </a-table-column>
      <a-table-column title="联系方式" :width="200">
        <template #default="{ record }"><div class="text">{{ record.contact || '—' }}</div></template>
      </a-table-column>
      <a-table-column title="截图" :width="110">
        <template #default="{ record }">
          <a-image v-if="record.imageUrl" :src="record.imageUrl" :width="72" alt="查看截图" />
          <span v-else>—</span>
        </template>
      </a-table-column>
    </a-table>
    <a-pagination v-if="total > 20" :current="page" :total="total" :page-size="20"
      :disabled="loading" :show-size-changer="false" @change="load" />
  </a-card>
</template>

<style scoped>
.text { white-space: pre-wrap; overflow-wrap: anywhere; max-height: 240px; overflow: auto; }
.ant-pagination { margin-top: 20px; text-align: right; }
</style>
