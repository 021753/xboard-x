<script setup lang="ts">
import { computed, ref } from 'vue'
import {
  AppstoreOutlined, ApiOutlined, CloseOutlined, CodeOutlined, DatabaseOutlined,
  ExpandOutlined, ThunderboltOutlined, ToolOutlined, LeftOutlined, RightOutlined,
  ZoomInOutlined, CompressOutlined,
} from '@ant-design/icons-vue'
import services from '../assets/desktop/service-catalog.png'
import database from '../assets/desktop/mysql-orders.png'
import terminal from '../assets/desktop/ssh-session.png'
import api from '../assets/desktop/http-client.png'
import assistant from '../assets/desktop/ai-workspace.png'
import tools from '../assets/desktop/tool-catalog.png'

import { t } from '../locale'

const screens = computed(() => [
  { label: t('软件服务', 'Services'), icon: AppstoreOutlined, src: services, alt: t('本地服务安装、版本选择和运行状态', 'Install local services, select versions and monitor status') },
  { label: t('数据库', 'Database'), icon: DatabaseOutlined, src: database, alt: t('数据库工作台中的 MySQL 订单表、字段类型和筛选工具', 'Explore MySQL orders, column types and filters') },
  { label: t('远程终端', 'SSH'), icon: CodeOutlined, src: terminal, alt: t('SSH 终端显示 Ubuntu 服务器的负载、磁盘和内存用量', 'Check Ubuntu load, disk and memory usage over SSH') },
  { label: t('API 调试', 'API'), icon: ApiOutlined, src: api, alt: t('HTTP 请求参数和响应面板', 'Edit HTTP requests and inspect responses') },
  { label: t('AI 助手', 'AI assistant'), icon: ThunderboltOutlined, src: assistant, alt: t('Xboard 智能助手围绕所选连接提供编写 SQL、优化查询和排查报错的入口', 'Write SQL, tune queries and troubleshoot errors') },
  { label: t('工具箱', 'Toolbox'), icon: ToolOutlined, src: tools, alt: t('工具箱中的 AI 工具分类与搜索', 'Search and browse AI tools') },
])
const selected = ref(0)
const current = computed(() => screens.value[selected.value])
const viewer = ref<HTMLDialogElement>()
const zoomed = ref(false)
let touchStart: Touch | undefined

function step(delta: number) {
  zoomed.value = false
  selected.value = (selected.value + delta + screens.value.length) % screens.value.length
}

function swipe(event: TouchEvent) {
  const start = touchStart
  touchStart = undefined
  if (!start || zoomed.value || event.touches.length) return
  const end = event.changedTouches[0]
  const dx = end.clientX - start.clientX
  if (Math.abs(dx) < 48 || Math.abs(dx) < 2 * Math.abs(end.clientY - start.clientY)) return
  event.preventDefault()
  step(dx < 0 ? 1 : -1)
}
</script>

<template>
  <div class="preview" @keydown.left.prevent="step(-1)" @keydown.right.prevent="step(1)">
    <div class="switcher" role="group" :aria-label="t('桌面端预览', 'Desktop preview')">
      <button v-for="(screen, i) in screens" :key="screen.label"
        :aria-pressed="selected === i" @click="selected = i">
        <component :is="screen.icon" />{{ screen.label }}
      </button>
    </div>
    <button class="screen" :aria-label="t('放大查看', 'Enlarge ') + current.label" @click="viewer?.showModal()"
      @touchstart="touchStart = $event.touches.length === 1 ? $event.touches[0] : undefined" @touchend="swipe">
      <img :src="current.src" :alt="current.alt" />
    </button>
    <div class="toolbar caption">
      <span class="counter">{{ selected + 1 }} / {{ screens.length }}</span>
      <span class="description" aria-live="polite">{{ current.alt }}</span>
      <button class="expand" @click="viewer?.showModal()"><ExpandOutlined />{{ t("放大查看","Enlarge") }}</button>
    </div>
    <dialog ref="viewer" :aria-label="current.label" @click.self="viewer?.close()" @close="zoomed = false">
      <div class="toolbar">
        <button :aria-label="t('上一张', 'Previous')" @click="step(-1)"><LeftOutlined /></button>
        <span aria-live="polite">{{ current.label }} <span class="counter">{{ selected + 1 }} / {{ screens.length }}</span></span>
        <button :aria-label="t('下一张', 'Next')" @click="step(1)"><RightOutlined /></button>
        <button class="zoom" @click="zoomed = !zoomed">
          <CompressOutlined v-if="zoomed" /><ZoomInOutlined v-else />
          {{ zoomed ? t('适应窗口', 'Fit') : t('原始尺寸', 'Actual size') }}
        </button>
        <button :aria-label="t('关闭预览', 'Close')" @click="viewer?.close()"><CloseOutlined /></button>
      </div>
      <div :key="current.src" class="detail" :class="{ zoomed }" tabindex="0"
        @touchstart="touchStart = $event.touches.length === 1 ? $event.touches[0] : undefined" @touchend="swipe">
        <img :src="current.src" :alt="current.alt" @click="zoomed = !zoomed" />
      </div>
    </dialog>
  </div>
</template>

<style scoped>
.preview {
  margin: 48px auto 0;
  border: 1px solid #cfe4d9;
  border-radius: 19px;
  background: white;
  box-shadow: 0 0 0 7px #ffffff96, 0 24px 64px #1055381a;
  overflow: hidden;
}
button {
  background: transparent;
  color: inherit;
  border: none;
  cursor: pointer;
}
.switcher {
  display: flex;
  justify-content: center;
  gap: clamp(4px, 2vw, 32px);
  padding: 14px;
  border-bottom: 1px solid #e5eee9;
  color: #49594f;
}
.switcher button, .toolbar button {
  display: inline-flex;
  justify-content: center;
  align-items: center;
  gap: 8px;
  padding: 9px 15px;
  border-radius: 9px;
  font-size: 15px;
  font-weight: 600;
}
.switcher button:hover, .toolbar button:hover { background: #f3f7f5; }
.switcher [aria-pressed="true"] { color: #087843; background: #e4f8ed; }
.switcher .anticon { font-size: 18px; }
.screen {
  display: block;
  position: relative;
  width: 100%;
  aspect-ratio: 1.545;
  padding: 0;
  cursor: zoom-in;
  outline-offset: -4px;
}
img { display: block; width: 100%; object-fit: contain; }
.screen img { height: 100%; }
.screen, .detail:not(.zoomed) { touch-action: pan-y pinch-zoom; }
dialog {
  margin: auto;
  width: min(96vw, 136dvh, 2250px);
  max-width: 96vw;
  max-height: 96dvh;
  border: none;
  border-radius: 14px;
}
dialog::backdrop { background: #071e19ad; }
.toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px;
  font-weight: 600;
  border-bottom: 1px solid var(--line);
}
.caption { border-top: 1px solid #e5eee9; border-bottom: none; padding-left: 20px; gap: 16px; }
.counter { color: #617369; font-size: 13px; white-space: nowrap; font-variant-numeric: tabular-nums; }
.description { color: #40584c; font-weight: 400; font-size: 14px; text-align: left; }
.toolbar .zoom, .toolbar .expand { margin-left: auto; color: #087843; white-space: nowrap; background: #eaf8f0; }
.detail { overflow: auto; max-height: calc(96dvh - 62px); }
.detail img { max-height: calc(96dvh - 62px); cursor: zoom-in; }
.detail.zoomed img { width: auto; max-width: none; max-height: none; cursor: zoom-out; margin: auto; }
@media (max-width: 850px) {
  .switcher { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; padding: 8px; }
  .switcher button { padding: 8px 0; font-size: 13px; gap: 4px; }
  .switcher .anticon { font-size: 15px; }
  .preview { margin-top: 32px; border-radius: 12px; }
  .toolbar { gap: 3px; padding: 6px; font-size: 13px; }
  .toolbar button { padding: 9px; font-size: 13px; gap: 4px; }
  .caption { padding-left: 12px; gap: 8px; }
  .description { font-size: 12px; }
  .caption .counter { display: none; }
}
</style>
