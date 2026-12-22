<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { NButton, NEmpty, NIcon, NPagination, NPopconfirm, useMessage } from 'naive-ui'
import { CopyOutline, TrashOutline } from '@vicons/ionicons5'
import {
  clearSqlQueryHistory,
  loadSqlQueryHistory,
  removeSqlQueryHistory,
  type SqlQueryHistoryItem,
} from '@/utils/sqlQueryHistory'

const props = defineProps<{
  profileId: string | null
}>()

const emit = defineEmits<{
  select: [sql: string]
}>()

const message = useMessage()
const items = ref<SqlQueryHistoryItem[]>([])
const page = ref(1)
const pageSize = 20

const filteredItems = computed(() => {
  if (!props.profileId) return items.value
  return items.value.filter((item) => item.profileId === props.profileId)
})

const pageCount = computed(() => Math.max(1, Math.ceil(filteredItems.value.length / pageSize)))

const pagedItems = computed(() => {
  const start = (page.value - 1) * pageSize
  return filteredItems.value.slice(start, start + pageSize)
})

function reload() {
  items.value = loadSqlQueryHistory()
}

function formatTime(ts: number) {
  const d = new Date(ts)
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`
}

function pick(item: SqlQueryHistoryItem) {
  emit('select', item.sql)
}

async function copySql(sql: string) {
  try {
    await navigator.clipboard.writeText(sql)
    message.success('已复制 SQL', { duration: 1500 })
  } catch {
    message.error('复制失败')
  }
}

function removeOne(id: string) {
  items.value = removeSqlQueryHistory(id)
  if (page.value > pageCount.value) page.value = pageCount.value
  message.success('已删除记录')
}

function clearCurrent() {
  if (!props.profileId) return
  items.value = clearSqlQueryHistory(props.profileId)
  page.value = 1
  message.success('已清空当前连接的记录')
}

watch(
  () => props.profileId,
  () => {
    reload()
    page.value = 1
  },
  { immediate: true },
)

watch(
  () => filteredItems.value.length,
  () => {
    if (page.value > pageCount.value) page.value = pageCount.value
  },
)

defineExpose({ reload })
</script>

<template>
  <div class="history-panel">
    <div class="history-head">
      <span class="history-tip">保存在本地，按连接分开</span>
      <NPopconfirm v-if="profileId && filteredItems.length" @positive-click="clearCurrent">
        <template #trigger>
          <NButton size="tiny" quaternary>清空</NButton>
        </template>
        确定清空当前连接的全部查询记录？
      </NPopconfirm>
    </div>

    <div v-if="filteredItems.length" class="history-body">
      <div class="history-list">
        <div v-for="item in pagedItems" :key="item.id" class="history-item" @click="pick(item)">
          <div class="history-meta">
            <span class="history-db">{{ item.database || '未选库' }}</span>
            <span class="history-time">{{ formatTime(item.createdAt) }}</span>
          </div>
          <pre class="history-sql">{{ item.sql }}</pre>
          <div class="history-actions" @click.stop>
            <NButton quaternary circle size="tiny" title="复制 SQL" @click="copySql(item.sql)">
              <template #icon><NIcon><CopyOutline /></NIcon></template>
            </NButton>
            <NButton quaternary circle size="tiny" title="删除" @click="removeOne(item.id)">
              <template #icon><NIcon><TrashOutline /></NIcon></template>
            </NButton>
          </div>
        </div>
      </div>
      <div class="history-pagination">
        <NPagination
          v-model:page="page"
          :item-count="filteredItems.length"
          :page-size="pageSize"
          :page-slot="7"
          size="small"
          show-quick-jumper
        />
      </div>
    </div>
    <NEmpty v-else description="暂无查询记录，执行 SQL 后会自动保存" />
  </div>
</template>

<style scoped>
.history-panel {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
  padding: 16px 20px 12px;
  box-sizing: border-box;
}

.history-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 10px;
  flex-shrink: 0;
}

.history-tip {
  font-size: 12px;
  color: var(--xb-text-muted);
}

.history-body {
  flex: 1 1 0;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
}

.history-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.history-item {
  position: relative;
  padding: 10px 72px 10px 12px;
  border: 1px solid var(--xb-border-soft);
  border-radius: var(--xb-radius-sm);
  background: var(--xb-surface-inset);
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s;
}

.history-item:hover {
  border-color: var(--xb-primary-border);
  background: var(--xb-primary-soft);
}

.history-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 6px;
}

.history-db {
  font-size: 11px;
  font-weight: 600;
  color: var(--xb-primary);
}

.history-time {
  font-size: 11px;
  color: var(--xb-text-muted);
}

.history-sql {
  margin: 0;
  font-size: 12px;
  line-height: 1.5;
  font-family: 'Cascadia Code', Consolas, monospace;
  white-space: pre-wrap;
  word-break: break-all;
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.history-actions {
  position: absolute;
  top: 8px;
  right: 8px;
  display: flex;
  gap: 2px;
}

.history-pagination {
  display: flex;
  justify-content: center;
  margin-top: 12px;
  flex-shrink: 0;
}
</style>
