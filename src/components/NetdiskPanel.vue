<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from 'vue'
import { NButton, NCheckbox, NInput, useMessage } from 'naive-ui'
import { listenPanProgress, panCancel, panDownload, panList, pickFolder, type PanFile, type PanProgress } from '@/api'

const CRED_KEY = 'xb-pan-cred-v1'
const message = useMessage()

const link = ref('')
const passcode = ref('')
const draftCred = ref('')
const creds = reactive<Record<string, string>>({ quark: '', uc: '', aliyun: '', xunlei: '' })
const files = ref<PanFile[]>([])
const kind = ref('')
const shareId = ref('')
const passToken = ref('')
const parentId = ref('')
const crumbs = ref<{ id: string; name: string }[]>([])
const truncated = ref(false)
const listing = ref(false)
const saveDir = ref('')
const selected = ref<string[]>([])
const tasks = ref<PanProgress[]>([])
const activeJob = ref('')

let stopListen: (() => void) | null = null

const detected = computed(() => detectKind(link.value))
const currentKind = computed(() => kind.value || detected.value)
const credential = computed({
  get: () => (currentKind.value ? creds[currentKind.value] || '' : draftCred.value),
  set: (value: string) => {
    if (currentKind.value) creds[currentKind.value] = value
    else draftCred.value = value
  },
})

watch(currentKind, (next) => {
  if (next && draftCred.value && !creds[next]) {
    creds[next] = draftCred.value
    draftCred.value = ''
  }
})

const credHint = computed(() => {
  if (currentKind.value === 'quark' || currentKind.value === 'uc') {
    return '粘贴浏览器里该网盘的 Cookie，需要包含 __puus。只保存在这台电脑。'
  }
  if (currentKind.value === 'aliyun') {
    return '列目录不需要登录。下载时填写自己的 refresh_token。只保存在这台电脑。'
  }
  if (currentKind.value === 'xunlei') {
    return '第一行填网页版 pan token，第二行填验证码 token。不会自动识别验证码。迅雷分享会先转到自己的网盘再下载，完成后删除转存。'
  }
  return '先粘贴分享链接，再按网盘填写 Cookie 或令牌。'
})

const allChecked = computed(() => files.value.length > 0 && selected.value.length === files.value.length)

let panDisposed = false

onMounted(async () => {
  try {
    const saved = JSON.parse(localStorage.getItem(CRED_KEY) || '{}') as Record<string, string>
    for (const key of Object.keys(creds)) {
      if (typeof saved[key] === 'string') creds[key] = saved[key]
    }
  } catch {
    /* 本机没有保存过登录信息 */
  }
  if (panDisposed) return

  const fn = await listenPanProgress((event) => {
    if (panDisposed) return
    if (event.credential && currentKind.value === 'aliyun') {
      creds.aliyun = event.credential
      persistCreds()
    }
    if (!event.name) {
      if (event.status === 'done' || event.status === 'error' || event.status === 'cancelled') {
        activeJob.value = ''
        if (event.message) message.info(event.message)
      } else if (event.message) {
        message.warning(event.message)
      }
      return
    }
    const found = tasks.value.find((item) => item.jobId === event.jobId && item.name === event.name && item.status === 'running')
    if (found && event.status === 'running') {
      found.received = event.received
      found.total = event.total
      found.path = event.path
      found.message = event.message
      return
    }
    if (found) {
      Object.assign(found, event)
      return
    }
    tasks.value.unshift(event)
    tasks.value = tasks.value.slice(0, 40)
  })
  if (panDisposed) {
    fn()
    return
  }
  stopListen = fn
})

onUnmounted(() => {
  panDisposed = true
  stopListen?.()
  stopListen = null
})

watch(creds, persistCreds, { deep: true })

function persistCreds() {
  const payload: Record<string, string> = {}
  for (const key of Object.keys(creds)) payload[key] = creds[key]
  try {
    localStorage.setItem(CRED_KEY, JSON.stringify(payload))
  } catch {
    /* ignore quota errors */
  }
}

function detectKind(raw: string) {
  const text = raw.toLowerCase()
  if (text.includes('quark.cn')) return 'quark'
  if (text.includes('uc.cn')) return 'uc'
  if (text.includes('alipan.com') || text.includes('aliyundrive.com')) return 'aliyun'
  if (text.includes('xunlei.com')) return 'xunlei'
  return ''
}

function kindName(value: string) {
  if (value === 'quark') return '夸克'
  if (value === 'uc') return 'UC'
  if (value === 'aliyun') return '阿里云盘'
  if (value === 'xunlei') return '迅雷'
  return '未识别'
}

function formatSize(size: number) {
  if (!size) return '—'
  if (size < 1024) return `${size} B`
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`
  if (size < 1024 * 1024 * 1024) return `${(size / 1024 / 1024).toFixed(1)} MB`
  return `${(size / 1024 / 1024 / 1024).toFixed(2)} GB`
}

function percent(item: PanProgress) {
  if (!item.total) return item.status === 'done' ? 100 : 0
  return Math.min(100, Math.round((item.received / item.total) * 100))
}

async function loadList(parent = '', name = '') {
  if (!link.value.trim()) {
    message.warning('请粘贴分享链接')
    return false
  }
  listing.value = true
  try {
    const result = await panList({
      url: link.value.trim(),
      passcode: passcode.value.trim(),
      credential: credential.value.trim(),
      parentId: parent,
      passToken: passToken.value,
    })
    kind.value = result.kind
    shareId.value = result.shareId
    passToken.value = result.passToken
    parentId.value = result.parentId
    files.value = result.files
    truncated.value = result.truncated
    selected.value = []
    if (!parent) crumbs.value = [{ id: result.parentId, name: '全部文件' }]
    else crumbs.value = [...crumbs.value.filter((item) => item.id !== parent), { id: result.parentId, name: name || '文件夹' }]
    return true
  } catch (err) {
    message.error(err instanceof Error ? err.message : String(err))
    return false
  } finally {
    listing.value = false
  }
}

async function openCrumb(index: number) {
  const previous = crumbs.value.slice()
  const crumb = crumbs.value[index]
  crumbs.value = crumbs.value.slice(0, index)
  const ok = await loadList(index === 0 ? '' : crumb.id, crumb.name)
  if (!ok) crumbs.value = previous
}

function openRow(file: PanFile) {
  if (!file.isDir) return
  void loadList(file.id, file.name)
}

function toggle(id: string, checked: boolean) {
  selected.value = checked ? [...selected.value, id] : selected.value.filter((item) => item !== id)
}

function toggleAll(checked: boolean) {
  selected.value = checked ? files.value.map((file) => file.id) : []
}

async function chooseDir() {
  const dir = await pickFolder('选择保存目录')
  if (dir) saveDir.value = dir
}

async function startDownload() {
  const picked = files.value.filter((file) => selected.value.includes(file.id))
  if (!picked.length) {
    message.warning('请选择文件')
    return
  }
  if (!saveDir.value) {
    message.warning('请选择保存目录')
    return
  }
  try {
    activeJob.value = await panDownload({
      url: link.value.trim(),
      passcode: passcode.value.trim(),
      credential: credential.value.trim(),
      passToken: passToken.value,
      saveDir: saveDir.value,
      files: picked,
    })
  } catch (err) {
    message.error(err instanceof Error ? err.message : String(err))
  }
}

async function cancelJob() {
  if (!activeJob.value) return
  await panCancel(activeJob.value)
}
</script>

<template>
  <div class="netdisk">
    <header>
      <div>
        <h2>网盘资源</h2>
        <p>粘贴分享链接，解析后下载到本机。支持夸克、UC、阿里云盘和迅雷。</p>
      </div>
      <span v-if="currentKind" class="kind">{{ kindName(currentKind) }}</span>
    </header>

    <div class="form">
      <label class="field">
        分享链接
        <NInput
          v-model:value="link"
          type="textarea"
          :rows="3"
          placeholder="https://pan.quark.cn/s/… 也可以连同提取码一起粘贴"
        />
      </label>
      <label class="field code">
        提取码
        <NInput v-model:value="passcode" placeholder="链接里已有时可留空" />
      </label>
      <label class="field">
        登录信息
        <NInput
          v-model:value="credential"
          type="textarea"
          :rows="3"
          :placeholder="currentKind === 'xunlei' ? '第一行 pan token，第二行 captcha token' : 'Cookie 或 refresh_token'"
        />
      </label>
      <p class="hint">{{ credHint }}</p>
      <div class="actions">
        <NButton type="primary" :loading="listing" @click="loadList()">读取分享</NButton>
        <NButton @click="chooseDir">{{ saveDir ? '更换目录' : '保存目录' }}</NButton>
        <span class="dir">{{ saveDir || '还没有选择保存目录' }}</span>
      </div>
    </div>

    <div class="list">
      <div class="crumbs">
        <button v-for="(crumb, index) in crumbs" :key="crumb.id + index" type="button" @click="openCrumb(index)">
          {{ crumb.name }}
        </button>
        <span v-if="shareId">{{ shareId }}</span>
      </div>
      <div class="table">
        <div class="head">
          <NCheckbox :checked="allChecked" @update:checked="toggleAll" />
          <span>名称</span>
          <span>大小</span>
        </div>
        <p v-if="!files.length" class="empty">{{ listing ? '正在读取…' : '还没有文件' }}</p>
        <button
          v-for="file in files"
          :key="file.id"
          type="button"
          class="file"
          @dblclick="openRow(file)"
        >
          <NCheckbox :checked="selected.includes(file.id)" @update:checked="(value) => toggle(file.id, value)" @click.stop />
          <span class="name">{{ file.isDir ? '文件夹' : '文件' }} · {{ file.name }}</span>
          <span>{{ file.isDir ? '' : formatSize(file.size) }}</span>
        </button>
      </div>
      <p v-if="truncated" class="hint">目录很长，当前只列出前面一部分。进入文件夹后可以继续看。</p>
      <div class="actions">
        <NButton type="primary" :disabled="!selected.length || !!activeJob" @click="startDownload">
          下载所选{{ selected.length ? `（${selected.length}）` : '' }}
        </NButton>
        <NButton v-if="activeJob" @click="cancelJob">取消</NButton>
        <span class="hint">双击文件夹进入。选择文件夹会下载里面的文件。</span>
      </div>
    </div>

    <div v-if="tasks.length" class="tasks">
      <div v-for="task in tasks" :key="task.jobId + task.name + task.status" class="task">
        <div class="task-line">
          <strong>{{ task.name }}</strong>
          <span>{{ task.status === 'done' ? '完成' : task.status === 'error' ? '失败' : task.status === 'cancelled' ? '已取消' : `${percent(task)}%` }}</span>
        </div>
        <div class="bar"><i :style="{ width: `${percent(task)}%` }" /></div>
        <small>{{ task.message || task.path }}</small>
      </div>
    </div>
  </div>
</template>

<style scoped>
.netdisk { display: flex; flex-direction: column; gap: 16px; min-height: 0; height: 100%; padding: 18px 20px; overflow: auto; }
header { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; }
h2 { margin: 0; font-size: 18px; }
header p, .hint, .dir, .empty, small { color: var(--xb-text-secondary); font-size: 12px; }
header p { margin: 4px 0 0; }
.kind { border: 1px solid var(--xb-border); border-radius: 999px; padding: 2px 10px; font-size: 12px; }
.form, .list, .tasks { display: flex; flex-direction: column; gap: 10px; }
label { display: flex; flex-direction: column; gap: 6px; font-size: 12px; color: var(--xb-text-secondary); }
.field :deep(.n-input) { width: 100%; }
.field :deep(textarea.n-input__textarea-el) {
  height: 72px;
  min-height: 72px;
  max-height: 72px;
  resize: none;
  line-height: 20px;
}
.field.code { max-width: 280px; }
.field.code :deep(.n-input) { height: 34px; }
.actions { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
.dir { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 480px; }
.crumbs { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; font-size: 12px; }
.crumbs button { border: none; background: transparent; color: var(--xb-primary); cursor: pointer; padding: 0; }
.crumbs button:not(:last-of-type)::after { content: '/'; margin-left: 8px; color: var(--xb-text-secondary); }
.table { border: 1px solid var(--xb-border); border-radius: 8px; overflow: hidden; }
.head, .file { display: grid; grid-template-columns: 28px minmax(0, 1fr) 88px; gap: 8px; align-items: center; padding: 8px 12px; }
.head { background: var(--xb-surface); color: var(--xb-text-secondary); font-size: 12px; }
.file { width: 100%; border: none; border-top: 1px solid var(--xb-border); background: transparent; text-align: left; cursor: pointer; color: inherit; }
.name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.empty { padding: 28px 12px; margin: 0; }
.task { display: flex; flex-direction: column; gap: 4px; }
.task-line { display: flex; justify-content: space-between; gap: 12px; font-size: 13px; }
.bar { height: 4px; background: var(--xb-border); border-radius: 99px; overflow: hidden; }
.bar i { display: block; height: 100%; background: var(--xb-primary); }
small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
