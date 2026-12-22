<script setup lang="ts">
import { t } from '../locale'
import { computed, onMounted, ref } from 'vue'
import type { PublicDownloads, PublicVersion } from '../admin/types'

const catalog = ref<PublicDownloads | null>(null)
const loading = ref(true)

const fallback = computed<PublicVersion[]>(() => [
  {
    version: '1.0.0',
    createdAt: '2026-11-20',
    forceUpdate: false,
    notes: t([
      '首个正式桌面版，面向 macOS Apple 芯片。',
      '工作台：MySQL / MariaDB 连接、查询、表设计、结果网格、EXPLAIN、查询历史与导出',
      'Redis 键浏览、命令执行；SQLite 本地库可直接打开',
      'SSH / SFTP 终端与文件管理',
      'SQL / Redis / SSH AI 助手（自备 Key）',
    ].join('\n'), 'First desktop release for Apple silicon with MySQL, MariaDB, Redis, SQLite, SSH, SFTP and AI assistance.'),
    files: [],
  },
])
const versions = computed(() => (catalog.value?.versions?.length ? catalog.value.versions : fallback.value))

function noteLines(item: PublicVersion) {
  return (item.notes || '')
    .split(/\r?\n/)
    .map((line) => line.replace(/^\s*[-*•]\s*/, '').trim())
    .filter(Boolean)
}

function dateLabel(value: string | null) {
  if (!value) return ''
  return value.slice(0, 10)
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
    <h1>{{ t("更新日志", "Changelog") }}</h1>
    <p class="lead">{{ t("记录每个公开版本实际交付的能力。需要安装包请到「历史版本」下载。", "See what changed in each release. Installers are available under Releases.") }}</p>
    <p v-if="loading" class="hist-empty">{{ t("正在读取更新记录…", "Loading updates…") }}</p>
    <div v-else class="card-list">
      <article v-for="(item, idx) in versions" :key="item.version" class="card">
        <h2>
          {{ item.version.replace(/^v/i, '') }}
          <span v-if="dateLabel(item.createdAt)"> · {{ dateLabel(item.createdAt) }}</span>
          <span v-if="idx === 0" class="hist-latest">{{ t("最新", "Latest") }}</span>
        </h2>
        <ul v-if="noteLines(item).length">
          <li v-for="(line, i) in noteLines(item)" :key="i">{{ line }}</li>
        </ul>
        <p v-else>{{ t("该版本暂无文字说明。", "No release notes yet.") }}</p>
      </article>
    </div>
  </main>
</template>
