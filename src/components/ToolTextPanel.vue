<script setup lang="ts">
import { NButton, NIcon, NInput, useMessage } from 'naive-ui'
import { CopyOutline } from '@vicons/ionicons5'

const props = defineProps<{ label: string; readonly?: boolean; placeholder?: string }>()
const value = defineModel<string>({ required: true })
const message = useMessage()

async function copy() {
  try {
    await navigator.clipboard.writeText(value.value)
    message.success('已复制' + props.label)
  } catch {
    message.error('无法访问剪贴板，请手动复制')
  }
}
</script>

<template>
  <section class="text-panel">
    <div class="panel-title">
      <strong>{{ label }}</strong>
      <span>{{ value.length.toLocaleString() }} 字符</span>
      <NButton size="tiny" quaternary :disabled="!value" :title="'复制' + label" @click="copy">
        <template #icon><NIcon><CopyOutline /></NIcon></template>复制
      </NButton>
    </div>
    <NInput v-model:value="value" :readonly="readonly" :bordered="false" :input-props="{ 'aria-label': label, spellcheck: false }"
      type="textarea" :placeholder="placeholder || '输入' + label" :resizable="false" />
  </section>
</template>

<style scoped>
.text-panel {
  min-width: 0;
  display: flex;
  flex-direction: column;
  background: var(--xb-surface);
  border: 1px solid var(--xb-border);
  border-radius: 12px;
  overflow: hidden;
  box-shadow: 0 2px 5px #00000004;
}
.text-panel:focus-within { border-color: var(--xb-primary); }
.panel-title {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px 10px 16px;
  border-bottom: 1px solid var(--xb-border-soft);
  color: var(--xb-text-secondary);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}
strong { color: var(--xb-text); font-size: 13px; }
.panel-title span { margin-right: auto; }
.text-panel .n-input {
  flex: 1;
  min-height: 0;
  --n-color: transparent !important;
  --n-color-focus: transparent !important;
  --n-box-shadow-focus: none !important;
}
.text-panel :deep(textarea) { font: 13px/1.75 ui-monospace, Menlo, Consolas, monospace; }
</style>
