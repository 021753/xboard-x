<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { NButton, NIcon, NInput, NPopover } from 'naive-ui'
import {
  CheckmarkOutline,
  ChevronDownOutline,
  ChevronForwardOutline,
  CreateOutline,
  SearchOutline,
} from '@vicons/ionicons5'
import { api } from '@/api'
import { useSettingsStore } from '@/stores/settings'
import AiProviderLogo from '@/components/icons/AiProviderLogo.vue'
import {
  EFFORT_LABELS,
  mergeModelOptions,
  loadEffort,
  loadExtraModels,
  saveEffort,
  saveExtraModels,
  type AiEffort,
  type AiModelOption,
  PROVIDER_LABELS,
} from '@/utils/aiModels'

const settingsStore = useSettingsStore()
const open = ref(false)
const search = ref('')
const collapsed = ref(false)
const loading = ref(false)
const loadError = ref('')
const discovered = ref<string[]>([])
const extra = ref<string[]>(loadExtraModels())
const effort = ref<AiEffort>(loadEffort())
const effortOpen = ref(false)
const manual = ref(false)
const manualId = ref('')

const provider = computed(() => settingsStore.settings.ai_provider || 'deepseek')
const providerLabel = computed(() => PROVIDER_LABELS[provider.value] || provider.value)
const currentId = computed(() => settingsStore.settings.ai_model || '')

const models = computed(() => {
  const q = search.value.trim().toLowerCase()
  return mergeModelOptions(provider.value, currentId.value, discovered.value, extra.value).filter(
    (m) => !q || m.id.toLowerCase().includes(q) || m.displayName.toLowerCase().includes(q),
  )
})

const effortLabel = computed(() => EFFORT_LABELS[effort.value])

async function loadRemote() {
  if (!settingsStore.settings.ai_base_url?.trim()) return
  loading.value = true
  loadError.value = ''
  try {
    const list = await api.aiListModels()
    discovered.value = list.map((m) => m.id)
  } catch (e) {
    loadError.value = String(e)
  } finally {
    loading.value = false
  }
}

watch(open, (v) => {
  if (v) {
    extra.value = loadExtraModels()
    void loadRemote()
  } else {
    search.value = ''
    manual.value = false
    effortOpen.value = false
  }
})

async function selectModel(model: AiModelOption) {
  await settingsStore.save({ ai_model: model.id })
  open.value = false
}

async function applyManual() {
  const id = manualId.value.trim()
  if (!id) return
  extra.value = [...extra.value, id]
  saveExtraModels(extra.value)
  await settingsStore.save({ ai_model: id })
  manual.value = false
  manualId.value = ''
  open.value = false
}

function setEffort(v: AiEffort) {
  effort.value = v
  saveEffort(v)
  effortOpen.value = false
}

onMounted(() => {
  extra.value = loadExtraModels()
})
</script>

<template>
  <NPopover v-model:show="open" trigger="click" placement="top-end" :show-arrow="false">
    <template #trigger>
      <button type="button" class="model-trigger" :title="currentId">
        <AiProviderLogo :provider="provider" :model="currentId" :size="14" />
        <span class="model-id">{{ currentId || '选择模型' }}</span>
        <NIcon size="12"><ChevronDownOutline /></NIcon>
      </button>
    </template>
    <div class="picker">
      <div class="search">
        <NIcon size="14" class="search-icon"><SearchOutline /></NIcon>
        <NInput v-model:value="search" size="tiny" placeholder="搜索模型" clearable />
      </div>
      <button type="button" class="group-head" @click="collapsed = !collapsed">
        <NIcon size="14" :class="{ rot: !collapsed }"><ChevronForwardOutline /></NIcon>
        <AiProviderLogo :provider="provider" :model="currentId" :size="14" />
        <span>{{ providerLabel }}</span>
        <span v-if="loading" class="muted">加载中</span>
      </button>
      <div v-if="!collapsed" class="model-list">
        <div v-if="loadError && !models.length" class="hint">
          {{ loadError }}
          <button type="button" class="link" @click="loadRemote">重试</button>
        </div>
        <div v-else-if="!models.length" class="hint">{{ search ? '没有匹配的模型' : '暂无模型' }}</div>
        <button
          v-for="m in models"
          :key="m.id"
          type="button"
          class="model-item"
          :class="{ on: m.id === currentId }"
          @click="selectModel(m)"
        >
          <span class="model-name">
            {{ m.displayName }}
            <small v-if="m.displayName !== m.id">{{ m.id }}</small>
          </span>
          <NIcon v-if="m.id === currentId" size="14"><CheckmarkOutline /></NIcon>
        </button>
        <form v-if="manual" class="manual" @submit.prevent="applyManual">
          <NInput v-model:value="manualId" size="tiny" placeholder="模型 ID" />
          <NButton size="tiny" type="primary" :disabled="!manualId.trim()" attr-type="submit">确定</NButton>
        </form>
        <button v-else type="button" class="manual-btn" @click="manual = true">
          <NIcon size="13"><CreateOutline /></NIcon>
          手动输入模型 ID
        </button>
      </div>
      <div class="effort">
        <button type="button" class="effort-btn" @click="effortOpen = !effortOpen">
          <NIcon size="14"><ChevronForwardOutline /></NIcon>
          推理强度
          <span class="muted">{{ effortLabel }}</span>
        </button>
        <div v-if="effortOpen" class="effort-list">
          <button
            v-for="(label, key) in EFFORT_LABELS"
            :key="key"
            type="button"
            class="model-item"
            :class="{ on: effort === key }"
            @click="setEffort(key as AiEffort)"
          >
            <span>{{ label }}</span>
            <NIcon v-if="effort === key" size="14"><CheckmarkOutline /></NIcon>
          </button>
        </div>
      </div>
    </div>
  </NPopover>
</template>

<style scoped>
.model-trigger {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  max-width: 200px;
  border: 0;
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 12px;
  cursor: pointer;
  padding: 2px 6px;
  border-radius: 6px;
}

.model-trigger :deep(.ai-logo) {
  flex-shrink: 0;
  color: currentColor;
}

.model-id {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.picker {
  width: 300px;
  padding: 6px;
}

.search {
  position: relative;
  margin-bottom: 6px;
}

.search-icon {
  position: absolute;
  left: 8px;
  top: 50%;
  transform: translateY(-50%);
  z-index: 1;
  color: var(--xb-text-muted);
}

.search :deep(.n-input) {
  padding-left: 18px;
}

.search :deep(.n-input-wrapper) {
  padding-left: 22px;
}

.group-head,
.effort-btn,
.manual-btn,
.model-item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  border: 0;
  background: transparent;
  color: var(--xb-text);
  font-size: 12px;
  cursor: pointer;
  text-align: left;
}

.group-head {
  padding: 6px 8px;
  font-weight: 600;
}

.rot {
  transform: rotate(90deg);
}

.model-list {
  max-height: 240px;
  overflow: auto;
  padding-left: 10px;
  margin-left: 12px;
  border-left: 1px solid var(--xb-border);
}

.model-item {
  padding: 6px 8px;
  border-radius: 6px;
}

.model-item.on,
.model-item:hover,
.group-head:hover,
.effort-btn:hover,
.manual-btn:hover {
  background: var(--xb-surface-inset, rgba(0, 0, 0, 0.04));
}

.model-name {
  flex: 1;
  min-width: 0;
}

.model-name small {
  display: block;
  color: var(--xb-text-muted);
  font-size: 10px;
}

.hint,
.muted {
  color: var(--xb-text-muted);
  font-size: 11px;
}

.hint {
  padding: 8px;
}

.link {
  border: 0;
  background: none;
  color: var(--n-primary-color, #18a058);
  cursor: pointer;
}

.manual {
  display: flex;
  gap: 6px;
  padding: 6px 8px;
}

.manual-btn {
  padding: 6px 8px;
  color: var(--xb-text-muted);
}

.effort {
  margin-top: 6px;
  padding-top: 6px;
  border-top: 1px solid var(--xb-border);
}

.effort-btn {
  padding: 6px 8px;
  justify-content: flex-start;
}

.effort-btn .muted {
  margin-left: auto;
}

.effort-list {
  padding: 0 4px 4px;
}
</style>
