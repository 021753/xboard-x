<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { NButton, NIcon, NModal, NRadioButton, NRadioGroup, NSelect, useMessage } from 'naive-ui'
import { DownloadOutline, RefreshOutline } from '@vicons/ionicons5'
import { ftpExec } from '@/api'
import {
  installRemoteJdkCommand,
  listRemoteJdksCommand,
  parseRemoteJdks,
  type JdkMajorVersion,
  type RemoteJdkItem,
} from '@/utils/remoteJdk'

const props = defineProps<{
  modelValue: string
  sessionId: string
}>()

const emit = defineEmits<{
  'update:modelValue': [value: string]
}>()

const message = useMessage()
const loading = ref(false)
const loaded = ref(false)
const jdks = ref<RemoteJdkItem[]>([])
const showInstall = ref(false)
const installVersion = ref<JdkMajorVersion>('17')
const installing = ref(false)
const installLog = ref('')

const options = computed(() => {
  const list = jdks.value.map((item) => ({ label: item.label, value: item.path }))
  const cur = (props.modelValue || '').trim()
  if (cur && !list.some((o) => o.value === cur)) {
    list.push({ label: cur, value: cur })
  }
  return list
})

async function refresh(autoPick = false) {
  if (!props.sessionId) return
  loading.value = true
  try {
    const out = await ftpExec(props.sessionId, listRemoteJdksCommand(), 20)
    const found = parseRemoteJdks(out)
    jdks.value = found
    loaded.value = true
    if (found.length) {
      const cur = (props.modelValue || '').trim()
      const existsInServer = found.some((j) => j.path === cur)
      if (!cur || autoPick || !existsInServer) {
        // 如果当前值在服务器不存在，优先自动切到服务器实际检测到的第一个环境变量 JDK
        emit('update:modelValue', found[0].path)
      }
    }
  } catch (e) {
    message.error(`读取服务器 JDK 失败：${e}`)
  } finally {
    loading.value = false
  }
}

async function doInstall() {
  if (!props.sessionId || installing.value) return
  installing.value = true
  installLog.value = `正在服务器安装 OpenJDK ${installVersion.value}，请稍候（可能需要 1~3 分钟）…`
  try {
    const out = await ftpExec(props.sessionId, installRemoteJdkCommand(installVersion.value), 300)
    installLog.value = out.trim()
    if (out.includes('XB_JDK_INSTALL_OK')) {
      message.success(`OpenJDK ${installVersion.value} 安装成功`)
      await refresh(true)
      const matched = jdks.value.find((j) => j.version.startsWith(installVersion.value) || j.path.includes(`jdk-${installVersion.value}`))
      if (matched) emit('update:modelValue', matched.path)
      showInstall.value = false
    } else {
      message.error('JDK 安装未完成，请查看下方输出日志')
    }
  } catch (e) {
    installLog.value = `${installLog.value}\n[错误] ${e}`
    message.error(`安装失败：${e}`)
  } finally {
    installing.value = false
  }
}

watch(
  () => props.sessionId,
  (sid) => {
    if (sid) void refresh(false)
  },
)

onMounted(() => {
  if (props.sessionId) void refresh(false)
})
</script>

<template>
  <div class="jdk-field">
    <div class="jdk-row">
      <NSelect
        :value="modelValue"
        :options="options"
        :loading="loading"
        tag
        filterable
        :placeholder="loaded && !jdks.length ? '未检测到 JDK，请点击右侧安装' : '正在从服务器环境变量加载 JDK…'"
        style="flex: 1"
        @update:value="(v) => emit('update:modelValue', String(v || ''))"
      />
      <NButton size="small" :loading="loading" title="从服务器环境变量刷新 JDK 列表" @click="refresh(false)">
        <template #icon><NIcon><RefreshOutline /></NIcon></template>
      </NButton>
      <NButton
        size="small"
        :type="loaded && !jdks.length ? 'primary' : 'default'"
        title="在当前服务器安装 JDK"
        @click="showInstall = true"
      >
        <template #icon><NIcon><DownloadOutline /></NIcon></template>
        {{ loaded && !jdks.length ? '安装 JDK' : '安装' }}
      </NButton>
    </div>
    <p v-if="loaded && !jdks.length" class="jdk-warn">
      当前服务器环境变量与常用目录中未检测到 JDK，点击右侧「安装 JDK」可一键安装。
    </p>

    <NModal v-model:show="showInstall" preset="card" title="在服务器安装 JDK" style="width: 560px">
      <div class="install-body">
        <p class="install-desc">选择要安装的 OpenJDK 版本，将自动通过服务器包管理器（或 Temurin）安装并写入环境变量：</p>
        <NRadioGroup v-model:value="installVersion">
          <NRadioButton value="8">JDK 8 (LTS)</NRadioButton>
          <NRadioButton value="11">JDK 11 (LTS)</NRadioButton>
          <NRadioButton value="17">JDK 17 (推荐)</NRadioButton>
          <NRadioButton value="21">JDK 21 (LTS)</NRadioButton>
        </NRadioGroup>
        <pre v-if="installLog" class="install-log">{{ installLog }}</pre>
      </div>
      <template #footer>
        <div class="install-footer">
          <NButton :disabled="installing" @click="showInstall = false">取消</NButton>
          <NButton type="primary" :loading="installing" @click="doInstall">
            {{ installing ? '安装中…' : `安装 JDK ${installVersion}` }}
          </NButton>
        </div>
      </template>
    </NModal>
  </div>
</template>

<style scoped>
.jdk-field {
  width: 100%;
}
.jdk-row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.jdk-warn {
  margin: 6px 0 0;
  font-size: 12px;
  color: #d97706;
}
.install-body {
  display: flex;
  flex-direction: column;
  gap: 12px;
  font-size: 13px;
}
.install-desc {
  margin: 0;
  color: var(--xb-text-secondary);
}
.install-log {
  margin: 0;
  max-height: 240px;
  overflow: auto;
  padding: 10px 12px;
  border-radius: 6px;
  background: #1e1e1e;
  color: #d4d4d4;
  font-size: 12px;
  line-height: 1.45;
  white-space: pre-wrap;
  word-break: break-all;
}
.install-footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
