<script setup lang="ts">
import { computed, ref } from 'vue'
import {
  NButton,
  NIcon,
  NInput,
  NInputNumber,
  NModal,
  NTag,
  useDialog,
  useMessage,
} from 'naive-ui'
import {
  AddOutline,
  PlayOutline,
  RefreshOutline,
  TimeOutline,
  TrashOutline,
  CreateOutline,
} from '@vicons/ionicons5'
import type { RedisTab } from '@/stores/sessions'
import { api, type RedisCfg } from '@/api'
import RedisKeyModal from '@/components/RedisKeyModal.vue'

const props = defineProps<{
  tab: RedisTab | null
  cfg: RedisCfg | null
  executing: boolean
  elapsedMs: number | null
}>()

const emit = defineEmits<{
  execute: []
  refresh: []
  loadKeys: []
  clear: []
  keysChanged: []
  inspect: [key: string]
}>()

const message = useMessage()
const dialog = useDialog()
const showCreate = ref(false)
const showRename = ref(false)
const showTtl = ref(false)
const renameTo = ref('')
const ttlSeconds = ref<number | null>(60)
const memberField = ref('')
const memberValue = ref('')
const memberScore = ref<number | null>(0)
const saving = ref(false)

const inspect = computed(() => props.tab?.inspect ?? null)
const keyType = computed(() => inspect.value?.type || 'string')

function ttlLabel(ttl: number) {
  if (ttl < 0) return '永久'
  if (ttl < 60) return `${ttl}s`
  if (ttl < 3600) return `${Math.floor(ttl / 60)}m ${ttl % 60}s`
  return `${Math.floor(ttl / 3600)}h ${Math.floor((ttl % 3600) / 60)}m`
}

async function afterWrite(nextKey?: string) {
  emit('keysChanged')
  const key = nextKey ?? props.tab?.selectedKey
  if (key) emit('inspect', key)
}

function openCreate() {
  if (!props.tab) return
  showCreate.value = true
}

function openRename() {
  if (!props.tab?.selectedKey) {
    message.warning('请先选择 Key')
    return
  }
  renameTo.value = props.tab.selectedKey
  showRename.value = true
}

function openTtl() {
  if (!props.tab?.selectedKey) {
    message.warning('请先选择 Key')
    return
  }
  ttlSeconds.value = inspect.value && inspect.value.ttl > 0 ? inspect.value.ttl : 60
  showTtl.value = true
}

function confirmDelete() {
  const key = props.tab?.selectedKey
  if (!key || !props.cfg) {
    message.warning('请先选择 Key')
    return
  }
  dialog.warning({
    title: '删除 Key',
    content: `确定删除 ${key} ？`,
    positiveText: '删除',
    negativeText: '取消',
    onPositiveClick: async () => {
      await api.redisDeleteKey(props.cfg!, key)
      if (props.tab) {
        props.tab.selectedKey = ''
        props.tab.inspect = null
      }
      message.success('已删除')
      emit('keysChanged')
    },
  })
}

function confirmFlush() {
  if (!props.cfg || !props.tab) return
  dialog.error({
    title: '清空当前库',
    content: `将清空 DB${props.tab.currentDb} 的全部 Key，此操作不可恢复。`,
    positiveText: '清空',
    negativeText: '取消',
    onPositiveClick: async () => {
      await api.redisFlushDb(props.cfg!)
      props.tab!.selectedKey = ''
      props.tab!.inspect = null
      props.tab!.result = ''
      message.success('当前库已清空')
      emit('keysChanged')
    },
  })
}

async function saveString() {
  if (!props.cfg || !inspect.value) return
  saving.value = true
  try {
    await api.redisSaveString(props.cfg, inspect.value.key, inspect.value.string_value || '', true)
    message.success('已保存')
    await afterWrite()
  } catch (e) {
    message.error(String(e))
  } finally {
    saving.value = false
  }
}

async function submitRename() {
  if (!props.cfg || !props.tab?.selectedKey) return
  saving.value = true
  try {
    await api.redisRenameKey(props.cfg, props.tab.selectedKey, renameTo.value)
    props.tab.selectedKey = renameTo.value.trim()
    showRename.value = false
    message.success('已重命名')
    await afterWrite(props.tab.selectedKey)
  } catch (e) {
    message.error(String(e))
  } finally {
    saving.value = false
  }
}

async function submitTtl(persist = false) {
  if (!props.cfg || !props.tab?.selectedKey) return
  saving.value = true
  try {
    await api.redisSetTtl(props.cfg, props.tab.selectedKey, persist ? -1 : ttlSeconds.value || 60)
    showTtl.value = false
    message.success(persist ? '已设为永久' : 'TTL 已更新')
    await afterWrite()
  } catch (e) {
    message.error(String(e))
  } finally {
    saving.value = false
  }
}

async function addMember() {
  if (!props.cfg || !inspect.value) return
  if (keyType.value === 'hash' && !memberField.value.trim()) {
    message.warning('请填写字段名')
    return
  }
  if (keyType.value !== 'hash' && !memberValue.value.trim()) {
    message.warning('请填写值')
    return
  }
  saving.value = true
  try {
    await api.redisAddMember(props.cfg, keyType.value, {
      key: inspect.value.key,
      field: memberField.value,
      value: keyType.value === 'hash' ? memberValue.value : memberValue.value,
      score: memberScore.value,
    })
    memberField.value = ''
    memberValue.value = ''
    memberScore.value = 0
    message.success('已添加')
    await afterWrite()
  } catch (e) {
    message.error(String(e))
  } finally {
    saving.value = false
  }
}

async function updateHash(item: { field: string; value: string }) {
  if (!props.cfg || !inspect.value) return
  await api.redisUpdateMember(props.cfg, 'hash', {
    key: inspect.value.key,
    field: item.field,
    value: item.value,
  })
  message.success('已更新字段')
  await afterWrite()
}

async function removeHash(field: string) {
  if (!props.cfg || !inspect.value) return
  await api.redisRemoveMember(props.cfg, 'hash', { key: inspect.value.key, field })
  await afterWrite()
}

async function updateList(index: number, value: string) {
  if (!props.cfg || !inspect.value) return
  await api.redisUpdateMember(props.cfg, 'list', { key: inspect.value.key, index, value })
  await afterWrite()
}

async function removeValue(type: string, value: string) {
  if (!props.cfg || !inspect.value) return
  await api.redisRemoveMember(props.cfg, type, { key: inspect.value.key, value })
  await afterWrite()
}

async function updateZset(member: string, score: number) {
  if (!props.cfg || !inspect.value) return
  await api.redisUpdateMember(props.cfg, 'zset', { key: inspect.value.key, value: member, score })
  await afterWrite()
}

function onCreated(key: string) {
  if (props.tab) props.tab.selectedKey = key
  afterWrite(key)
}

defineExpose({ openCreate, confirmDelete, confirmFlush })
</script>

<template>
  <div class="redis-workspace">
    <div class="editor-toolbar">
      <div class="toolbar-left">
        <NButton type="primary" size="small" :disabled="!tab" :loading="executing" @click="emit('execute')">
          <template #icon><NIcon><PlayOutline /></NIcon></template>
          执行
        </NButton>
        <NButton size="small" :disabled="!tab" @click="openCreate">
          <template #icon><NIcon><AddOutline /></NIcon></template>
          添加 Key
        </NButton>
        <NButton size="small" quaternary :disabled="!tab?.selectedKey" @click="openRename">
          <template #icon><NIcon><CreateOutline /></NIcon></template>
          重命名
        </NButton>
        <NButton size="small" quaternary :disabled="!tab?.selectedKey" @click="openTtl">
          <template #icon><NIcon><TimeOutline /></NIcon></template>
          TTL
        </NButton>
        <NButton size="small" quaternary :disabled="!tab?.selectedKey" @click="confirmDelete">
          <template #icon><NIcon><TrashOutline /></NIcon></template>
          删除
        </NButton>
        <NButton size="small" quaternary :disabled="!tab" @click="emit('refresh')">
          <template #icon><NIcon><RefreshOutline /></NIcon></template>
          刷新
        </NButton>
        <NInput
          v-if="tab"
          v-model:value="tab.keyPattern"
          size="small"
          placeholder="Key *"
          style="width: 140px"
          @keyup.enter="emit('loadKeys')"
        />
        <NButton size="small" quaternary :disabled="!tab" @click="confirmFlush">清空库</NButton>
        <NButton size="small" quaternary :disabled="!tab" @click="emit('clear')">清空命令</NButton>
        <span class="shortcut-hint">F5 执行</span>
      </div>
    </div>

    <div class="split-editor">
      <div class="cmd-pane">
        <div class="pane-label-row">
          <span class="pane-label">命令</span>
          <NTag v-if="tab" size="tiny" bordered type="info">DB{{ tab.currentDb }}</NTag>
          <NTag v-if="tab?.selectedKey" size="tiny" bordered>{{ tab.selectedKey }}</NTag>
        </div>
        <NInput
          v-if="tab"
          v-model:value="tab.command"
          type="textarea"
          class="cmd-editor"
          placeholder="输入 Redis 命令，如 GET mykey"
          :bordered="false"
          :autosize="false"
        />
        <div v-else class="editor-empty">点击左侧连接，开始执行命令</div>
      </div>

      <div class="result-pane">
        <div class="result-header">
          <span class="pane-label">{{ inspect ? 'Key 详情' : '结果' }}</span>
          <div class="result-meta">
            <template v-if="inspect">
              <NTag size="tiny" bordered type="info">{{ inspect.type }}</NTag>
              <NTag size="tiny" bordered>{{ inspect.size }} 项</NTag>
              <NTag size="tiny" bordered :type="inspect.ttl >= 0 ? 'warning' : 'default'">TTL {{ ttlLabel(inspect.ttl) }}</NTag>
            </template>
            <template v-else-if="tab?.info">
              <NTag size="tiny" bordered type="info">v{{ tab.info.version }}</NTag>
              <NTag size="tiny" bordered>{{ tab.info.used_memory }}</NTag>
              <NTag size="tiny" bordered>{{ tab.info.connected_clients }} 客户端</NTag>
            </template>
            <NTag v-if="tab?.keys.length" size="tiny" bordered type="warning">{{ tab.keys.length }} keys</NTag>
            <NTag v-if="elapsedMs !== null" size="tiny" bordered type="success">{{ elapsedMs }} ms</NTag>
          </div>
        </div>

        <div v-if="inspect" class="inspect-body">
          <template v-if="inspect.type === 'string'">
            <NInput
              v-model:value="inspect.string_value"
              type="textarea"
              class="value-editor"
              :bordered="false"
              :autosize="false"
            />
            <div class="inspect-actions">
              <NButton type="primary" size="small" :loading="saving" @click="saveString">保存并保留 TTL</NButton>
            </div>
          </template>

          <template v-else>
            <div class="member-add">
              <NInput v-if="inspect.type === 'hash'" v-model:value="memberField" size="small" placeholder="字段" style="width: 140px" />
              <NInput
                v-model:value="memberValue"
                size="small"
                :placeholder="inspect.type === 'hash' ? '值' : inspect.type === 'zset' ? '成员' : '元素'"
                style="flex: 1"
              />
              <NInputNumber v-if="inspect.type === 'zset'" v-model:value="memberScore" size="small" placeholder="score" style="width: 110px" />
              <NButton size="small" type="primary" :loading="saving" @click="addMember">添加</NButton>
            </div>
            <div class="member-list">
              <div v-if="inspect.type === 'hash'" class="member-table">
                <div v-for="item in inspect.hash || []" :key="item.field" class="member-row">
                  <span class="member-k">{{ item.field }}</span>
                  <NInput v-model:value="item.value" size="tiny" @keyup.enter="updateHash(item)" />
                  <NButton size="tiny" quaternary @click="updateHash(item)">保存</NButton>
                  <NButton size="tiny" quaternary @click="removeHash(item.field)">删除</NButton>
                </div>
              </div>
              <div v-else-if="inspect.type === 'list'">
                <div v-for="(item, index) in inspect.list || []" :key="index" class="member-row">
                  <span class="member-k">{{ index }}</span>
                  <NInput :value="item" size="tiny" @update:value="(v) => inspect && inspect.list && (inspect.list[index] = v)" @keyup.enter="updateList(index, inspect.list?.[index] || '')" />
                  <NButton size="tiny" quaternary @click="updateList(index, inspect.list?.[index] || '')">保存</NButton>
                  <NButton size="tiny" quaternary @click="removeValue('list', inspect.list?.[index] || '')">删除</NButton>
                </div>
              </div>
              <div v-else-if="inspect.type === 'set'">
                <div v-for="item in inspect.set || []" :key="item" class="member-row">
                  <span class="member-full">{{ item }}</span>
                  <NButton size="tiny" quaternary @click="removeValue('set', item)">删除</NButton>
                </div>
              </div>
              <div v-else-if="inspect.type === 'zset'">
                <div v-for="item in inspect.zset || []" :key="item.member" class="member-row">
                  <span class="member-k">{{ item.member }}</span>
                  <NInputNumber v-model:value="item.score" size="tiny" style="width: 120px" />
                  <NButton size="tiny" quaternary @click="updateZset(item.member, item.score)">保存</NButton>
                  <NButton size="tiny" quaternary @click="removeValue('zset', item.member)">删除</NButton>
                </div>
              </div>
              <div v-if="!(inspect.hash?.length || inspect.list?.length || inspect.set?.length || inspect.zset?.length)" class="result-empty">暂无成员</div>
            </div>
          </template>
        </div>

        <div v-else class="result-body">
          <NInput
            v-if="tab?.result"
            v-model:value="tab.result"
            type="textarea"
            readonly
            class="result-text"
            :bordered="false"
            :autosize="false"
          />
          <div v-else class="result-empty">
            {{ tab ? '点击添加 Key，或双击左侧 Key 查看并编辑' : '暂无执行结果' }}
          </div>
        </div>
      </div>
    </div>

    <RedisKeyModal v-model:show="showCreate" :cfg="cfg" @created="onCreated" />

    <NModal v-model:show="showRename" preset="card" title="重命名 Key" style="width: 420px">
      <NInput v-model:value="renameTo" placeholder="新名称" />
      <template #footer>
        <div class="modal-foot">
          <NButton @click="showRename = false">取消</NButton>
          <NButton type="primary" :loading="saving" @click="submitRename">确定</NButton>
        </div>
      </template>
    </NModal>

    <NModal v-model:show="showTtl" preset="card" title="设置 TTL" style="width: 420px">
      <NInputNumber v-model:value="ttlSeconds" :min="1" placeholder="过期秒数" style="width: 100%" />
      <template #footer>
        <div class="modal-foot">
          <NButton @click="submitTtl(true)">设为永久</NButton>
          <NButton type="primary" :loading="saving" @click="submitTtl(false)">保存</NButton>
        </div>
      </template>
    </NModal>
  </div>
</template>

<style scoped>
.redis-workspace {
  flex: 1 1 0;
  display: flex;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
}
.editor-toolbar {
  display: flex;
  align-items: center;
  padding: 8px 16px;
  border-bottom: 1px solid var(--n-border-color);
  flex-shrink: 0;
}
.toolbar-left {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
.shortcut-hint {
  font-size: 11px;
  color: #9ca3af;
  margin-left: 8px;
}
.split-editor {
  flex: 1 1 0;
  display: flex;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
}
.cmd-pane {
  flex: 0 0 28%;
  min-height: 92px;
  display: flex;
  flex-direction: column;
  border-bottom: 1px solid var(--n-border-color);
  overflow: hidden;
}
.result-pane {
  flex: 1 1 0;
  min-height: 160px;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--xb-surface-inset);
}
.pane-label-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 12px 4px;
  flex-shrink: 0;
}
.pane-label {
  font-size: 11px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.5px;
  color: #9ca3af;
}
.cmd-editor,
.result-text,
.value-editor {
  flex: 1 1 0;
  min-height: 0;
}
.cmd-editor {
  margin: 0 12px 10px;
  max-width: calc(100% - 24px);
}
.cmd-editor.n-input,
.result-text.n-input,
.value-editor.n-input {
  --n-border: 0 !important;
  --n-border-hover: 0 !important;
  --n-border-focus: 0 !important;
  --n-box-shadow-focus: none !important;
  background: var(--xb-surface);
  border: 1px solid var(--xb-border, rgba(0, 0, 0, 0.1));
  border-radius: 8px;
  box-shadow: none;
}
.cmd-editor.n-input:hover,
.result-text.n-input:hover,
.value-editor.n-input:hover {
  border-color: rgba(0, 0, 0, 0.18);
}
.cmd-editor.n-input:focus-within,
.result-text.n-input:focus-within,
.value-editor.n-input:focus-within {
  border-color: rgba(0, 0, 0, 0.28);
  box-shadow: none;
}
.cmd-editor :deep(.n-input__border),
.cmd-editor :deep(.n-input__state-border),
.result-text :deep(.n-input__border),
.result-text :deep(.n-input__state-border),
.value-editor :deep(.n-input__border),
.value-editor :deep(.n-input__state-border) {
  display: none !important;
}
.cmd-editor :deep(textarea),
.value-editor :deep(textarea),
.result-text :deep(textarea) {
  height: 100% !important;
  min-height: 72px;
  resize: none !important;
  font-family: 'Cascadia Code', 'JetBrains Mono', Consolas, monospace;
  font-size: 13px;
  line-height: 1.5;
}
.editor-empty {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  color: #9ca3af;
}
.result-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 16px 8px 12px;
  flex-shrink: 0;
  border-bottom: 1px solid var(--n-border-color);
  background: var(--xb-surface);
  min-width: 0;
}
.result-meta {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  min-width: 0;
  justify-content: flex-end;
}
.result-body,
.inspect-body {
  flex: 1 1 0;
  min-height: 0;
  overflow: hidden;
  padding: 8px 12px 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.inspect-body {
  overflow: auto;
}
.inspect-actions,
.member-add,
.modal-foot {
  display: flex;
  align-items: center;
  gap: 8px;
}
.modal-foot {
  justify-content: flex-end;
}
.member-list {
  flex: 1 1 0;
  min-height: 0;
  overflow: auto;
  background: var(--xb-surface);
  border: 1px solid var(--xb-border, rgba(0, 0, 0, 0.08));
  border-radius: 8px;
}
.member-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--xb-border, rgba(0, 0, 0, 0.06));
}
.member-k {
  width: 140px;
  flex-shrink: 0;
  font-size: 12px;
  color: #525252;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.member-full {
  flex: 1;
  font-size: 12px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.result-empty {
  flex: 1 1 0;
  min-height: 80px;
  display: flex;
  align-items: center;
  justify-content: center;
  color: #9ca3af;
  font-size: 13px;
  background: var(--xb-surface);
  border: 1px dashed var(--n-border-color);
  border-radius: 8px;
}
</style>
