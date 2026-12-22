<script setup lang="ts">
import { computed, ref } from 'vue'
import {
  NButton,
  NCheckbox,
  NDataTable,
  NFormItem,
  NInput,
  NInputNumber,
  NModal,
  NSelect,
  NTabs,
  NTabPane,
  type DataTableColumns,
} from 'naive-ui'
import { api } from '@/api'
import {
  SSH_AUTH_OPTIONS,
  SSH_COLORS,
  SSH_TUNNEL_KINDS,
  emptySshEnv,
  emptySshTunnel,
  type SshAuthMode,
  type SshExtras,
  type SshTunnel,
  type SshTunnelKind,
} from '@/utils/sshConfig'

const extras = defineModel<SshExtras>('extras', { required: true })
const name = defineModel<string>('name', { required: true })
const host = defineModel<string>('host', { required: true })
const port = defineModel<number>('port', { required: true })
const username = defineModel<string>('username', { required: true })
const password = defineModel<string>('password', { required: true })

const tab = ref<'base' | 'tunnel' | 'proxy' | 'env' | 'advanced'>('base')
const tunnelEdit = ref<SshTunnel | null>(null)
const pickingKey = ref(false)

const tunnels = computed(() => extras.value.tunnels || [])
const envVars = computed(() => extras.value.envVars || [])

function setAuth(mode: SshAuthMode) {
  extras.value = { ...extras.value, authMode: mode }
}

function setColor(color: string) {
  extras.value = { ...extras.value, color: extras.value.color === color ? '' : color }
}

function patchAdvanced<K extends keyof NonNullable<SshExtras['advanced']>>(
  key: K,
  value: NonNullable<SshExtras['advanced']>[K],
) {
  extras.value = {
    ...extras.value,
    advanced: { ...(extras.value.advanced as NonNullable<SshExtras['advanced']>), [key]: value },
  }
}

function patchProxy<K extends keyof NonNullable<SshExtras['proxy']>>(key: K, value: NonNullable<SshExtras['proxy']>[K]) {
  extras.value = {
    ...extras.value,
    proxy: { ...(extras.value.proxy as NonNullable<SshExtras['proxy']>), [key]: value },
  }
}

async function pickKey() {
  pickingKey.value = true
  try {
    const path = await api.pickFile({
      title: '选择私钥',
      filter_name: '私钥',
      extensions: ['pem', 'key', 'ppk', 'id_rsa', 'id_ed25519'],
    })
    if (path) extras.value = { ...extras.value, privateKeyPath: path }
  } finally {
    pickingKey.value = false
  }
}

function addTunnel() {
  tunnelEdit.value = emptySshTunnel()
}

function editTunnel(row: SshTunnel) {
  tunnelEdit.value = { ...row }
}

function saveTunnel() {
  const row = tunnelEdit.value
  if (!row) return
  const list = tunnels.value.filter((item) => item.id !== row.id)
  extras.value = { ...extras.value, tunnels: [...list, row] }
  tunnelEdit.value = null
}

function onTunnelMenu(key: string) {
  if (key === 'add') addTunnel()
}

const tunnelColumns: DataTableColumns<SshTunnel> = [
  { title: '名称', key: 'name', ellipsis: { tooltip: true } },
  {
    title: '类型',
    key: 'kind',
    width: 110,
    render: (row) => SSH_TUNNEL_KINDS.find((item) => item.id === row.kind)?.label || row.kind,
  },
  { title: '绑定 IP', key: 'bindHost', width: 110 },
  { title: '绑定端口', key: 'bindPort', width: 90 },
  { title: '目标 IP', key: 'destHost', width: 110 },
  { title: '目标端口', key: 'destPort', width: 90 },
]

function addEnv() {
  extras.value = { ...extras.value, envVars: [...envVars.value, emptySshEnv()] }
}

function removeEnv(id: string) {
  extras.value = { ...extras.value, envVars: envVars.value.filter((item) => item.id !== id) }
}

function patchEnv(id: string, key: 'name' | 'value', value: string) {
  extras.value = {
    ...extras.value,
    envVars: envVars.value.map((item) => (item.id === id ? { ...item, [key]: value } : item)),
  }
}
</script>

<template>
  <div class="ssh-form">
    <NTabs v-model:value="tab" type="segment" size="small" justify-content="center" class="ssh-tabs">
      <NTabPane name="base" tab="标准">
        <div class="grid2">
          <div>
            <div class="field-label">颜色标签</div>
            <div class="colors">
              <button
                v-for="c in SSH_COLORS"
                :key="c"
                type="button"
                class="dot"
                :class="{ on: extras.color === c }"
                :style="{ background: c, color: c }"
                @click="setColor(c)"
              />
              <button type="button" class="dot none" title="清除" @click="setColor('')">×</button>
            </div>
          </div>
          <NFormItem label="备注" label-placement="top">
            <NInput v-model:value="extras.note" placeholder="可选" />
          </NFormItem>
        </div>
        <div class="grid2">
          <NFormItem label="名称" label-placement="top" required>
            <NInput v-model:value="name" />
          </NFormItem>
          <NFormItem label="Host" label-placement="top" required>
            <NInput v-model:value="host" placeholder="192.168.1.1" />
          </NFormItem>
          <NFormItem label="User" label-placement="top">
            <NInput v-model:value="username" placeholder="root" />
          </NFormItem>
          <NFormItem label="端口" label-placement="top">
            <NInputNumber v-model:value="port" :min="1" :max="65535" style="width: 100%" />
          </NFormItem>
        </div>
        <div class="auth-row">
          <button
            v-for="opt in SSH_AUTH_OPTIONS"
            :key="opt.id"
            type="button"
            class="chip"
            :class="{ on: extras.authMode === opt.id }"
            @click="setAuth(opt.id)"
          >
            {{ opt.label }}
          </button>
        </div>
        <NFormItem v-if="extras.authMode === 'password' || !extras.authMode" label="密码" label-placement="top">
          <NInput v-model:value="password" type="password" show-password-on="click" placeholder="请输入" />
        </NFormItem>
        <template v-else-if="extras.authMode === 'key'">
          <NFormItem label="私钥" label-placement="top">
            <div class="host-row">
              <NInput v-model:value="extras.privateKeyPath" placeholder="选择或填写私钥路径" />
              <NButton size="small" :loading="pickingKey" @click="pickKey">浏览</NButton>
            </div>
          </NFormItem>
          <NFormItem label="私钥口令" label-placement="top">
            <NInput v-model:value="extras.privateKeyPass" type="password" show-password-on="click" placeholder="可选" />
          </NFormItem>
        </template>
        <p v-else class="hint">此连接沿用旧版认证方式。如需更改，请选择密码或私钥。</p>
      </NTabPane>

      <NTabPane name="tunnel" tab="隧道">
          <div class="table-wrap" @contextmenu.prevent="onTunnelMenu('add')">
            <NDataTable
              size="small"
              :columns="tunnelColumns"
              :data="tunnels"
              :bordered="false"
              :single-line="false"
              :row-props="(row) => ({
                onDblclick: () => editTunnel(row),
                onContextmenu: (e: MouseEvent) => {
                  e.preventDefault()
                },
              })"
            />
            <div v-if="!tunnels.length" class="empty" @contextmenu.prevent="addTunnel">
              <div class="cloud">☁</div>
              <span>鼠标右键添加隧道</span>
              <NButton size="tiny" tertiary @click="addTunnel">添加隧道</NButton>
            </div>
          </div>
        <div v-if="tunnels.length" class="table-actions">
          <NButton size="tiny" @click="addTunnel">添加</NButton>
          <NButton
            v-for="row in tunnels"
            :key="row.id"
            size="tiny"
            quaternary
            @click="editTunnel(row)"
          >
            编辑 {{ row.name || row.bindPort }}
          </NButton>
        </div>
      </NTabPane>

      <NTabPane name="proxy" tab="代理">
        <div class="grid2">
          <NFormItem label="代理方式" label-placement="top">
            <NSelect
              :value="extras.proxy?.mode || 'off'"
              :options="[
                { label: '关闭', value: 'off' },
                { label: 'SOCKS5', value: 'socks5' },
                { label: 'HTTP', value: 'http' },
              ]"
              @update:value="(v) => patchProxy('mode', v)"
            />
          </NFormItem>
          <NFormItem label="连接超时(秒)" label-placement="top">
            <NInputNumber
              :value="extras.proxy?.timeoutSec ?? 5"
              :min="1"
              :max="120"
              style="width: 100%"
              @update:value="(v) => patchProxy('timeoutSec', Number(v) || 5)"
            />
          </NFormItem>
          <NFormItem label="Host" label-placement="top">
            <NInput :value="extras.proxy?.host" :disabled="extras.proxy?.mode === 'off'" @update:value="(v) => patchProxy('host', v)" />
          </NFormItem>
          <NFormItem label="端口" label-placement="top">
            <NInputNumber
              :value="extras.proxy?.port"
              :min="1"
              :max="65535"
              :disabled="extras.proxy?.mode === 'off'"
              style="width: 100%"
              @update:value="(v) => patchProxy('port', Number(v) || 0)"
            />
          </NFormItem>
          <NFormItem label="账号" label-placement="top">
            <NInput :value="extras.proxy?.username" :disabled="extras.proxy?.mode === 'off'" @update:value="(v) => patchProxy('username', v)" />
          </NFormItem>
          <NFormItem label="密码" label-placement="top">
            <NInput
              :value="extras.proxy?.password"
              type="password"
              show-password-on="click"
              :disabled="extras.proxy?.mode === 'off'"
              @update:value="(v) => patchProxy('password', v)"
            />
          </NFormItem>
        </div>
      </NTabPane>

      <NTabPane name="env" tab="环境变量">
        <div class="table-wrap" @contextmenu.prevent="addEnv">
          <div v-if="envVars.length" class="env-list">
            <div v-for="row in envVars" :key="row.id" class="env-row">
              <NInput size="small" :value="row.name" placeholder="名称" @update:value="(v) => patchEnv(row.id, 'name', v)" />
              <NInput size="small" :value="row.value" placeholder="值" @update:value="(v) => patchEnv(row.id, 'value', v)" />
              <NButton size="tiny" quaternary @click="removeEnv(row.id)">删除</NButton>
            </div>
          </div>
          <div v-else class="empty" @contextmenu.prevent="addEnv">
            <div class="cloud">☁</div>
            <span>鼠标右键添加环境变量</span>
            <NButton size="tiny" tertiary @click="addEnv">添加变量</NButton>
          </div>
        </div>
      </NTabPane>

      <NTabPane name="advanced" tab="高级">
        <div class="checks">
          <NCheckbox :checked="!!extras.advanced?.sftp" @update:checked="(v) => patchAdvanced('sftp', v)">启用 SFTP</NCheckbox>
          <NCheckbox :checked="!!extras.advanced?.lrzsz" @update:checked="(v) => patchAdvanced('lrzsz', v)">启用 lrzsz</NCheckbox>
          <NCheckbox :checked="!!extras.advanced?.trzsz" @update:checked="(v) => patchAdvanced('trzsz', v)">启用 trzsz</NCheckbox>
          <NCheckbox :checked="!!extras.advanced?.sftpSudo" @update:checked="(v) => patchAdvanced('sftpSudo', v)">SFTP-SUDO</NCheckbox>
          <NCheckbox :checked="!!extras.advanced?.x11" @update:checked="(v) => patchAdvanced('x11', v)">启用 X11 转发</NCheckbox>
          <NCheckbox :checked="!!extras.advanced?.enhancedTerm" @update:checked="(v) => patchAdvanced('enhancedTerm', v)">增强终端</NCheckbox>
          <NCheckbox :checked="!!extras.advanced?.rawTerm" @update:checked="(v) => patchAdvanced('rawTerm', v)">纯终端模式</NCheckbox>
          <NCheckbox :checked="!!extras.advanced?.recordLog" @update:checked="(v) => patchAdvanced('recordLog', v)">录制日志</NCheckbox>
        </div>
        <div class="grid2">
          <NFormItem label="X11 Display" label-placement="top">
            <NInput :value="extras.advanced?.x11Display" @update:value="(v) => patchAdvanced('x11Display', v)" />
          </NFormItem>
          <NFormItem label="SFTP 命令" label-placement="top">
            <NInput :value="extras.advanced?.sftpCommand" @update:value="(v) => patchAdvanced('sftpCommand', v)" />
          </NFormItem>
          <NFormItem label="终端心跳时间(秒)" label-placement="top">
            <NInputNumber
              :value="extras.advanced?.heartbeatSec"
              :min="0"
              :max="3600"
              style="width: 100%"
              @update:value="(v) => patchAdvanced('heartbeatSec', Number(v) || 0)"
            />
          </NFormItem>
          <NFormItem label="连接超时(秒)" label-placement="top">
            <NInputNumber
              :value="extras.advanced?.connectTimeoutSec"
              :min="1"
              :max="120"
              style="width: 100%"
              @update:value="(v) => patchAdvanced('connectTimeoutSec', Number(v) || 15)"
            />
          </NFormItem>
          <NFormItem label="编码" label-placement="top">
            <NSelect
              :value="extras.advanced?.encoding"
              :options="['UTF-8', 'GBK', 'GB2312', 'BIG5', 'ISO-8859-1'].map((v) => ({ label: v, value: v }))"
              @update:value="(v) => patchAdvanced('encoding', v)"
            />
          </NFormItem>
          <NFormItem label="终端类型" label-placement="top">
            <NSelect
              :value="extras.advanced?.termType"
              :options="['xterm-256color', 'xterm', 'vt100', 'linux'].map((v) => ({ label: v, value: v }))"
              @update:value="(v) => patchAdvanced('termType', v)"
            />
          </NFormItem>
          <NFormItem label="SFTP 默认路径" label-placement="top">
            <NInput :value="extras.advanced?.sftpPath" placeholder="/root" @update:value="(v) => patchAdvanced('sftpPath', v)" />
          </NFormItem>
          <NFormItem label="到期时间" label-placement="top">
            <NInput :value="extras.advanced?.expireAt" placeholder="留空表示永不过期" @update:value="(v) => patchAdvanced('expireAt', v)" />
          </NFormItem>
        </div>
        <p class="hint">心跳大于 0 时开启保活；超时未输入会自动清空缓冲。</p>
      </NTabPane>
    </NTabs>

    <NModal :show="!!tunnelEdit" preset="card" title="SSH 隧道编辑" style="width: 560px" @update:show="(v) => { if (!v) tunnelEdit = null }">
      <div v-if="tunnelEdit" class="tunnel-edit">
        <div class="kind-pills">
          <button
            v-for="k in SSH_TUNNEL_KINDS"
            :key="k.id"
            type="button"
            class="chip"
            :class="{ on: tunnelEdit.kind === k.id }"
            @click="tunnelEdit.kind = k.id as SshTunnelKind"
          >
            {{ k.label }}
          </button>
        </div>
        <NFormItem label="名称" label-placement="top">
          <NInput v-model:value="tunnelEdit.name" />
        </NFormItem>
        <div class="grid2">
          <NFormItem label="绑定 IP" label-placement="top">
            <NInput v-model:value="tunnelEdit.bindHost" />
          </NFormItem>
          <NFormItem label="绑定端口" label-placement="top">
            <NInputNumber v-model:value="tunnelEdit.bindPort" :min="0" :max="65535" style="width: 100%" />
          </NFormItem>
          <NFormItem v-if="!String(tunnelEdit.kind).startsWith('socks5')" label="目标 IP" label-placement="top">
            <NInput v-model:value="tunnelEdit.destHost" />
          </NFormItem>
          <NFormItem v-if="!String(tunnelEdit.kind).startsWith('socks5')" label="目标端口" label-placement="top">
            <NInputNumber v-model:value="tunnelEdit.destPort" :min="0" :max="65535" style="width: 100%" />
          </NFormItem>
        </div>
        <NCheckbox v-model:checked="tunnelEdit.disabled">禁用隧道</NCheckbox>
      </div>
      <template #footer>
        <NButton @click="tunnelEdit = null">取消</NButton>
        <NButton type="primary" @click="saveTunnel">保存</NButton>
      </template>
    </NModal>
  </div>
</template>

<style scoped>
.ssh-form { min-height: 360px; }
.ssh-tabs { margin-top: 4px; }
.grid2 {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 4px 16px;
}
.field-label {
  font-size: 13px;
  margin-bottom: 8px;
}
.colors { display: flex; align-items: center; gap: 10px; height: 34px; }
.dot {
  width: 14px;
  height: 14px;
  border: 0;
  border-radius: 99px;
  cursor: pointer;
  padding: 0;
  outline: none;
  box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.28);
  transition: box-shadow 0.15s ease, transform 0.15s ease;
}
.dot:hover {
  transform: scale(1.08);
}
.dot.on {
  transform: scale(1.06);
  box-shadow:
    0 0 0 2px var(--xb-surface),
    0 0 0 3.5px currentColor;
}
.dot.none {
  background: transparent;
  box-shadow: none;
  border: 1px solid #d1d5db;
  color: #9ca3af;
  font-size: 10px;
}
.dot.none:hover,
.dot.none.on {
  transform: none;
  box-shadow: none;
}
.auth-row, .kind-pills, .checks {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin: 8px 0 14px;
}
.chip {
  border: 1px solid var(--n-border-color);
  background: #f3f4f6;
  border-radius: 99px;
  padding: 4px 12px;
  font-size: 12px;
  cursor: pointer;
}
.chip.on {
  background: #dbeafe;
  border-color: #93c5fd;
  color: #1d4ed8;
}
.host-row { display: flex; gap: 8px; width: 100%; }
.hint { font-size: 12px; color: var(--xb-text-muted); margin: 0 0 8px; }
.table-wrap { min-height: 220px; position: relative; }
.empty {
  position: absolute;
  inset: 48px 0 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  color: #9ca3af;
  font-size: 13px;
}
.cloud { font-size: 42px; opacity: 0.45; }
.table-actions { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; }
.env-list { display: flex; flex-direction: column; gap: 8px; padding-top: 8px; }
.env-row { display: grid; grid-template-columns: 1fr 1fr auto; gap: 8px; }
</style>
