<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { NButton, NModal, NProgress } from 'naive-ui'
import { useAppUpdateStore } from '@/stores/appUpdate'

const store = useAppUpdateStore()
const isForce = computed(() => Boolean(store.latest?.force_update))
const locked = computed(() => store.busy || isForce.value)

function formatBytes(value: number) {
  if (!value) return '0 B'
  if (value < 1024) return `${value} B`
  if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} KB`
  return `${(value / (1024 * 1024)).toFixed(1)} MB`
}

onMounted(() => {
  window.setTimeout(() => {
    void store.check({ silent: true })
  }, 2800)
})
</script>

<template>
  <NModal
    v-model:show="store.show"
    :mask-closable="!locked"
    :close-on-esc="!locked"
    :closable="!locked"
    @update:show="(v) => { if (!v && !locked) store.later() }"
    :auto-focus="false"
    :z-index="4800"
  >
    <div class="upd-card" v-if="store.latest">
      <p class="upd-kicker">{{ store.latest.force_update ? '强制更新' : '发现新版本' }}</p>
      <h2>Xboard v{{ store.latest.version }}</h2>
      <p class="upd-now">
        当前版本 v{{ store.current }}
        <template v-if="store.latest.force_update">，请更新后再继续使用。</template>
        <template v-else>，可在应用内直接下载安装。</template>
      </p>

      <div class="upd-log">
        <div class="upd-log-title">更新日志</div>
        <ul v-if="store.notes.length">
          <li v-for="(line, idx) in store.notes" :key="idx">{{ line }}</li>
        </ul>
        <p v-else class="upd-empty">后台已发布安装包，暂无详细说明。</p>
      </div>

      <div v-if="store.busy || store.progress" class="upd-progress">
        <div class="upd-progress-row">
          <span>{{ store.progress?.message || '准备下载…' }}</span>
          <span v-if="store.progress?.total">
            {{ formatBytes(store.progress.received) }} / {{ formatBytes(store.progress.total) }}
          </span>
        </div>
        <NProgress
          :percentage="store.progress?.percent ?? 0"
          :status="store.error ? 'error' : store.progress?.stage === 'done' ? 'success' : 'default'"
          :processing="store.busy && !store.error"
          :indicator-placement="'inside'"
          :height="16"
          :border-radius="8"
        />
      </div>
      <p v-if="store.error" class="upd-error">{{ store.error }}</p>

      <div class="upd-actions">
        <NButton
          v-if="store.busy"
          :disabled="store.progress?.stage === 'install'"
          @click="store.cancel()"
        >
          取消下载
        </NButton>
        <NButton v-else-if="!isForce" @click="store.later()">
          暂不更新
        </NButton>
        <NButton
          v-if="!store.busy && (isForce || store.error)"
          quaternary
          @click="store.openDownloadPage()"
        >
          浏览器下载
        </NButton>
        <NButton type="primary" :loading="store.busy" :disabled="store.busy" @click="store.startUpdate()">
          {{ store.busy ? '正在更新' : store.error ? '重试下载' : '立即更新' }}
        </NButton>
      </div>
    </div>
  </NModal>
</template>

<style scoped>
.upd-card {
  width: min(440px, calc(100vw - 48px));
  padding: 28px 26px 22px;
  border-radius: 16px;
  background: var(--xb-card, #fff);
  color: var(--xb-text, #111);
}

.upd-kicker {
  margin: 0 0 8px;
  font-size: 12px;
  font-weight: 700;
  letter-spacing: 0.08em;
  color: var(--xb-primary);
}

.upd-card h2 {
  margin: 0 0 8px;
  font-size: 22px;
  letter-spacing: -0.03em;
}

.upd-now {
  margin: 0;
  color: var(--xb-muted, #5b6170);
  line-height: 1.6;
  font-size: 13px;
}

.upd-log {
  margin-top: 14px;
  padding: 12px 14px;
  border-radius: 10px;
  background: var(--xb-bg-soft, rgba(127, 127, 127, 0.08));
  max-height: 180px;
  overflow: auto;
}

.upd-log-title {
  font-size: 12px;
  font-weight: 600;
  margin-bottom: 8px;
  color: var(--xb-text-muted, #8b91a0);
}

.upd-log ul {
  margin: 0;
  padding-left: 18px;
  font-size: 13px;
  line-height: 1.65;
}

.upd-empty {
  margin: 0;
  font-size: 13px;
  color: var(--xb-muted, #5b6170);
}

.upd-progress {
  margin-top: 16px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.upd-progress-row {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  font-size: 12px;
  color: var(--xb-text-muted, #8b91a0);
}

.upd-error {
  margin: 10px 0 0;
  font-size: 12px;
  color: #d03050;
}

.upd-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 22px;
}
</style>
