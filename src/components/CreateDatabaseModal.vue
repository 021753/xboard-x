<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { NButton, NForm, NFormItem, NInput, NModal, NSelect, NTabPane, NTabs, useMessage } from 'naive-ui'
import { buildCreateDatabaseSql } from '@/utils/buildCreateDatabaseSql'
import { formatSql } from '@/utils/formatSql'
import { buildCharsetOptions, buildCollationOptions } from '@/constants/mysqlCharsets'
import type { MysqlCfg } from '@/api'
import { api } from '@/api'

const props = defineProps<{
  show: boolean
  cfg: MysqlCfg | null
}>()

const emit = defineEmits<{
  'update:show': [value: boolean]
  created: [database: string]
}>()

const message = useMessage()
const creating = ref(false)
const previewTab = ref('form')

const dbName = ref('')
const initialCollection = ref('')
const charset = ref('utf8mb4')
const collation = ref('utf8mb4_unicode_ci')

const engineKey = computed(() => (props.cfg?.engine || 'mysql').toLowerCase())
const isMongo = computed(() => engineKey.value === 'mongodb')
const isPostgres = computed(() => engineKey.value === 'postgres' || engineKey.value === 'postgresql')
const isMysqlLike = computed(
  () => !engineKey.value || engineKey.value === 'mysql' || engineKey.value === 'mariadb',
)

const dynamicCharsets = ref<string[]>([])
const dynamicCollationMap = ref<Record<string, string[]>>({})
const loadingCollations = ref(false)
const serverCollationCache = new Map<string, { charsets: string[]; map: Record<string, string[]> }>()

const charsetOptions = computed(() =>
  buildCharsetOptions(dynamicCharsets.value, charset.value || ''),
)

const collationOptions = computed(() =>
  buildCollationOptions(charset.value || 'utf8mb4', dynamicCollationMap.value, collation.value || ''),
)

async function loadServerCollations() {
  if (!props.cfg || !isMysqlLike.value) {
    dynamicCharsets.value = []
    dynamicCollationMap.value = {}
    return
  }
  const cacheKey = `${props.cfg.engine || 'mysql'}:${props.cfg.host}:${props.cfg.port}:${props.cfg.username}`
  const cached = serverCollationCache.get(cacheKey)
  if (cached) {
    dynamicCharsets.value = cached.charsets
    dynamicCollationMap.value = cached.map
    return
  }
  loadingCollations.value = true
  try {
    const res = await api.executeSql(
      { ...props.cfg, database: '' },
      'SELECT CHARACTER_SET_NAME, COLLATION_NAME, IS_DEFAULT FROM information_schema.COLLATIONS ORDER BY CHARACTER_SET_NAME, IS_DEFAULT DESC, COLLATION_NAME',
    )
    const charsets: string[] = []
    const charsetSet = new Set<string>()
    const map: Record<string, string[]> = {}
    for (const row of res.rows || []) {
      const cs = String(row[0] ?? '').trim()
      const col = String(row[1] ?? '').trim()
      if (!cs || !col) continue
      const key = cs.toLowerCase()
      if (!charsetSet.has(cs)) {
        charsetSet.add(cs)
        charsets.push(cs)
      }
      if (!map[key]) map[key] = []
      map[key].push(col)
    }
    if (charsets.length) {
      serverCollationCache.set(cacheKey, { charsets, map })
      dynamicCharsets.value = charsets
      dynamicCollationMap.value = map
    }
  } catch {
    // 静默回退到内置完整字符集与排序规则列表
  } finally {
    loadingCollations.value = false
  }
}

function validateMongoDbName(name: string): string | null {
  if (!name) return '请输入数据库名称'
  if (name.length > 63) return 'MongoDB 数据库名称不能超过 63 个字符'
  if (/[/\\.\s"$*<>:|?]/.test(name)) return 'MongoDB 数据库名称不能包含空格或 / \\ . " $ * < > : | ?'
  return null
}

const previewSql = computed(() => {
  const name = dbName.value.trim()
  if (isMongo.value) {
    const err = validateMongoDbName(name)
    if (err) return `// ${err}`
    const coll = initialCollection.value.trim()
    if (coll) {
      return `// 切换到数据库 ${name} 并创建初始集合\nuse ${name}\ndb.createCollection(${JSON.stringify(coll)})\n\n// 实际执行命令：\n${JSON.stringify({ create: coll }, null, 2)}`
    }
    return `// MongoDB 采用延迟建库机制\n// 创建空库「${name}」后将在左侧树中以斜体显示，\n// 新建第一个集合或写入文档时自动在服务端持久化。`
  }
  if (isPostgres.value) {
    if (!name) return '-- 请输入数据库名称'
    const escaped = name.replace(/"/g, '""')
    return `CREATE DATABASE "${escaped}";`
  }
  try {
    return formatSql(
      buildCreateDatabaseSql({
        name: dbName.value,
        charset: charset.value,
        collation: collation.value,
      }),
    )
  } catch (e) {
    return `-- ${String(e)}`
  }
})

function resetForm() {
  dbName.value = ''
  initialCollection.value = ''
  charset.value = 'utf8mb4'
  collation.value = 'utf8mb4_unicode_ci'
  previewTab.value = 'form'
}

watch(charset, (val) => {
  const clean = (val || '').trim()
  if (!clean) return
  const options = buildCollationOptions(clean, dynamicCollationMap.value)
  if (
    options.length &&
    collation.value &&
    !options.some((o) => o.value === collation.value)
  ) {
    collation.value = String(options[0].value ?? '')
  }
})

async function handleCreate() {
  if (!props.cfg) return
  const name = dbName.value.trim()

  if (isMongo.value) {
    const err = validateMongoDbName(name)
    if (err) {
      message.warning(err)
      return
    }
    const coll = initialCollection.value.trim()
    creating.value = true
    try {
      if (coll) {
        await api.executeSql({ ...props.cfg, database: name }, JSON.stringify({ create: coll }))
        message.success(`数据库 ${name} 及集合 ${coll} 创建成功`)
      } else {
        message.success(`已新建数据库 ${name}（创建集合后自动持久化）`)
      }
      emit('created', name)
      emit('update:show', false)
    } catch (e) {
      message.error(String(e))
    } finally {
      creating.value = false
    }
    return
  }

  let sql = ''
  if (isPostgres.value) {
    if (!name) {
      message.warning('请输入数据库名称')
      return
    }
    sql = `CREATE DATABASE "${name.replace(/"/g, '""')}";`
  } else {
    try {
      sql = buildCreateDatabaseSql({
        name: dbName.value,
        charset: charset.value,
        collation: collation.value,
      })
    } catch (e) {
      message.warning(String(e))
      return
    }
  }

  creating.value = true
  try {
    await api.executeSql(props.cfg, sql)
    message.success(`数据库 ${name} 创建成功`)
    emit('created', name)
    emit('update:show', false)
  } catch (e) {
    message.error(String(e))
  } finally {
    creating.value = false
  }
}

watch(
  () => props.show,
  (open) => {
    if (open) {
      resetForm()
      void loadServerCollations()
    }
  },
)
</script>

<template>
  <NModal
    :show="show"
    preset="card"
    class="create-db-modal"
    style="width: min(500px, calc(100vw - 24px))"
    :mask-closable="false"
    @update:show="emit('update:show', $event)"
  >
    <template #header>
      <div class="db-title">
        <svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round">
          <ellipse cx="12" cy="5.5" rx="8" ry="3.5" />
          <path d="M4 5.5v13c0 4.6 16 4.6 16 0v-13M4 12c0 4.6 16 4.6 16 0" />
        </svg>
        新建数据库
      </div>
    </template>
    <NTabs v-model:value="previewTab" type="line" size="small">
      <NTabPane name="form" tab="基本设置">
        <NForm label-placement="left" :label-width="80" :show-feedback="false" class="db-form">
          <NFormItem label="库名" required>
            <NInput
              v-model:value="dbName"
              placeholder="my_database"
              @keydown.enter.prevent="handleCreate"
            />
          </NFormItem>
          <template v-if="isMongo">
            <NFormItem label="初始集合">
              <NInput
                v-model:value="initialCollection"
                placeholder="选填，如 users（留空则先创建空库）"
                @keydown.enter.prevent="handleCreate"
              />
            </NFormItem>
            <div class="mongo-tip">
              MongoDB 在写入第一个集合时才会落盘；留空初始集合将在左侧树显示空库，右键该库可随时「新建集合」。
            </div>
          </template>
          <template v-else-if="!isPostgres">
            <NFormItem label="字符集">
              <!-- 菜单挂到页面浮层，避免被弹窗的滚动容器裁切；支持搜索过滤和自由输入。 -->
              <NSelect
                v-model:value="charset"
                :options="charsetOptions"
                :loading="loadingCollations"
                filterable
                tag
                placeholder="选择或输入字符集，如 utf8mb4"
                :to="true"
              />
            </NFormItem>
            <NFormItem label="排序规则">
              <NSelect
                v-model:value="collation"
                :options="collationOptions"
                :loading="loadingCollations"
                filterable
                tag
                clearable
                placeholder="选择或直接输入排序规则（留空使用字符集默认）"
                :to="true"
              />
            </NFormItem>
          </template>
        </NForm>
      </NTabPane>
      <NTabPane name="sql" :tab="isMongo ? '命令预览' : 'SQL 预览'">
        <pre class="sql-preview">{{ previewSql }}</pre>
      </NTabPane>
    </NTabs>

    <template #footer>
      <NButton @click="emit('update:show', false)">取消</NButton>
      <NButton type="primary" :loading="creating" :disabled="!cfg" @click="handleCreate">创建数据库</NButton>
    </template>
  </NModal>
</template>

<style scoped>
.db-title {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 17px;
  font-weight: 600;
}

.db-title svg {
  width: 32px;
  height: 32px;
  padding: 6px;
  border-radius: 9px;
  background: var(--xb-primary-soft);
  color: var(--xb-primary);
}

:global(.n-card.n-modal.create-db-modal > .n-card__footer) {
  border-top: 1px solid var(--xb-border);
  background: var(--xb-surface-inset);
  padding-block: 14px;
}

.db-form {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 16px;
  padding: 12px 0 4px;
}

.mongo-tip {
  margin: -6px 0 0 80px;
  font-size: 12px;
  line-height: 1.55;
  color: var(--xb-text-secondary);
}

.sql-preview {
  margin: 12px 0 4px;
  padding: 12px;
  min-height: 134px;
  font-size: 12px;
  line-height: 1.6;
  font-family: 'Cascadia Code', Consolas, monospace;
  background: var(--xb-surface-inset);
  border-radius: var(--xb-radius-sm);
  border: 1px solid var(--xb-border-soft);
  white-space: pre-wrap;
  word-break: break-all;
}
</style>
