<script setup lang="ts">
import { computed, h, ref, type VNode } from 'vue'
import { AddOutline, CreateOutline, DesktopOutline, GitNetworkOutline, HardwareChipOutline, SearchOutline, TerminalOutline, TrashOutline } from '@vicons/ionicons5'
import {
  useDialog,
  useMessage,
  NButton,
  NDropdown,
  NForm,
  NFormItem,
  NIcon,
  NInput,
  NInputNumber,
  NModal,
  NPopconfirm,
  NSelect,
  NSpin,
  type DropdownOption,
} from 'naive-ui'
import { api } from '@/api'
import { menuIcon } from '@/components/icons/lucideIcons'
import SshConfigForm from '@/components/SshConfigForm.vue'
import { mergeSshExtras, sshConnectFields, sshTagIconStyle } from '@/utils/sshConfig'
import type { FtpProfile, SessionKind } from '@/stores/sessions'

const props = defineProps<{
  title: string
  profiles: FtpProfile[]
  activeProfileId: string | null
  connectedIds: string[]
  connectingId: string | null
}>()

const emit = defineEmits<{
  select: [profileId: string]
  connect: [profileId: string]
  disconnect: [profileId: string]
  save: [profile: FtpProfile]
  remove: [profileId: string]
}>()

const message = useMessage()
const dialog = useDialog()
const showModal = ref(false)
const showView = ref(false)
const viewProfile = ref<FtpProfile | null>(null)
const ctxMenu = ref({ show: false, x: 0, y: 0, profileId: '' })
const search = ref('')
const testing = ref(false)
const editingId = ref<string | null>(null)
const form = ref<FtpProfile>(blank('ssh'))
const sshExtras = ref(mergeSshExtras())
const serialPorts = ref<string[]>([])

const kindOptions: DropdownOption[] = [
  { label: 'SSH', key: 'ssh', icon: () => hIcon(TerminalOutline) },
  { label: 'SSH隧道', key: 'ssh-tunnel', icon: () => hIcon(GitNetworkOutline) },
  { label: 'RDP', key: 'rdp', icon: () => hIcon(DesktopOutline) },
  { label: 'Telnet', key: 'telnet', icon: () => hIcon(TerminalOutline) },
  { label: '串口', key: 'serial', icon: () => hIcon(HardwareChipOutline) },
]

function hIcon(icon: typeof TerminalOutline) {
  return h(NIcon, null, { default: () => h(icon) })
}

function blank(kind: SessionKind): FtpProfile {
  const port = kind === 'telnet' ? 23 : kind === 'rdp' ? 3389 : 22
  return {
    id: '',
    name: '',
    host: kind === 'serial' ? 'COM1' : '',
    port,
    username: kind === 'serial' || kind === 'telnet' ? '' : 'root',
    password: '',
    kind,
    baud: 115200,
    localPort: 13306,
    remoteHost: '127.0.0.1',
    remotePort: 3306,
  }
}

function openCreate(kind: SessionKind) {
  editingId.value = null
  form.value = blank(kind)
  sshExtras.value = mergeSshExtras()
  showModal.value = true
  if (kind === 'serial') void loadPorts()
}

function openEdit(profile: FtpProfile, e?: Event) {
  e?.stopPropagation()
  editingId.value = profile.id
  form.value = { ...blank(profile.kind || 'ssh'), ...profile }
  sshExtras.value = mergeSshExtras(profile)
  showModal.value = true
  if ((profile.kind || 'ssh') === 'serial') void loadPorts()
}

function openView(profile: FtpProfile) {
  viewProfile.value = profile
  showView.value = true
}

function editFromView() {
  const profile = viewProfile.value
  showView.value = false
  if (profile) openEdit(profile)
}

function connMenuOptions(profile: FtpProfile): DropdownOption[] {
  const connected = props.connectedIds.includes(profile.id)
  const connecting = props.connectingId === profile.id
  return [
    { label: '打开连接', key: 'open', icon: menuIcon('zap'), disabled: connected || connecting },
    { label: '关闭连接', key: 'close', icon: menuIcon('unplug'), disabled: !connected || connecting },
    { type: 'divider', key: 'd-1' },
    { label: '查看', key: 'view', icon: menuIcon('eye') },
    { label: '编辑', key: 'edit', icon: menuIcon('settings-2') },
    { type: 'divider', key: 'd-2' },
    { label: '复制连接名', key: 'copy-name', icon: menuIcon('clipboard') },
    { label: '复制地址', key: 'copy-host', icon: menuIcon('copy') },
    { type: 'divider', key: 'd-3' },
    { label: '删除连接', key: 'remove', icon: menuIcon('trash-2', '#d03050') },
  ]
}

const ctxMenuOptions = computed(() => {
  const profile = props.profiles.find((p) => p.id === ctxMenu.value.profileId)
  return profile ? connMenuOptions(profile) : []
})

function closeCtxMenu() {
  ctxMenu.value.show = false
}

function openConnContext(e: MouseEvent, profile: FtpProfile) {
  emit('select', profile.id)
  const x = Math.max(8, Math.min(e.clientX, window.innerWidth - 220))
  const y = Math.max(8, Math.min(e.clientY, window.innerHeight - 280))
  ctxMenu.value = { show: true, x, y, profileId: profile.id }
}

function asMenuNode(fn: unknown) {
  if (typeof fn !== 'function') return null
  return { render: () => (fn as () => VNode)() }
}

async function copyText(text: string, ok: string) {
  try {
    await navigator.clipboard.writeText(text)
    message.success(ok, { duration: 1200 })
  } catch {
    message.error('复制失败')
  }
}

function confirmRemove(profile: FtpProfile) {
  dialog.warning({
    title: '删除连接',
    content: `确定删除「${profile.name}」？此操作不可恢复。`,
    positiveText: '删除',
    negativeText: '取消',
    onPositiveClick: () => emit('remove', profile.id),
  })
}

function onCtxSelect(menuKey: string) {
  const profile = props.profiles.find((p) => p.id === ctxMenu.value.profileId)
  closeCtxMenu()
  if (!profile) return
  if (menuKey === 'open') emit('connect', profile.id)
  else if (menuKey === 'close') emit('disconnect', profile.id)
  else if (menuKey === 'view') openView(profile)
  else if (menuKey === 'edit') openEdit(profile)
  else if (menuKey === 'copy-name') void copyText(profile.name, '已复制连接名')
  else if (menuKey === 'copy-host') void copyText(hostLine(profile), '已复制地址')
  else if (menuKey === 'remove') confirmRemove(profile)
}

function pickCtxItem(opt: DropdownOption) {
  if (opt.disabled || opt.type === 'divider') return
  onCtxSelect(String(opt.key))
}

const kind = computed(() => form.value.kind || 'ssh')
const isSshKind = computed(() => kind.value === 'ssh' || kind.value === 'ssh-tunnel')
const kindTitle: Record<SessionKind, string> = {
  ssh: 'SSH',
  'ssh-tunnel': 'SSH隧道',
  rdp: 'RDP',
  telnet: 'Telnet',
  serial: '串口',
}
const modalTitle = computed(() => {
  if (isSshKind.value) return editingId.value ? 'SSH 配置编辑' : '新建 SSH'
  return `${editingId.value ? '编辑' : '新建'} ${kindTitle[kind.value]}`
})

function saveForm() {
  if (!form.value.name.trim()) {
    message.warning('请填写名称')
    return
  }
  if (!form.value.host.trim()) {
    message.warning(kind.value === 'serial' ? '请填写串口' : '请填写主机')
    return
  }
  const extras = isSshKind.value ? sshExtras.value : null
  const firstTunnel = extras?.tunnels?.find((t) => t.kind === 'local' && !t.disabled)
  emit('save', {
    ...form.value,
    ...(extras ?? {}),
    kind: kind.value,
    id: form.value.id || crypto.randomUUID(),
    localPort: firstTunnel?.bindPort || form.value.localPort,
    remoteHost: firstTunnel?.destHost || form.value.remoteHost,
    remotePort: firstTunnel?.destPort || form.value.remotePort,
  })
  showModal.value = false
}

async function loadPorts() {
  try {
    serialPorts.value = await api.listSerialPorts()
    if (serialPorts.value.length && !serialPorts.value.includes(form.value.host)) {
      form.value.host = serialPorts.value[0]
    }
  } catch {
    serialPorts.value = []
  }
}

async function testConnection() {
  if (!form.value.host.trim()) {
    message.warning(kind.value === 'serial' ? '请填写串口' : '请填写主机')
    return
  }
  testing.value = true
  try {
    if (kind.value === 'ssh' || kind.value === 'ssh-tunnel') {
      if (!form.value.username.trim()) {
        message.warning('请填写用户名')
        return
      }
      const msg = await api.ftpTestConnection(
        sshConnectFields({
          ...form.value,
          ...sshExtras.value,
          host: form.value.host.trim(),
          username: form.value.username.trim(),
        }),
      )
      message.success(msg)
    } else if (kind.value === 'serial') {
      const ports = await api.listSerialPorts()
      if (!ports.includes(form.value.host.trim())) {
        message.warning(`未发现串口 ${form.value.host}`)
      } else {
        message.success(`串口 ${form.value.host} 可用`)
      }
    } else if (kind.value === 'rdp') {
      message.success('保存后会用系统远程桌面打开')
    } else {
      message.success('保存后点击连接即可打开 Telnet')
    }
  } catch (e) {
    message.error(String(e))
  } finally {
    testing.value = false
  }
}

function hostLine(profile: FtpProfile) {
  const current = profile.kind || 'ssh'
  if (current === 'serial') return `${profile.host} · ${profile.baud || 115200}`
  if (current === 'ssh-tunnel') return `${profile.host}:${profile.port} → ${profile.remoteHost}:${profile.remotePort}`
  return `${profile.host}:${profile.port}`
}

function clickProfile(profile: FtpProfile) {
  emit('select', profile.id)
}

function dblClickProfile(profile: FtpProfile) {
  emit('select', profile.id)
  emit('connect', profile.id)
}

const visibleProfiles = computed(() => {
  const q = search.value.trim().toLowerCase()
  if (!q) return props.profiles
  return props.profiles.filter(
    (p) => p.name.toLowerCase().includes(q) || hostLine(p).toLowerCase().includes(q),
  )
})
</script>

<template>
  <div class="session-sidebar">
    <div class="sidebar-header">
      <NInput v-model:value="search" size="small" clearable placeholder="搜索连接" class="head-search">
        <template #prefix>
          <NIcon :size="14"><SearchOutline /></NIcon>
        </template>
      </NInput>
      <NDropdown trigger="click" :options="kindOptions" @select="(key) => openCreate(key as SessionKind)">
        <NButton secondary type="primary" size="small" title="新建连接">
          <template #icon><NIcon><AddOutline /></NIcon></template>
          新建
        </NButton>
      </NDropdown>
    </div>

    <div v-if="profiles.length" class="list-summary">
      <span>连接列表 · {{ visibleProfiles.length }}</span>
      <span>{{ new Set(connectedIds).size }} 已连接</span>
    </div>
    <div class="session-list">
      <div v-if="!profiles.length" class="conn-empty" @click="openCreate('ssh')">
        <span>点击新建添加远程连接</span>
      </div>
      <div v-else-if="!visibleProfiles.length" class="conn-empty">
        <span>没有匹配的连接</span>
      </div>
      <template v-else>
      <div
        v-for="p in visibleProfiles"
        :key="p.id"
        class="session-item"
        title="双击连接，右键管理"
        :class="{
          active: activeProfileId === p.id,
          connected: connectedIds.includes(p.id),
          connecting: connectingId === p.id,
        }"
        @click="clickProfile(p)"
        @dblclick.stop="dblClickProfile(p)"
        @contextmenu.prevent.stop="openConnContext($event, p)"
      >
        <div class="session-icon" :style="sshTagIconStyle(p.color)">
          <NIcon size="17">
            <HardwareChipOutline v-if="(p.kind || 'ssh') === 'serial'" />
            <GitNetworkOutline v-else-if="p.kind === 'ssh-tunnel'" />
            <DesktopOutline v-else-if="p.kind === 'rdp'" />
            <TerminalOutline v-else />
          </NIcon>
        </div>
        <span class="conn-dot" :class="{ on: connectedIds.includes(p.id), connecting: connectingId === p.id }" />
        <div class="session-info">
          <span class="session-name" :title="p.name">{{ p.name }}</span>
          <span class="session-host" :title="hostLine(p)">{{ (p.kind || 'ssh').toUpperCase() }} · {{ hostLine(p) }}</span>
        </div>
        <NSpin v-if="connectingId === p.id" :size="14" class="conn-spin" />
        <div v-else class="session-actions" @click.stop>
          <NButton quaternary circle size="tiny" @click="openEdit(p, $event)">
            <template #icon><NIcon><CreateOutline /></NIcon></template>
          </NButton>
          <NPopconfirm @positive-click="emit('remove', p.id)">
            <template #trigger>
              <NButton quaternary circle size="tiny">
                <template #icon><NIcon><TrashOutline /></NIcon></template>
              </NButton>
            </template>
            {{ '\u786E\u5B9A\u5220\u9664\uFF1F' }}
          </NPopconfirm>
        </div>
      </div>
      </template>
    </div>

    <NModal
      v-model:show="showModal"
      preset="card"
      :title="modalTitle"
      :style="{ width: isSshKind ? '840px' : '460px', maxWidth: 'calc(100vw - 48px)' }"
    >
      <SshConfigForm
        v-if="isSshKind"
        v-model:extras="sshExtras"
        v-model:name="form.name"
        v-model:host="form.host"
        v-model:port="form.port"
        v-model:username="form.username"
        v-model:password="form.password"
      />
      <NForm v-else label-placement="left" label-width="88">
        <NFormItem label="名称">
          <NInput v-model:value="form.name" placeholder="生产服务器" />
        </NFormItem>
        <template v-if="kind === 'serial'">
          <NFormItem label="串口">
            <NSelect
              v-if="serialPorts.length"
              v-model:value="form.host"
              :options="serialPorts.map((name) => ({ label: name, value: name }))"
            />
            <NInput v-else v-model:value="form.host" placeholder="COM1" />
          </NFormItem>
          <NFormItem label="波特率">
            <NInputNumber v-model:value="form.baud" :min="300" :max="921600" style="width: 100%" />
          </NFormItem>
        </template>
        <template v-else>
          <NFormItem label="主机">
            <NInput v-model:value="form.host" placeholder="192.168.1.1" />
          </NFormItem>
          <NFormItem label="端口">
            <NInputNumber v-model:value="form.port" :min="1" :max="65535" style="width: 100%" />
          </NFormItem>
          <NFormItem v-if="kind !== 'telnet'" label="用户名">
            <NInput v-model:value="form.username" placeholder="root" />
          </NFormItem>
          <NFormItem label="密码">
            <NInput v-model:value="form.password" type="password" show-password-on="click" />
          </NFormItem>
        </template>
      </NForm>
      <template #footer>
        <NButton :loading="testing" :disabled="testing" @click="testConnection">{{ '\u6D4B\u8BD5\u8FDE\u63A5' }}</NButton>
        <NButton :disabled="testing" @click="showModal = false">{{ '\u53D6\u6D88' }}</NButton>
        <NButton type="primary" :disabled="testing" @click="saveForm">{{ '\u4FDD\u5B58' }}</NButton>
      </template>
    </NModal>

    <NModal v-model:show="showView" preset="card" title="连接信息" style="width: 420px">
      <div v-if="viewProfile" class="view-grid">
        <div><span>名称</span>{{ viewProfile.name }}</div>
        <div><span>类型</span>{{ kindTitle[viewProfile.kind || 'ssh'] }}</div>
        <div><span>地址</span>{{ hostLine(viewProfile) }}</div>
        <div v-if="(viewProfile.kind || 'ssh') !== 'serial' && (viewProfile.kind || 'ssh') !== 'telnet'">
          <span>用户</span>{{ viewProfile.username || '—' }}
        </div>
        <div>
          <span>状态</span>
          {{ connectedIds.includes(viewProfile.id) ? '已连接' : connectingId === viewProfile.id ? '连接中' : '未连接' }}
        </div>
      </div>
      <template #footer>
        <NButton @click="showView = false">关闭</NButton>
        <NButton type="primary" @click="editFromView">编辑</NButton>
      </template>
    </NModal>

    <Teleport to="body">
      <div v-if="ctxMenu.show" class="xb-ctx-layer" @mousedown.self="closeCtxMenu" @contextmenu.self.prevent="closeCtxMenu">
        <div class="xb-ctx-menu" :style="{ left: `${ctxMenu.x}px`, top: `${ctxMenu.y}px` }" @mousedown.stop @contextmenu.prevent>
          <template v-for="(opt, index) in ctxMenuOptions" :key="String(opt.key ?? index)">
            <div v-if="opt.type === 'divider'" class="xb-ctx-sep" />
            <div
              v-else
              class="xb-ctx-item"
              :class="{ disabled: opt.disabled, danger: opt.key === 'remove' }"
              @click="pickCtxItem(opt)"
            >
              <component :is="asMenuNode(opt.icon)" v-if="typeof opt.icon === 'function'" />
              <span>{{ opt.label }}</span>
            </div>
          </template>
        </div>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
.session-sidebar {
  height: 100%;
  display: flex;
  flex-direction: column;
  border-right: 1px solid var(--xb-border, rgba(0, 0, 0, 0.08));
  background: var(--xb-surface);
  overflow: hidden;
}

.sidebar-header {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 10px 10px 8px;
  border-bottom: 1px solid var(--n-border-color, rgba(0, 0, 0, 0.06));
  flex-shrink: 0;
}

.head-search {
  flex: 1 1 0;
  min-width: 0;
}

.list-summary {
  display: flex;
  justify-content: space-between;
  padding: 12px 14px 2px;
  font-size: 11px;
  color: var(--xb-text-secondary);
}
.session-list {
  overscroll-behavior: none;
  flex: 1 1 0;
  overflow-y: auto;
  padding: 8px;
  background: var(--xb-surface);
  min-height: 0;
}

.session-item {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 54px;
  position: relative;
  box-sizing: border-box;
  padding: 0 10px;
  border-radius: 8px;
  cursor: pointer;
  margin-bottom: 4px;
  border: 1px solid transparent;
  min-width: 0;
  transition: background 0.15s;
}

.session-item:hover {
  background: var(--xb-surface-inset);
}

.session-item.active {
  background: var(--xb-primary-soft);
  border-color: var(--xb-primary-border);
}

.session-item.connecting {
  opacity: 0.85;
}

.session-icon {
  flex-shrink: 0;
  margin-right: 4px;
  width: 30px;
  height: 30px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 6px;
  background: var(--xb-surface-inset, #f3f4f6);
  color: var(--xb-text-muted, #4b5563);
}

.conn-dot {
  position: absolute;
  top: 35px;
  left: 35px;
  outline: 2px solid var(--xb-surface);
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #d1d5db;
  flex-shrink: 0;
}

.conn-dot.on {
  background: #10b981;
  box-shadow: 0 0 0 2px rgba(16, 185, 129, 0.3);
}

.conn-dot.connecting {
  background: #f59e0b;
  animation: pulse 1s ease-in-out infinite;
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.4; }
}

.session-info {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.session-name {
  flex: 0 1 auto;
  min-width: 0;
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.session-host {
  font-family: ui-monospace, monospace;
  min-width: 0;
  font-size: 11px;
  color: var(--xb-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.session-actions {
  display: none;
  gap: 2px;
}

.session-item:hover .session-actions {
  display: flex;
}

.conn-empty {
  padding: 16px 12px;
  text-align: center;
  font-size: 12px;
  color: var(--xb-text-muted);
  cursor: pointer;
  border-radius: var(--xb-radius-sm);
  border: 1px dashed var(--xb-border);
  background: var(--xb-surface-inset);
  margin-top: 24px;
}

.conn-empty:hover {
  color: var(--xb-primary);
  border-color: var(--xb-primary-border);
  background: var(--xb-primary-soft);
}

.view-grid {
  display: flex;
  flex-direction: column;
  gap: 10px;
  font-size: 13px;
  color: var(--xb-text);
}

.view-grid span {
  display: inline-block;
  width: 56px;
  color: var(--xb-text-muted);
}
</style>
