<script setup lang="ts">
import { computed, ref } from 'vue'

const props = defineProps<{
  modelValue: string
  placeholder?: string
  disabled?: boolean
  readonly?: boolean
}>()

const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

const ta = ref<HTMLTextAreaElement | null>(null)
const gutter = ref<HTMLElement | null>(null)

const lineCount = computed(() => Math.max(1, (props.modelValue || '').split('\n').length))

function onInput(ev: Event) {
  emit('update:modelValue', (ev.target as HTMLTextAreaElement).value)
}

function onScroll() {
  if (ta.value && gutter.value) gutter.value.scrollTop = ta.value.scrollTop
}
</script>

<template>
  <div class="ln-editor" :class="{ disabled }">
    <div ref="gutter" class="ln-gutter">
      <span v-for="n in lineCount" :key="n">{{ n }}</span>
    </div>
    <textarea
      ref="ta"
      :value="modelValue"
      :placeholder="placeholder"
      :disabled="disabled"
      :readonly="readonly"
      spellcheck="false"
      @input="onInput"
      @scroll="onScroll"
    />
  </div>
</template>

<style scoped>
.ln-editor {
  display: flex;
  min-height: 0;
  flex: 1 1 0;
  height: 100%;
  border: 1px solid var(--xb-border);
  background: var(--xb-surface);
  overflow: hidden;
}

.ln-gutter {
  flex: 0 0 40px;
  overflow: hidden;
  padding: 8px 0;
  text-align: right;
  color: var(--xb-text-muted);
  font-family: 'Cascadia Code', Consolas, monospace;
  font-size: 12px;
  line-height: 20px;
  background: var(--xb-bg);
  border-right: 1px solid var(--xb-border);
  user-select: none;
}

.ln-gutter span {
  display: block;
  padding-right: 8px;
}

textarea {
  flex: 1 1 0;
  min-width: 0;
  border: none;
  outline: none;
  resize: none;
  padding: 8px 12px;
  font-family: 'Cascadia Code', Consolas, monospace;
  font-size: 13px;
  line-height: 20px;
  color: var(--xb-text);
  background: transparent;
}

textarea::placeholder {
  color: var(--xb-text-muted);
}

.disabled {
  opacity: 0.55;
  pointer-events: none;
}
</style>
