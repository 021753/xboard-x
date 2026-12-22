<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { ChevronDownOutline, FlameOutline, SearchOutline, SparklesOutline, Star, StarOutline } from '@vicons/ionicons5'
import { NDropdown, NIcon, NInput, useMessage } from 'naive-ui'
import { open } from '@tauri-apps/plugin-shell'
import { AI_TOOL_CATEGORIES, type AiToolItem } from '@/data/aiToolsCatalog'

const message = useMessage()
const keyword = ref('')
const brokenIcons = reactive<Record<string, boolean>>({})

const scroll = ref<HTMLElement>()
const category = ref('')
const favoritesOnly = ref(false)
const favoriteKey = 'xb-ai-kit-favorites'
const catalog = new Map(AI_TOOL_CATEGORIES.flatMap(c => c.items.map(item => [item.url, item] as const)))
const shortcuts = AI_TOOL_CATEGORIES.slice(0, 8)
const more = AI_TOOL_CATEGORIES.slice(shortcuts.length).map(c => ({ label: c.name, key: c.name }))
const moreSelected = computed(() => more.some(c => c.key === category.value))

function readFavorites() {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(favoriteKey) || '[]')
    if (Array.isArray(saved)) return new Set<string>(saved.filter(url => catalog.has(url)))
  } catch { /* Storage may be unavailable. */ }
  return new Set<string>()
}

const favorites = ref(readFavorites())
function toggleFavorite(url: string) {
  const list = favorites.value
  if (list.has(url)) list.delete(url)
  else list.add(url)
  try {
    localStorage.setItem(favoriteKey, JSON.stringify([...list]))
  } catch {
    message.warning('收藏仅在当前页面有效')
  }
}

function reset() {
  category.value = ''
  favoritesOnly.value = false
  keyword.value = ''
}

watch([keyword, category, favoritesOnly], () => {
  if (scroll.value) scroll.value.scrollTop = 0
})

const visibleCategories = computed(() => {
  const q = keyword.value.trim().toLowerCase()
  const groups = category.value ? AI_TOOL_CATEGORIES.filter(c => c.name === category.value) : AI_TOOL_CATEGORIES
  if (!q && !favoritesOnly.value) return groups
  // 同一工具会出现在热门和专题中，搜索和收藏时只展示一次。
  const matches = new Map<string, AiToolItem>()
  for (const group of groups) {
    const byCategory = group.name.toLowerCase().includes(q)
    for (const item of group.items) {
      if (favoritesOnly.value && !favorites.value.has(item.url)) continue
      if (byCategory || [item.title, item.desc, item.url].some(field => field.toLowerCase().includes(q))) {
        matches.set(item.url, item)
      }
    }
  }
  return matches.size ? [{ name: q ? '搜索结果' : '我的收藏', items: [...matches.values()] }] : []
})

function iconKey(catName: string, item: AiToolItem) {
  return `${catName}::${item.title}`
}

function onIconError(key: string) {
  brokenIcons[key] = true
}

function avatarColor(title: string) {
  const palette = ['#3b82f6', '#8b5cf6', '#06b6d4', '#10b981', '#f59e0b', '#ec4899', '#6366f1', '#14b8a6']
  let hash = 0
  for (let i = 0; i < title.length; i += 1) hash = (hash * 31 + title.charCodeAt(i)) >>> 0
  return palette[hash % palette.length]
}

async function openTool(item: AiToolItem) {
  try {
    await open(item.url)
  } catch {
    try {
      window.open(item.url, '_blank', 'noopener,noreferrer')
    } catch (err) {
      message.error(`无法打开链接：${String(err)}`)
    }
  }
}
</script>

<template>
  <section class="ai-nav">
    <header class="ai-hero">
      <div class="hero-row">
        <h1>
          <span class="mark"><NIcon size="21"><SparklesOutline /></NIcon></span>
          AI 工具集
          <small>{{ catalog.size }}</small>
        </h1>
        <div class="actions">
          <NInput v-model:value="keyword" clearable placeholder="搜索名称、用途或网址" @keydown.esc="keyword = ''">
            <template #prefix><NIcon size="16"><SearchOutline /></NIcon></template>
          </NInput>
          <button type="button" class="saved" :aria-pressed="favoritesOnly" @click="favoritesOnly = !favoritesOnly">
            <NIcon size="15"><Star v-if="favoritesOnly" /><StarOutline v-else /></NIcon>
            收藏 {{ favorites.size }}
          </button>
        </div>
      </div>
      <nav aria-label="AI 工具分类">
        <div class="shortcuts">
          <button type="button" :aria-pressed="!category" @click="category = ''">全部</button>
          <button
            v-for="c in shortcuts" :key="c.name" type="button"
            :aria-pressed="category === c.name" @click="category = c.name"
          >{{ c.name.replace(/^AI/, '').replace(/工具$/, '') }}</button>
        </div>
        <NDropdown trigger="click" :options="more" :value="category" @select="category = $event">
          <button type="button" class="more" :aria-pressed="moreSelected">
            {{ moreSelected ? category : '更多分类' }} <NIcon size="13"><ChevronDownOutline /></NIcon>
          </button>
        </NDropdown>
      </nav>
    </header>
    <div ref="scroll" class="ai-scroll">
      <div class="ai-body">
        <div v-if="!visibleCategories.length" class="ai-empty">
          <NIcon size="30"><StarOutline v-if="favoritesOnly" /><SearchOutline v-else /></NIcon>
          <p>{{ favoritesOnly && !favorites.size ? '点击卡片上的星标，收藏常用工具' : '没有符合当前条件的工具' }}</p>
          <button type="button" @click="reset">查看全部工具</button>
        </div>
        <section v-for="cat in visibleCategories" :key="cat.name" class="ai-section">
          <div class="sec-head">
            <span class="sec-badge" :class="{ hot: cat.name === '热门工具' }">
              <NIcon v-if="cat.name === '热门工具'" :size="14"><FlameOutline /></NIcon>
              {{ cat.name }}
            </span>
            <span class="sec-count">{{ cat.items.length }}</span>
          </div>

          <div class="ai-grid">
            <div v-for="item in cat.items" :key="item.url" class="ai-card">
              <button
                type="button"
                class="open-tool"
                :title="`${item.title} — ${item.desc}`"
                @click="openTool(item)"
              >
                <span class="ai-ico">
                  <img
                    v-if="item.icon && !brokenIcons[iconKey(cat.name, item)]"
                    :src="item.icon"
                    alt=""
                    loading="lazy"
                    referrerpolicy="no-referrer"
                    @error="onIconError(iconKey(cat.name, item))"
                  />
                  <span v-else class="ai-fallback" :style="{ background: avatarColor(item.title) }">
                    {{ item.title.slice(0, 1).toUpperCase() }}
                  </span>
                </span>
                <span class="ai-info">
                  <strong class="ai-title">{{ item.title }}</strong>
                  <span class="ai-desc">{{ item.desc || item.url }}</span>
                </span>
              </button>
              <button
                type="button" class="star" :aria-pressed="favorites.has(item.url)"
                :title="(favorites.has(item.url) ? '取消收藏 ' : '收藏 ') + item.title"
                @click="toggleFavorite(item.url)"
              >
                <NIcon size="15"><Star v-if="favorites.has(item.url)" /><StarOutline v-else /></NIcon>
              </button>
            </div>
          </div>
        </section>
      </div>
    </div>
  </section>
</template>

<style scoped>
.ai-nav {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  container-type: inline-size;
  --pad: clamp(18px, 2.5cqw, 32px);
}
.ai-hero {
  padding: 18px var(--pad) 12px;
  border-bottom: 1px solid var(--xb-border);
  background: var(--xb-surface);
}
.hero-row, h1, .actions, nav, .shortcuts, .sec-head, .sec-badge, button {
  display: flex;
  align-items: center;
}
.hero-row { justify-content: space-between; gap: 12px; }
h1 { font-size: 19px; font-weight: 650; margin: 0; gap: 10px; white-space: nowrap; }
.mark, .ai-empty > .n-icon {
  display: grid;
  place-items: center;
  background: var(--xb-primary-soft);
  color: var(--xb-primary);
  width: 36px;
  height: 36px;
  border-radius: 11px;
}
small, .sec-count {
  font: 500 12px/20px ui-monospace, monospace;
  color: var(--xb-text-secondary);
  background: var(--xb-border-soft);
  padding: 0 7px;
  border-radius: 6px;
}
.actions { width: min(52%, 480px); gap: 10px; }
.actions .n-input { min-width: 0; }
button {
  background: none;
  border: 0;
  padding: 0;
  color: var(--xb-text-secondary);
  font-size: 13px;
  cursor: pointer;
}
.saved, nav button { white-space: nowrap; gap: 6px; padding: 0 12px; height: 29px; border-radius: 8px; }
.saved { height: 34px; border: 1px solid var(--xb-border); }
nav { margin-top: 15px; gap: 6px; }
.shortcuts { gap: 3px; overflow-x: auto; }
.more { flex-shrink: 0; }
nav button:hover, .saved:hover { background: var(--xb-surface-inset); }
nav button[aria-pressed=true], .saved[aria-pressed=true] {
  background: var(--xb-primary-soft);
  color: var(--xb-primary);
  font-weight: 600;
  border-color: var(--xb-primary-border);
}
.ai-scroll { flex: 1; min-height: 0; overflow-y: auto; background: var(--xb-surface-inset); }
.ai-body { padding: 20px var(--pad) 32px; }
.ai-empty { display: grid; justify-items: center; margin-top: 10vh; color: var(--xb-text-secondary); }
.ai-empty button { color: var(--xb-primary); }
.ai-section + .ai-section { margin-top: 26px; }
.sec-head { gap: 8px; margin-bottom: 12px; }
.sec-badge { gap: 6px; font-size: 15px; font-weight: 600; }
.hot .n-icon { color: #f28337; }
.ai-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 226px), 1fr)); gap: 12px; }
.ai-card {
  position: relative;
  background: var(--xb-surface);
  border: 1px solid var(--xb-border);
  border-radius: 13px;
  transition: border-color .15s, box-shadow .15s;
}
.ai-card:hover, .ai-card:focus-within {
  border-color: color-mix(in srgb, var(--xb-primary) 32%, var(--xb-border));
  box-shadow: 0 4px 16px #0000000a;
}
.open-tool {
  width: 100%;
  text-align: left;
  padding: 13px;
  gap: 11px;
  border-radius: inherit;
  align-items: flex-start;
}
.star { position: absolute; top: 7px; right: 6px; padding: 7px; color: var(--xb-text-muted); }
.star[aria-pressed=true], .star:hover { color: #e9a226; }
@container (max-width: 640px) {
  .hero-row { align-items: stretch; flex-direction: column; }
  .actions { width: 100%; }
  nav button { padding: 0 8px; }
  .ai-grid { gap: 8px; }
}

.ai-ico {
  width: 38px;
  height: 38px;
  border-radius: 10px;
  overflow: hidden;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--xb-bg);
  border: 1px solid var(--xb-border);
}

.ai-ico img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.ai-fallback {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  color: #fff;
  font-size: 15px;
  font-weight: 700;
}

.ai-info {
  min-width: 0;
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.ai-title {
  padding-right: 21px;
  font-size: 13.5px;
  font-weight: 600;
  color: var(--xb-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.ai-desc {
  font-size: 12px;
  color: var(--xb-text-secondary);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow-wrap: anywhere;
  line-height: 17px;
  min-height: 34px;
  overflow: hidden;
  text-overflow: ellipsis;
}

</style>
