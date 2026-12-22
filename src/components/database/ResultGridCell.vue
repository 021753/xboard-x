<script setup lang="ts">
import { computed, inject } from 'vue'
import GridCellEditor from '@/components/GridCellEditor.vue'
import { isNullValue, valuesEqual } from '@/utils/tableEditSql'
import { RESULT_GRID_KEY } from '@/components/database/resultGrid'

const props = defineProps<{
  row: Record<string, unknown>
  col: string
  rowIndex: number
}>()

const grid = inject(RESULT_GRID_KEY)
if (!grid) throw new Error('ResultGridCell 缺少表格上下文')
const MAX_SHOW = 120
const MAX_TITLE = 240

const raw = computed(() => {
  const editing = grid.editingCell.value
  if (editing?.row === props.rowIndex && editing?.col === props.col) return grid.editDraft.value
  return props.row[props.col]
})

const isSelected = computed(
  () => grid.selectedCell.value?.row === props.rowIndex && grid.selectedCell.value?.col === props.col,
)
const isEditing = computed(
  () => grid.editingCell.value?.row === props.rowIndex && grid.editingCell.value?.col === props.col,
)
const isNull = computed(() => isNullValue(raw.value))
const dirty = computed(() => {
  const edit = grid.tableEdit.value
  if (!edit || !grid.tableEditActive.value) return false
  if (props.rowIndex >= edit.originals.length) return true
  return !valuesEqual(edit.originals[props.rowIndex]?.[props.col], raw.value)
})

const shown = computed(() => {
  if (isNull.value) return '(Null)'
  const text = String(raw.value ?? '')
  return text.length > MAX_SHOW ? `${text.slice(0, MAX_SHOW)}…` : text
})

const title = computed(() => {
  if (isNull.value) return '(Null)'
  const text = String(raw.value ?? '')
  return text.length > MAX_TITLE ? `${text.slice(0, MAX_TITLE)}…` : text
})
</script>

<template>
  <GridCellEditor
    v-if="isEditing"
    :initial="grid.editorInitial()"
    :kind="grid.cellEditorKind(col)"
    @change="grid.onDraft"
    @commit="grid.commitCellEdit"
    @cancel="grid.cancelCellEdit"
    @tab="(shift) => grid.onTab(rowIndex, col, shift)"
  />
  <span
    v-else
    class="grid-td"
    :class="{ selected: isSelected, 'cell-null': isNull, dirty }"
    :title="title"
    @click.stop="grid.startCellEdit(rowIndex, col)"
    @contextmenu="grid.openResultRowMenu($event, rowIndex, col)"
  >{{ shown }}</span>
</template>
