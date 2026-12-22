<script setup lang="ts">
import { computed, onActivated, onDeactivated, onMounted, onUnmounted, ref, watch } from 'vue'
import { NButton, NCheckbox, NIcon, NInput, NModal, useMessage } from 'naive-ui'
import { ContractOutline, ExpandOutline, RefreshOutline, SearchOutline } from '@vicons/ionicons5'
import { ftpExec } from '@/api'
import { useCiStore } from '@/stores/ciJobs'
import { useSessionsStore } from '@/stores/sessions'
import { readRemoteWebhookEventsCommand, readRemoteWebhookLogCommand } from '@/utils/remoteWebhook'

const props = defineProps<{
  profileId: string
  sessionId: string
  siteName: string
  siteKind: string
  remotePath: string
}>()

const message = useMessage()
const store = useCiStore()
const sessions = useSessionsStore()

const effectiveProfileId = computed(() => {
  if (props.sessionId) {
    const tab = sessions.ftpTabs.find((t) => t.backendSessionId === props.sessionId)
    if (tab?.profileId) return tab.profileId
  }
  return props.profileId || sessions.activeFtpTab()?.profileId || ''
})

const linkedJob = computed(() =>
  store.findForSite(effectiveProfileId.value, props.siteKind, props.siteName, props.remotePath),
)

const source = ref<'remote' | 'events' | 'local'>('remote')
const loading = ref(false)
const live = ref(true)
const remoteLog = ref('')
const eventsLog = ref('')
const search = ref('')
const onlyMatches = ref(false)
const fullscreen = ref(false)
let timer: number | null = null

const currentText = computed(() => {
  if (source.value === 'local') {
    return linkedJob.value?.lastLog || '暂无本机手动发版日志。'
  }
  if (source.value === 'events') {
    return (
      eventsLog.value ||
      '暂无 Webhook 回调记录。\n如果推送代码后这里仍为空，请检查：\n1. 已在「自动发版」打开开关并点击「保存自动发版」\n2. 云服务器安全组已放行 8787 端口（TCP 入方向）\n3. Gitee / GitHub / GitLab 中配置的 Webhook URL 与当前服务器 IP/端口一致'
    )
  }
  return (
    remoteLog.value ||
    '暂无服务器自动发版日志。\n推送代码触发 Webhook 后，服务器构建与部署输出会实时记录在这里；也可切到「Webhook 回调记录」查看是否收到推送请求。'
  )
})

function escapeHtml(raw: string) {
  return raw.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
}

const matchStats = computed(() => {
  const q = search.value.trim()
  if (!q) return { count: 0, lines: 0 }
  const lowerQ = q.toLowerCase()
  let count = 0
  let lines = 0
  for (const line of currentText.value.split('\n')) {
    const lower = line.toLowerCase()
    let idx = lower.indexOf(lowerQ)
    if (idx >= 0) {
      lines += 1
      while (idx >= 0) {
        count += 1
        idx = lower.indexOf(lowerQ, idx + lowerQ.length)
      }
    }
  }
  return { count, lines }
})

const renderedHtml = computed(() => {
  const raw = currentText.value
  const q = search.value.trim()
  if (!q) return escapeHtml(raw)
  const lowerQ = q.toLowerCase()
  const lines = onlyMatches.value
    ? raw.split('\n').filter((line) => line.toLowerCase().includes(lowerQ))
    : raw.split('\n')
  if (!lines.length) return escapeHtml(`没有匹配「${q}」的日志行`)
  const escapedQ = q.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const splitRe = new RegExp(`(${escapedQ})`, 'gi')
  return lines
    .map((line) =>
      line
        .split(splitRe)
        .map((part, idx) =>
          idx % 2 === 1 ? `<mark class="log-mark">${escapeHtml(part)}</mark>` : escapeHtml(part),
        )
        .join(''),
    )
    .join('\n')
})

async function refresh(quiet = false) {
  if (!props.sessionId) return
  if (!quiet) loading.value = true
  try {
    const tasks: Promise<void>[] = []
    if (linkedJob.value) {
      tasks.push(
        ftpExec(props.sessionId, readRemoteWebhookLogCommand(linkedJob.value.id), 15).then((out) => {
          remoteLog.value = out.trim()
        }),
      )
    } else {
      remoteLog.value = ''
    }
    tasks.push(
      ftpExec(props.sessionId, readRemoteWebhookEventsCommand(), 15).then((out) => {
        eventsLog.value = out.trim()
      }),
    )
    await Promise.all(tasks)
  } catch (e) {
    if (!quiet) message.error(`读取发版日志失败：${e}`)
  } finally {
    loading.value = false
  }
}

function stopLive() {
  if (timer != null) {
    window.clearInterval(timer)
    timer = null
  }
}

function toggleLive() {
  live.value = !live.value
  stopLive()
  if (live.value) {
    void refresh(true)
    timer = window.setInterval(() => void refresh(true), 3000)
  }
}

watch(
  () => [effectiveProfileId.value, props.siteKind, props.siteName] as const,
  () => void refresh(false),
)

onMounted(() => {
  void refresh(false)
  if (live.value) {
    timer = window.setInterval(() => void refresh(true), 3000)
  }
})

onActivated(() => {
  if (live.value && timer === null) {
    void refresh(true)
    timer = window.setInterval(() => void refresh(true), 3000)
  }
})

onDeactivated(() => {
  stopLive()
})

onUnmounted(() => {
  stopLive()
})
</script>

<template>
  <div class="rlogs">
    <div class="source-tabs">
      <button type="button" :class="{ on: source === 'remote' }" @click="source = 'remote'">服务器自动发版日志</button>
      <button type="button" :class="{ on: source === 'events' }" @click="source = 'events'">Webhook 回调记录</button>
      <button type="button" :class="{ on: source === 'local' }" @click="source = 'local'">本机手动发版日志</button>
    </div>

    <div class="toolbar">
      <NButton type="primary" size="small" :loading="loading" @click="refresh(false)">
        <template #icon><NIcon><RefreshOutline /></NIcon></template>
        刷新
      </NButton>
      <NButton size="small" :type="live ? 'primary' : 'default'" @click="toggleLive">
        {{ live ? '停止实时' : '实时刷新' }}
      </NButton>
      <NInput
        v-model:value="search"
        size="small"
        clearable
        placeholder="搜索日志关键词…"
        style="flex: 1; min-width: 160px"
      >
        <template #prefix><NIcon><SearchOutline /></NIcon></template>
      </NInput>
      <span v-if="search.trim()" class="match-count">{{ matchStats.count }} 处</span>
      <NCheckbox v-if="search.trim()" v-model:checked="onlyMatches">仅匹配行</NCheckbox>
      <NButton size="small" title="全屏查看发版日志" @click="fullscreen = true">
        <template #icon><NIcon><ExpandOutline /></NIcon></template>
      </NButton>
    </div>

    <!-- eslint-disable-next-line vue/no-v-html -->
    <pre class="log" v-html="renderedHtml" />

    <NModal
      v-model:show="fullscreen"
      preset="card"
      :title="`发版日志 [${siteName}]`"
      style="width: 96vw; max-width: 1600px"
    >
      <div class="fs-wrap">
        <div class="toolbar">
          <div class="source-tabs inline-tabs">
            <button type="button" :class="{ on: source === 'remote' }" @click="source = 'remote'">服务器自动发版日志</button>
            <button type="button" :class="{ on: source === 'events' }" @click="source = 'events'">Webhook 回调记录</button>
            <button type="button" :class="{ on: source === 'local' }" @click="source = 'local'">本机手动发版日志</button>
          </div>
          <NButton type="primary" size="small" :loading="loading" @click="refresh(false)">刷新</NButton>
          <NButton size="small" :type="live ? 'primary' : 'default'" @click="toggleLive">
            {{ live ? '停止实时' : '实时刷新' }}
          </NButton>
          <NInput
            v-model:value="search"
            size="small"
            clearable
            placeholder="搜索日志关键词…"
            style="width: 260px"
          >
            <template #prefix><NIcon><SearchOutline /></NIcon></template>
          </NInput>
          <span v-if="search.trim()" class="match-count">{{ matchStats.count }} 处（{{ matchStats.lines }} 行）</span>
          <NCheckbox v-if="search.trim()" v-model:checked="onlyMatches">仅看匹配行</NCheckbox>
          <div style="flex: 1" />
          <NButton size="small" @click="fullscreen = false">
            <template #icon><NIcon><ContractOutline /></NIcon></template>
            退出全屏
          </NButton>
        </div>
        <!-- eslint-disable-next-line vue/no-v-html -->
        <pre class="log fs-log" v-html="renderedHtml" />
      </div>
    </NModal>
  </div>
</template>

<style scoped>
.rlogs {
  display: flex;
  flex-direction: column;
  gap: 10px;
  font-size: 13px;
}
.source-tabs {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}
.source-tabs button {
  border: 1px solid var(--xb-border);
  background: transparent;
  color: var(--xb-text-secondary);
  padding: 4px 12px;
  border-radius: 6px;
  font-size: 12px;
  cursor: pointer;
}
.source-tabs button.on {
  border-color: transparent;
  background: var(--xb-primary);
  color: #fff;
  font-weight: 500;
}
.inline-tabs {
  margin-right: 4px;
}
.toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.match-count {
  font-size: 12px;
  color: var(--xb-primary);
  white-space: nowrap;
}
.log {
  margin: 0;
  height: 360px;
  overflow: auto;
  padding: 12px;
  background: #1e1e1e;
  color: #d4d4d4;
  border-radius: 6px;
  font-size: 12px;
  line-height: 1.5;
  white-space: pre-wrap;
  word-break: break-all;
}
.fs-wrap {
  display: flex;
  flex-direction: column;
  height: 78vh;
  gap: 10px;
}
.fs-log {
  flex: 1;
  height: auto;
}
.log :deep(.log-mark) {
  background: #facc15;
  color: #111;
  padding: 0 2px;
  border-radius: 2px;
}
</style>
