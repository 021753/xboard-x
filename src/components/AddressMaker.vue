<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { CopyOutline, RefreshOutline } from '@vicons/ionicons5'
import { NButton, NIcon, NSelect, useMessage } from 'naive-ui'
import { httpRequest } from '@/api'
import { addressApiPaths, addressCountries, addressFromRemote, generateAddress, type AddressSample } from '@/data/addressFormats'

const message = useMessage()
const countryId = ref('us')
const busy = ref(false)
const sample = ref<AddressSample | null>(null)
const board = ref<HTMLElement | null>(null)
let lastBoardWidth = 0

function equalizeCards() {
  const root = board.value
  if (!root) return
  const cards = [...root.children] as HTMLElement[]
  const width = root.clientWidth
  const widthChanged = width !== lastBoardWidth
  lastBoardWidth = width
  if (widthChanged) {
    for (const card of cards) card.style.minHeight = ''
  }
  if (cards.length < 2 || width < 980) {
    for (const card of cards) card.style.minHeight = ''
    return
  }
  if (!widthChanged && cards.every((card) => card.style.minHeight)) return
  const max = Math.max(...cards.map((card) => card.offsetHeight))
  const height = `${Math.ceil(max)}px`
  for (const card of cards) card.style.minHeight = height
}

const countryOptions = computed(() => {
  const grouped = new Map<string, { label: string; value: string }[]>()
  for (const item of addressCountries) {
    const list = grouped.get(item.region) ?? []
    list.push({ label: item.name, value: item.id })
    grouped.set(item.region, list)
  }
  return [...grouped.entries()].map(([region, children]) => ({
    type: 'group' as const,
    label: region,
    key: region,
    children,
  }))
})

async function regenerate() {
  const id = countryId.value
  const path = addressApiPaths[id]
  if (!path) {
    sample.value = generateAddress(id)
    return
  }
  busy.value = true
  try {
    const res = await httpRequest({
      method: 'POST',
      url: 'https://www.meiguodizhi.com/api/v1/dz',
      headers: [
        { key: 'content-type', value: 'application/json' },
        { key: 'accept', value: 'application/json' },
        { key: 'origin', value: 'https://www.meiguodizhi.com' },
        { key: 'referer', value: 'https://www.meiguodizhi.com/' },
      ],
      bodyKind: 'json',
      bodyText: JSON.stringify({ city: '', path, method: 'refresh' }),
      timeoutMs: 20000,
    })
    const payload = JSON.parse(res.body) as { status?: string; address?: Record<string, unknown> }
    if (payload.status !== 'ok' || !payload.address) {
      throw new Error('随机地址接口没有返回地址')
    }
    sample.value = addressFromRemote(id, payload.address)
  } catch (error) {
    sample.value = generateAddress(id)
    message.warning(error instanceof Error ? error.message : '在线随机失败，已改用本地示例')
  } finally {
    busy.value = false
  }
}

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    message.success('已复制')
  } catch {
    message.error('复制失败')
  }
}

watch(sample, async () => {
  lastBoardWidth = 0
  await nextTick()
  equalizeCards()
})

watch(board, (el, _, onCleanup) => {
  if (!el || typeof ResizeObserver === 'undefined') return
  const observer = new ResizeObserver(() => equalizeCards())
  observer.observe(el)
  onCleanup(() => observer.disconnect())
})

onMounted(() => {
  void regenerate()
})

function copyAll() {
  if (!sample.value) return
  const text = sample.value.sections
    .map((section) => [section.title, ...section.fields.map((field) => `${field.label}\t${field.value}`)].join('\n'))
    .join('\n\n')
  void copyText(text)
}
</script>

<template>
  <div class="address">
    <header class="head">
      <h2>地址生成器</h2>
    </header>
    <p class="disclaimer">
      该地址生成器的目的只是为了大家学习，学习各国的地址格式，了解地名和街道的名称，请不要用于非法用途。
    </p>
    <div class="toolbar">
      <NSelect
        v-model:value="countryId"
        filterable
        :options="countryOptions"
        placeholder="选择国家或地区"
      />
      <NButton type="primary" :loading="busy" @click="regenerate">
        <template #icon><NIcon><RefreshOutline /></NIcon></template>
        随机
      </NButton>
      <NButton v-if="sample" quaternary @click="copyAll">
        <template #icon><NIcon><CopyOutline /></NIcon></template>
        复制全部
      </NButton>
    </div>
    <p v-if="!sample" class="empty">选择国家或地区后，点「随机」才会生成一组新资料。</p>
    <div v-else ref="board" class="sections">
      <section v-for="section in sample.sections" :key="section.title">
        <h3>{{ section.title }}</h3>
        <div v-for="field in section.fields" :key="`${section.title}-${field.label}`" class="row">
          <span>{{ field.label }}</span>
          <div class="value">
            <strong>{{ field.value }}</strong>
            <button type="button" class="copy" @click="copyText(field.value)">复制</button>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.address {
  display: flex;
  flex-direction: column;
  gap: 14px;
  flex: 1;
  min-height: 0;
  padding: 22px 26px 28px;
  overflow: auto;
}

.head h2 {
  margin: 0;
  font-size: 20px;
  font-weight: 600;
}

.disclaimer {
  margin: 0;
  padding: 10px 14px;
  border: 1px solid color-mix(in srgb, var(--xb-primary) 22%, var(--xb-border));
  border-radius: 10px;
  background: color-mix(in srgb, var(--xb-primary) 6%, var(--xb-surface));
  font-size: 13px;
  line-height: 1.6;
  color: var(--xb-text-secondary);
}

.toolbar {
  display: flex;
  gap: 8px;
  align-items: center;
  max-width: 640px;
}

.toolbar :deep(.n-select) {
  width: 240px;
}

.empty {
  margin: 0;
  color: var(--xb-text-muted);
  font-size: 13px;
}

.sections {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 14px;
  align-items: stretch;
}

section {
  height: 100%;
  box-sizing: border-box;
  border: 1px solid var(--xb-border);
  border-radius: 14px;
  background: var(--xb-surface);
  overflow: hidden;
}

section h3 {
  margin: 0;
  padding: 12px 16px;
  font-size: 13px;
  font-weight: 650;
  background: var(--xb-surface-inset);
  border-bottom: 1px solid var(--xb-border);
}

.row {
  display: grid;
  grid-template-columns: 88px minmax(0, 1fr);
  gap: 4px 12px;
  align-items: center;
  padding: 10px 14px;
  border-top: 1px solid var(--xb-border-soft);
}

.row:first-of-type {
  border-top: 0;
}

.row > span {
  color: var(--xb-text-muted);
  font-size: 12px;
}

.value {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.value strong {
  font-weight: 550;
  line-height: 1.45;
  word-break: break-word;
}

.copy {
  flex: none;
  padding: 0;
  border: 0;
  color: var(--xb-primary);
  font-size: 13px;
  font-weight: 600;
  background: transparent;
}

.copy:hover {
  color: color-mix(in srgb, var(--xb-primary) 80%, #000);
}

@media (max-width: 980px) {
  .sections {
    grid-template-columns: 1fr;
  }
}
</style>
