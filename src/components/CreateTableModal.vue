<script setup lang="ts">
import { computed, h, ref, watch } from 'vue'
import {
  NButton,
  NCheckbox,
  NDataTable,
  NForm,
  NFormItem,
  NIcon,
  NInput,
  NModal,
  NSelect,
  NTabPane,
  NTabs,
  useMessage,
  type DataTableColumns,
} from 'naive-ui'
import { AddOutline, TrashOutline } from '@vicons/ionicons5'
import {
  buildCreateTableSql,
  MYSQL_TYPE_OPTIONS,
  newColumn,
  type TableColumnDef,
} from '@/utils/buildCreateTableSql'
import {
  applyParsedTable,
  parseTableFromJava,
  parseTableFromJson,
} from '@/utils/parseTableFromSource'
import { formatSql } from '@/utils/formatSql'
import type { MysqlCfg } from '@/api'
import { api } from '@/api'

const props = defineProps<{
  show: boolean
  database: string
  cfg: MysqlCfg | null
}>()

const emit = defineEmits<{
  'update:show': [value: boolean]
  created: [tableName: string]
}>()

const message = useMessage()
const creating = ref(false)
const createMode = ref<'default' | 'json' | 'java'>('default')

const tableName = ref('')
const tableComment = ref('')
const engine = ref('InnoDB')
const charset = ref('utf8mb4')
const columns = ref<TableColumnDef[]>([
  newColumn({ name: 'id', type: 'BIGINT', primaryKey: true, autoIncrement: true, nullable: false }),
  newColumn({ name: 'created_at', type: 'DATETIME', defaultValue: 'CURRENT_TIMESTAMP' }),
])

const jsonInput = ref('')
const javaInput = ref('')

const JSON_EXAMPLE = `{
  "tableName": "t_user",
  "tableComment": "用户表",
  "columns": [
    { "name": "id", "type": "BIGINT", "primaryKey": true, "autoIncrement": true, "comment": "主键" },
    { "name": "username", "type": "VARCHAR", "length": "64", "nullable": false, "comment": "用户名" },
    { "name": "status", "type": "TINYINT", "default": "1", "comment": "状态" }
  ]
}`

const JAVA_EXAMPLE = `@TableName("t_user")
public class User {
    @TableId(type = IdType.AUTO)
    private Long id;

    @TableField("username")
    private String username;

    private Integer status;

    private LocalDateTime createdAt;
}`

const engineOptions = [
  { label: 'InnoDB', value: 'InnoDB' },
  { label: 'MyISAM', value: 'MyISAM' },
]

const charsetOptions = [
  { label: 'utf8mb4', value: 'utf8mb4' },
  { label: 'utf8', value: 'utf8' },
]

const typeOptions = MYSQL_TYPE_OPTIONS.map((t) => ({ label: t.label, value: t.value }))

const previewSql = computed(() => {
  try {
    return formatSql(
      buildCreateTableSql({
        tableName: tableName.value,
        tableComment: tableComment.value,
        engine: engine.value,
        charset: charset.value,
        columns: columns.value,
      }),
    )
  } catch (e) {
    return `-- ${String(e)}`
  }
})

function typeHasLength(type: string) {
  return MYSQL_TYPE_OPTIONS.find((t) => t.value === type)?.hasLength ?? false
}

function onTypeChange(col: TableColumnDef, type: string) {
  col.type = type
  const opt = MYSQL_TYPE_OPTIONS.find((t) => t.value === type)
  if (opt && 'defaultLength' in opt && opt.defaultLength && !col.length) {
    col.length = opt.defaultLength
  }
  if (!typeHasLength(type)) col.length = ''
}

function addColumn() {
  columns.value.push(newColumn())
}

function removeColumn(id: string) {
  if (columns.value.length <= 1) {
    message.warning('至少保留一个字段')
    return
  }
  columns.value = columns.value.filter((c) => c.id !== id)
}

function applyParse(fn: () => ReturnType<typeof parseTableFromJson>) {
  try {
    const parsed = fn()
    applyParsedTable(parsed, { tableName, tableComment, columns })
    createMode.value = 'default'
    message.success(`已解析 ${parsed.columns.length} 个字段，可在「默认创建」中调整`)
  } catch (e) {
    message.warning(String(e))
  }
}

function handleParseJson() {
  applyParse(() => parseTableFromJson(jsonInput.value))
}

function handleParseJava() {
  applyParse(() => parseTableFromJava(javaInput.value))
}

function resetForm() {
  tableName.value = ''
  tableComment.value = ''
  engine.value = 'InnoDB'
  charset.value = 'utf8mb4'
  columns.value = [
    newColumn({ name: 'id', type: 'BIGINT', primaryKey: true, autoIncrement: true, nullable: false }),
    newColumn({ name: 'created_at', type: 'DATETIME', defaultValue: 'CURRENT_TIMESTAMP' }),
  ]
  createMode.value = 'default'
  jsonInput.value = ''
  javaInput.value = ''
}

async function handleCreate() {
  if (!props.cfg) return
  let sql = ''
  try {
    sql = buildCreateTableSql({
      tableName: tableName.value,
      tableComment: tableComment.value,
      engine: engine.value,
      charset: charset.value,
      columns: columns.value,
    })
  } catch (e) {
    message.warning(String(e))
    return
  }

  creating.value = true
  try {
    await api.executeSql(props.cfg, sql)
    const name = tableName.value.trim()
    message.success(`表 ${name} 创建成功`)
    emit('created', name)
    emit('update:show', false)
  } catch (e) {
    message.error(String(e))
  } finally {
    creating.value = false
  }
}

const fieldColumns: DataTableColumns<TableColumnDef> = [
  {
    title: '字段名',
    key: 'name',
    width: 130,
    render: (row) =>
      h(NInput, {
        size: 'small',
        value: row.name,
        placeholder: 'name',
        onUpdateValue: (v: string) => {
          row.name = v
        },
      }),
  },
  {
    title: '类型',
    key: 'type',
    width: 120,
    render: (row) =>
      h(NSelect, {
        size: 'small',
        value: row.type,
        options: typeOptions,
        onUpdateValue: (v: string) => onTypeChange(row, v),
      }),
  },
  {
    title: '长度',
    key: 'length',
    width: 90,
    render: (row) =>
      h(NInput, {
        size: 'small',
        value: row.length,
        placeholder: typeHasLength(row.type) ? '255' : '-',
        disabled: !typeHasLength(row.type),
        onUpdateValue: (v: string) => {
          row.length = v
        },
      }),
  },
  {
    title: '主键',
    key: 'primaryKey',
    width: 52,
    align: 'center',
    render: (row) =>
      h(NCheckbox, {
        checked: row.primaryKey,
        onUpdateChecked: (v: boolean) => {
          row.primaryKey = v
          if (v) row.nullable = false
        },
      }),
  },
  {
    title: '自增',
    key: 'autoIncrement',
    width: 52,
    align: 'center',
    render: (row) =>
      h(NCheckbox, {
        checked: row.autoIncrement,
        disabled: !row.primaryKey,
        onUpdateChecked: (v: boolean) => {
          row.autoIncrement = v
        },
      }),
  },
  {
    title: '非空',
    key: 'nullable',
    width: 52,
    align: 'center',
    render: (row) =>
      h(NCheckbox, {
        checked: !row.nullable,
        disabled: row.primaryKey,
        onUpdateChecked: (v: boolean) => {
          row.nullable = !v
        },
      }),
  },
  {
    title: '默认值',
    key: 'defaultValue',
    width: 120,
    render: (row) =>
      h(NInput, {
        size: 'small',
        value: row.defaultValue,
        placeholder: 'NULL',
        onUpdateValue: (v: string) => {
          row.defaultValue = v
        },
      }),
  },
  {
    title: '注释',
    key: 'comment',
    minWidth: 100,
    render: (row) =>
      h(NInput, {
        size: 'small',
        value: row.comment,
        placeholder: '备注',
        onUpdateValue: (v: string) => {
          row.comment = v
        },
      }),
  },
  {
    title: '',
    key: 'action',
    width: 44,
    render: (row) =>
      h(
        NButton,
        {
          quaternary: true,
          circle: true,
          size: 'tiny',
          type: 'error',
          onClick: () => removeColumn(row.id),
        },
        { icon: () => h(NIcon, null, () => h(TrashOutline)) },
      ),
  },
]

watch(
  () => props.show,
  (open) => {
    if (open) resetForm()
  },
)
</script>

<template>
  <NModal
    :show="show"
    preset="card"
    :title="`新建表 · ${database}`"
    style="width: 920px; max-width: 96vw"
    :mask-closable="false"
    @update:show="emit('update:show', $event)"
  >
    <div class="create-table">
      <NForm label-placement="left" label-width="72" size="small" class="table-meta">
        <div class="meta-row">
          <NFormItem label="表名" required>
            <NInput v-model:value="tableName" placeholder="table_name" />
          </NFormItem>
          <NFormItem label="表注释">
            <NInput v-model:value="tableComment" placeholder="表说明" />
          </NFormItem>
        </div>
        <div class="meta-row">
          <NFormItem label="引擎">
            <NSelect v-model:value="engine" :options="engineOptions" />
          </NFormItem>
          <NFormItem label="字符集">
            <NSelect v-model:value="charset" :options="charsetOptions" />
          </NFormItem>
        </div>
      </NForm>

      <NTabs v-model:value="createMode" type="line" size="small" class="create-tabs">
        <NTabPane name="default" tab="默认创建">
          <div class="field-toolbar">
            <NButton size="small" type="primary" dashed @click="addColumn">
              <template #icon><NIcon><AddOutline /></NIcon></template>
              添加字段
            </NButton>
          </div>
          <NDataTable
            class="field-table"
            size="small"
            :columns="fieldColumns"
            :data="columns"
            :bordered="true"
            :row-key="(row: TableColumnDef) => row.id"
            max-height="280"
          />
        </NTabPane>

        <NTabPane name="json" tab="通过 JSON 创建">
          <div class="source-panel">
            <p class="source-hint">粘贴 JSON 描述表结构，支持对象或纯字段数组，点击「解析并应用」生成字段。</p>
            <NInput
              v-model:value="jsonInput"
              type="textarea"
              :placeholder="JSON_EXAMPLE"
              :autosize="{ minRows: 10, maxRows: 14 }"
              class="source-input"
            />
            <div class="source-actions">
              <NButton size="small" @click="jsonInput = JSON_EXAMPLE">填入示例</NButton>
              <NButton size="small" type="primary" @click="handleParseJson">解析并应用</NButton>
            </div>
          </div>
        </NTabPane>

        <NTabPane name="java" tab="通过实体类创建">
          <div class="source-panel">
            <p class="source-hint">
              粘贴 MyBatis-Plus / JPA 实体类，支持 @TableName、@TableId、@TableField 等注解。
            </p>
            <NInput
              v-model:value="javaInput"
              type="textarea"
              :placeholder="JAVA_EXAMPLE"
              :autosize="{ minRows: 10, maxRows: 14 }"
              class="source-input"
            />
            <div class="source-actions">
              <NButton size="small" @click="javaInput = JAVA_EXAMPLE">填入示例</NButton>
              <NButton size="small" type="primary" @click="handleParseJava">解析并应用</NButton>
            </div>
          </div>
        </NTabPane>
      </NTabs>

      <div class="sql-section">
        <div class="sql-section-title">SQL 预览</div>
        <pre class="sql-preview">{{ previewSql }}</pre>
      </div>
    </div>

    <template #footer>
      <NButton @click="emit('update:show', false)">取消</NButton>
      <NButton type="primary" :loading="creating" :disabled="!cfg" @click="handleCreate">创建</NButton>
    </template>
  </NModal>
</template>

<style scoped>
.create-table {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.table-meta {
  margin-bottom: 4px;
}

.meta-row {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
}

.field-toolbar {
  margin-bottom: 8px;
}

.create-tabs :deep(.n-tab-pane) {
  padding-top: 8px;
}

.field-table :deep(.n-scrollbar-rail--horizontal) {
  display: none !important;
}

.field-table :deep(.n-data-table-base-table-body) {
  overflow-x: hidden !important;
}

.source-panel {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.source-hint {
  margin: 0;
  font-size: 12px;
  color: var(--xb-text-secondary);
  line-height: 1.5;
}

.source-input :deep(textarea) {
  font-family: 'Cascadia Code', Consolas, monospace;
  font-size: 12px;
  line-height: 1.6;
}

.source-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.sql-section {
  margin-top: 4px;
}

.sql-section-title {
  font-size: 13px;
  font-weight: 500;
  margin-bottom: 6px;
  color: var(--xb-text-primary);
}

.sql-preview {
  margin: 0;
  padding: 12px;
  min-height: 120px;
  max-height: 200px;
  overflow: auto;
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
