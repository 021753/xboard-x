<script setup lang="ts">
import { t } from '../locale'
import { computed, onMounted, ref } from 'vue'
import type { AdminRelease, PublicDownloads, PublicVersion } from '../admin/types'
import { formatTime } from '../admin/types'

const catalog = ref<PublicDownloads | null>(null)
const loading = ref(true)

const versions = computed(() => (catalog.value?.versions || [])
  .map(item => ({ ...item, files: item.files.filter(file => file.platform !== 'linux' && file.channel !== 'portable') }))
  .filter(item => item.files.length))

function platformLabel(platform: string) {
  if (platform === 'windows') return 'Windows'
  if (platform === 'mac') return 'Mac'
  return platform
}

function channelLabel(file: AdminRelease) {
  const map: Record<string, string> = {
    installer: t('安装版', 'Installer'),
    apple: t('Apple 芯片', 'Apple silicon'),
    intel: t('Intel 芯片', 'Intel'),
  }
  return map[file.channel] || file.channel
}

function fileLabel(file: AdminRelease) {
  return `${platformLabel(file.platform)} ${channelLabel(file)}`
}

function noteLines(item: PublicVersion) {
  return (item.notes || '')
    .split(/\r?\n/)
    .map((line) => line.replace(/^\s*[-*•]\s*/, '').trim())
    .filter(Boolean)
}

function sortedFiles(files: AdminRelease[]) {
  const order = ['windows', 'mac']
  const channelOrder = ['installer', 'apple', 'intel']
  return [...files].sort((a, b) => {
    const pa = order.indexOf(a.platform)
    const pb = order.indexOf(b.platform)
    if (pa !== pb) return (pa < 0 ? 99 : pa) - (pb < 0 ? 99 : pb)
    const ca = channelOrder.indexOf(a.channel)
    const cb = channelOrder.indexOf(b.channel)
    return (ca < 0 ? 99 : ca) - (cb < 0 ? 99 : cb)
  })
}

onMounted(() => {
  void fetch('/api/releases')
    .then((res) => (res.ok ? res.json() : null))
    .then((data: PublicDownloads | null) => {
      if (data) catalog.value = data
    })
    .catch(() => undefined)
    .finally(() => {
      loading.value = false
    })
})
</script>

<template>
  <main class="subpage wrap">
    <h1>{{ t("历史版本", "Releases") }}</h1>
    <p class="lead">{{ t("所有已发布的客户端安装包，最新版本排在最前面。首页下载区始终提供当前最新包。", "Browse desktop installers, newest first. The home page offers the latest release.") }}</p>

    <p v-if="loading" class="hist-empty">{{ t("正在读取版本列表…", "Loading releases…") }}</p>
    <p v-else-if="!versions.length" class="hist-empty">{{ t("暂无已发布版本。", "No releases yet.") }}</p>

    <div v-else class="card-list hist-list">
      <article v-for="(item, idx) in versions" :key="item.version" class="card hist-card">
        <div class="hist-head">
          <h2>
            v{{ item.version.replace(/^v/i, '') }}
            <span v-if="idx === 0" class="hist-latest">{{ t("最新", "Latest") }}</span>
            <span v-if="item.forceUpdate" class="hist-force">{{ t("强制更新", "Required update") }}</span>
          </h2>
          <time v-if="item.createdAt">{{ formatTime(item.createdAt) }}</time>
        </div>
        <ul v-if="noteLines(item).length" class="hist-notes">
          <li v-for="(line, i) in noteLines(item)" :key="i">{{ line }}</li>
        </ul>
        <p v-else class="hist-muted">{{ t("暂无更新说明。", "No release notes yet.") }}</p>
        <div class="hist-files">
          <a v-for="file in sortedFiles(item.files)" :key="file.id" class="hist-file" :href="file.url">
            <strong>{{ fileLabel(file) }}</strong>
            <span>{{ file.sizeLabel }}</span>
          </a>
        </div>
      </article>
    </div>
  </main>
</template>
