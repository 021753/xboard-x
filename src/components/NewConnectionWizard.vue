<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { CheckmarkCircle, LinkOutline, SearchOutline, DesktopOutline, GitNetworkOutline, HardwareChipOutline, TerminalOutline } from '@vicons/ionicons5'
import {
  NButton,
  NCheckbox,
  NForm,
  NFormItem,
  NIcon,
  NInput,
  NInputNumber,
  NModal,
  NRadio,
  NRadioGroup,
  NSelect,
  NTabPane,
  NTabs,
  useMessage,
} from 'naive-ui'
import { api, type DbSshTunnelConfig } from '@/api'
import DbEngineIcon from '@/components/DbEngineIcon.vue'
import SshConfigForm from '@/components/SshConfigForm.vue'
import { mergeSshExtras, sshConnectFields } from '@/utils/sshConfig'
import {
  ENGINE_CARDS,
  SERVER_CARDS,
  cardById,
  draftFromCard,
  engineMeta,
  hostLabel,
  isServerCard,
  isServerDraft,
  loadRecentKinds,
  parseConnUri,
  pushRecentKind,
  type ConnDraft,
  type ConnKindCard,
  type SqliteMode,
} from '@/utils/connectionKinds'

const props = defineProps<{
  show: boolean
  editing?: ConnDraft | null
  initialKind?: string
}>()

const emit = defineEmits<{
  'update:show': [value: boolean]
  save: [draft: ConnDraft]
}>()

const message = useMessage()
const step = ref<1 | 2>(1)
const search = ref('')
const selectedKind = ref<string>('mysql')
const showUri = ref(false)
const uriText = ref('')
const testing = ref(false)
const picking = ref(false)
const draft = ref<ConnDraft>(draftFromCard(ENGINE_CARDS[0]!))

const recentIds = ref(loadRecentKinds())
const recentCards = computed(() => {
  const ids = recentIds.value
  return ids
    .map((id) => cardById(id))
    .filter((card): card is ConnKindCard => !!card && !card.cloud)
})

const serialPorts = ref<string[]>([])

function matchSearch(card: ConnKindCard) {
  const q = search.value.trim().toLowerCase()
  return !q || card.name.toLowerCase().includes(q)
}

const filteredDbCards = computed(() => ENGINE_CARDS.filter(matchSearch))
const filteredServerCards = computed(() => SERVER_CARDS.filter(matchSearch))

watch(search, () => {
  const matches = [...filteredDbCards.value, ...filteredServerCards.value]
  if (matches.length && !matches.some(c => c.id === selectedKind.value)) selectedKind.value = matches[0]!.id
})

const serverKind = computed(() => draft.value.sessionKind || 'ssh')
const isSshDraft = computed(() => isServerDraft(draft.value) && (serverKind.value === 'ssh' || serverKind.value === 'ssh-tunnel'))
const sshExtras = ref(mergeSshExtras())
const dbTab = ref<'general' | 'ssh' | 'ssl' | 'http'>('general')

function defaultDbSshTunnel(src?: DbSshTunnelConfig): DbSshTunnelConfig {
  return {
    enabled: Boolean(src?.enabled),
    host: src?.host || '',
    port: src?.port || 22,
    username: src?.username || 'root',
    auth_mode: src?.auth_mode === 'key' ? 'key' : 'password',
    password: src?.password || '',
    private_key_path: src?.private_key_path || '',
    private_key_pass: src?.private_key_pass || '',
    save_password: src?.save_password !== false,
  }
}

const dbSshTunnel = ref<DbSshTunnelConfig>(defaultDbSshTunnel())
const supportsDbSsh = computed(() => !isServerDraft(draft.value) && draft.value.engine !== 'sqlite')
const mysqlFamily = computed(() => ['mysql', 'mariadb'].includes(draft.value.engine))
const tls = ref({ ca: '', cert: '', key: '' })
const tlsOn = ref(false)
const proxy = ref({ enabled: false, host: '', port: 8080, username: '', password: '' })
const certFields = [
  { key: 'ca', label: 'CA 证书', hint: '可选，默认使用内置信任库' },
  { key: 'cert', label: '客户端证书', hint: '双向认证时填写，PEM 格式' },
  { key: 'key', label: '客户端私钥', hint: '未加密的 PEM 私钥' },
] as const
const routeName = computed(() => dbSshTunnel.value.enabled ? 'SSH 隧道'
  : proxy.value.enabled ? 'HTTP CONNECT' : tlsOn.value ? 'SSL / TLS' : '直接连接')

function resetTransport(src?: typeof draft.value) {
  const t = src?.sshTunnel
  const http = t?.auth_mode === 'http-connect' ? t : undefined
  dbSshTunnel.value = defaultDbSshTunnel(http ? undefined : t)
  proxy.value = { enabled: !!http?.enabled, host: http?.host || '', port: http?.port || 8080,
    username: http?.username || '', password: http?.password || '' }
  tlsOn.value = !!src?.tls
  tls.value = { ca: '', cert: '', key: '', ...src?.tls }
  dbTab.value = 'general'
}

function setRoute(mode: 'ssh' | 'ssl' | 'http', enabled: boolean) {
  dbSshTunnel.value.enabled = enabled && mode === 'ssh'
  proxy.value.enabled = enabled && mode === 'http'
  tlsOn.value = enabled && mode === 'ssl'
}

async function chooseCert(key: keyof typeof tls.value) {
  try {
    const path = await api.pickFile({ title: '选择证书或私钥', filter_name: '证书与密钥', extensions: ['pem','crt','cer','key','der'] })
    if (path) tls.value[key] = path
  } catch (e) {
    if (!String(e).includes('取消')) message.error(String(e))
  }
}

function tlsPayload() {
  const t = tls.value
  return mysqlFamily.value && tlsOn.value ? { ca: t.ca.trim(), cert: t.cert.trim(), key: t.key.trim() } : undefined
}

const sshAuthOptions = [
  { label: '密码', value: 'password' },
  { label: '公钥', value: 'key' },
]

async function pickSshKeyFile() {
  picking.value = true
  try {
    const path = await api.pickFile({
      title: '选择 SSH 私钥文件',
      filter_name: '私钥文件',
      extensions: ['pem', 'key', 'ppk', 'pub'],
    })
    if (path) dbSshTunnel.value.private_key_path = path
  } catch (e) {
    const err = String(e)
    if (!err.includes('取消')) message.error(err)
  } finally {
    picking.value = false
  }
}

function buildDbSshPayload(test = false): DbSshTunnelConfig | undefined {
  if (!supportsDbSsh.value) return undefined
  if (mysqlFamily.value && proxy.value.enabled) {
    const h = proxy.value
    return { ...h, auth_mode: 'http-connect', host: h.host.trim(), username: h.username.trim() }
  }
  const t = dbSshTunnel.value
  if (!t.enabled) return undefined
  return {
    enabled: t.enabled,
    host: t.host.trim(),
    port: t.port || 22,
    username: t.username.trim(),
    auth_mode: t.auth_mode,
    password: !test && t.save_password === false ? '' : t.password,
    private_key_path: t.private_key_path?.trim() || '',
    private_key_pass: !test && t.save_password === false ? '' : (t.private_key_pass || ''),
    save_password: t.save_password !== false,
  }
}

function validateTransport(): boolean {
  const ssl = tlsPayload()
  if (ssl && Boolean(ssl.cert) !== Boolean(ssl.key)) {
    dbTab.value = 'ssl'
    message.warning('请同时填写客户端证书和私钥')
    return false
  }
  if (mysqlFamily.value && proxy.value.enabled) {
    const h = proxy.value
    if (!h.host.trim() || /[\s/?#@]/.test(h.host) || !h.port || h.username.includes(':') || (h.password && !h.username.trim())) {
      dbTab.value = 'http'
      message.warning('请检查代理主机、端口和用户名，主机无需填写协议或路径')
      return false
    }
  }
  if (!supportsDbSsh.value || !dbSshTunnel.value.enabled) return true
  if (!dbSshTunnel.value.host.trim()) {
    dbTab.value = 'ssh'
    message.warning('请填写 SSH 隧道主机')
    return false
  }
  if (!dbSshTunnel.value.username.trim()) {
    dbTab.value = 'ssh'
    message.warning('请填写 SSH 隧道用户名')
    return false
  }
  if (dbSshTunnel.value.auth_mode === 'key' && !dbSshTunnel.value.private_key_path?.trim()) {
    dbTab.value = 'ssh'
    message.warning('请选择 SSH 私钥文件')
    return false
  }
  return true
}

const modalTitle = computed(() => {
  if (step.value === 1) return '新建连接'
  if (mysqlFamily.value) return (props.editing ? '编辑 ' : '新建 ') + engineMeta(draft.value.engine).name + ' 连接'
  if (!props.editing && props.initialKind) return '新建连接'
  if (isSshDraft.value) return props.editing ? 'SSH 配置编辑' : '新建 SSH'
  if (props.editing) return '编辑连接'
  if (isServerDraft(draft.value)) return `新建 ${draft.value.name} 连接`
  return `新建 ${engineMeta(draft.value.engine).name} 连接`
})

function serverIcon(kind: string) {
  if (kind === 'serial') return HardwareChipOutline
  if (kind === 'ssh-tunnel') return GitNetworkOutline
  if (kind === 'rdp') return DesktopOutline
  return TerminalOutline
}

watch(
  () => props.show,
  (open) => {
    if (!open) return
    recentIds.value = loadRecentKinds()
    dbTab.value = 'general'
    if (props.editing) {
      draft.value = { ...props.editing }
      selectedKind.value = props.editing.kindId || props.editing.engine
      sshExtras.value = mergeSshExtras(props.editing.ssh)
      resetTransport(props.editing)
      step.value = 2
    } else {
      step.value = 1
      search.value = ''
      showUri.value = false
      uriText.value = ''
      resetTransport()
      const preset = props.initialKind ? cardById(props.initialKind) : undefined
      if (preset) {
        selectedKind.value = preset.id
        draft.value = draftFromCard(preset)
        sshExtras.value = mergeSshExtras(draft.value.ssh)
        step.value = 2
        if (preset.sessionKind === 'serial') void loadPorts()
      } else {
        selectedKind.value = 'mysql'
        draft.value = draftFromCard(ENGINE_CARDS[0]!)
      }
    }
  },
)

function pickCard(card: ConnKindCard) {
  selectedKind.value = card.id
}

function goNext() {
  const card = cardById(selectedKind.value) ?? ENGINE_CARDS[0]!
  draft.value = draftFromCard(card)
  sshExtras.value = mergeSshExtras(draft.value.ssh)
  resetTransport()
  dbTab.value = 'general'
  pushRecentKind(card.id)
  step.value = 2
  if (isServerCard(card) && card.sessionKind === 'serial') void loadPorts()
}

async function loadPorts() {
  try {
    serialPorts.value = await api.listSerialPorts()
    if (serialPorts.value.length && !serialPorts.value.includes(draft.value.host)) {
      draft.value.host = serialPorts.value[0]
    }
  } catch {
    serialPorts.value = []
  }
}

function applyUri() {
  const parsed = parseConnUri(uriText.value)
  if (!parsed) {
    message.error('无法解析 URI，请使用 mysql://user:pass@host:3306/db 这类格式')
    return
  }
  resetTransport()
  draft.value = parsed
  selectedKind.value = parsed.engine
  pushRecentKind(parsed.engine)
  showUri.value = false
  step.value = 2
}

function close() {
  emit('update:show', false)
}

const sqliteMode = computed({
  get: () => draft.value.sqliteMode || 'existing',
  set: (mode: SqliteMode) => {
    draft.value.sqliteMode = mode
  },
})

function applySqlitePath(path: string) {
  draft.value.host = path
  draft.value.database = path
  const file = path.split(/[/\\]/).pop() || 'SQLite'
  const stem = file.replace(/\.(db|sqlite|sqlite3)$/i, '')
  if (!draft.value.name.trim() || draft.value.name === 'SQLite') {
    draft.value.name = stem || file
  }
}

async function pickSqliteFile() {
  picking.value = true
  try {
    const creating = sqliteMode.value !== 'existing'
    const path = await api.pickFile({
      title: creating ? '新建 SQLite 文件' : '选择 SQLite 文件',
      filter_name: 'SQLite',
      extensions: ['db', 'sqlite', 'sqlite3'],
      save: creating,
      default_name: creating ? 'database.db' : undefined,
    })
    if (path) applySqlitePath(path)
  } catch (e) {
    const err = String(e)
    if (!err.includes('取消')) message.error(err)
  } finally {
    picking.value = false
  }
}

async function testConnection() {
  const d = draft.value
  if (isServerDraft(d)) {
    if (!d.host.trim()) {
      message.warning(serverKind.value === 'serial' ? '请填写串口' : '请填写主机')
      return
    }
    testing.value = true
    try {
      if (serverKind.value === 'ssh' || serverKind.value === 'ssh-tunnel') {
        if (!d.username.trim()) {
          message.warning('请填写用户名')
          return
        }
        message.success(
          await api.ftpTestConnection(
            sshConnectFields({
              ...d,
              host: d.host.trim(),
              username: d.username.trim(),
              kind: serverKind.value,
              ...sshExtras.value,
            }),
          ),
        )
      } else if (serverKind.value === 'serial') {
        const ports = await api.listSerialPorts()
        if (!ports.includes(d.host.trim())) message.warning(`未发现串口 ${d.host}`)
        else message.success(`串口 ${d.host} 可用`)
      } else if (serverKind.value === 'rdp') {
        message.success('保存后会用系统远程桌面打开')
      } else {
        message.success('保存后点击连接即可打开 Telnet')
      }
    } catch (e) {
      message.error(String(e))
    } finally {
      testing.value = false
    }
    return
  }
  if (d.engine === 'sqlite') {
    if (!d.host.trim()) {
      message.warning('请选择 SQLite 文件')
      return
    }
  } else if (!d.host.trim()) {
    message.warning('请填写主机')
    return
  }
  if (!validateTransport()) return
  testing.value = true
  try {
    const msg = await api.testDbConnection({
      engine: d.engine,
      host: d.host,
      port: d.port || 0,
      username: d.username,
      password: d.password,
      database: d.database,
      redis_db: d.redis_db,
      service: d.engine === 'oracle' ? d.database : undefined,
      tls: tlsPayload(),
      ssh_tunnel: buildDbSshPayload(true),
    })
    message.success(msg)
  } catch (e) {
    message.error(String(e))
  } finally {
    testing.value = false
  }
}

function save() {
  const d = draft.value
  if (!d.name.trim()) {
    message.warning('请填写名称')
    return
  }
  if (isServerDraft(d)) {
    if (!d.host.trim()) {
      message.warning(d.sessionKind === 'serial' ? '请填写串口' : '请填写主机')
      return
    }
    const firstTunnel = sshExtras.value.tunnels?.find((t) => t.kind === 'local' && !t.disabled)
    emit('save', {
      ...d,
      ssh: sshExtras.value,
      id: d.id || crypto.randomUUID(),
      password: d.savePassword === false ? '' : d.password,
      localPort: firstTunnel?.bindPort || d.localPort,
      remoteHost: firstTunnel?.destHost || d.remoteHost,
      remotePort: firstTunnel?.destPort || d.remotePort,
    })
    emit('update:show', false)
    return
  }
  if (d.engine === 'sqlite') {
    if (!d.host.trim()) {
      message.warning('请选择 SQLite 文件')
      return
    }
  } else if (!d.host.trim()) {
    dbTab.value = 'general'
    message.warning('请填写主机')
    return
  }
  if (!validateTransport()) return
  emit('save', {
    ...d,
    id: d.id || crypto.randomUUID(),
    password: d.savePassword === false ? '' : d.password,
    tls: tlsPayload(),
    sshTunnel: buildDbSshPayload(),
  })
  emit('update:show', false)
}

const sqliteHint = computed(() => !isServerDraft(draft.value) && draft.value.engine === 'sqlite')
const redisHint = computed(() => !isServerDraft(draft.value) && draft.value.engine === 'redis')
const userHint = computed(() => !sqliteHint.value && draft.value.engine !== 'redis')
const serverHint = computed(() => isServerDraft(draft.value))

const kindBlocks = computed(() => {
  const blocks: { title: string; recent?: boolean; cards: ConnKindCard[] }[] = []
  if (recentCards.value.length && !search.value.trim()) {
    blocks.push({ title: '最近使用', recent: true, cards: recentCards.value })
  }
  if (filteredDbCards.value.length) blocks.push({ title: '数据库', cards: filteredDbCards.value })
  if (filteredServerCards.value.length) blocks.push({ title: '服务器', cards: filteredServerCards.value })
  return blocks
})
</script>

<template>
  <NModal
    :show="show"
    preset="card"
    :title="modalTitle"
    class="conn-wizard"
    size="medium"
    :style="{
      width: step === 1 ? '712px' : isSshDraft ? '820px' : mysqlFamily ? '640px' : '560px',
      maxWidth: 'calc(100vw - 48px)',
    }"
    @update:show="emit('update:show', $event)"
  >
    <div v-if="step === 1" class="wizard-main">
      <div class="main-head">
        <NInput v-model:value="search" placeholder="搜索连接类型，如 MySQL、SSH" clearable @keyup.enter="kindBlocks.length && goNext()">
          <template #prefix><NIcon><SearchOutline /></NIcon></template>
        </NInput>
      </div>

      <div v-if="!kindBlocks.length" class="kind-empty">未找到匹配的连接类型</div>
      <div v-for="block in kindBlocks" :key="block.title" class="card-block" :class="{ recent: block.recent, servers: !block.recent && block.cards[0]?.sessionKind }">
        <div class="block-title">{{ block.title }}</div>
        <div class="card-grid">
          <button
            v-for="card in block.cards"
            :key="`${block.title}-${card.id}`"
            class="kind-card"
            :class="{ active: selectedKind === card.id }"
            :aria-pressed="selectedKind === card.id"
            type="button"
            @click="pickCard(card)"
            @dblclick="goNext"
          >
            <DbEngineIcon v-if="card.engine" :engine="card.engine" :vendor="card.vendor" :size="block.recent ? 20 : 30" />
            <span v-else class="server-ico" :class="card.sessionKind">
              <NIcon :size="17"><component :is="serverIcon(card.sessionKind || 'ssh')" /></NIcon>
            </span>
            <span>{{ card.name }}</span>
            <NIcon v-if="selectedKind === card.id" class="kind-check" :size="15"><CheckmarkCircle /></NIcon>
          </button>
        </div>
      </div>
    </div>

    <div v-else class="form-body">
      <div v-if="mysqlFamily" class="route-summary">
        <DbEngineIcon :engine="draft.engine" :size="32" />
        <div><strong>{{ draft.name || engineMeta(draft.engine).name }}</strong>
          <small>{{ draft.host || 'localhost' }}:{{ draft.port || 3306 }}</small></div>
        <span class="route-badge">{{ routeName }}</span>
      </div>
      <NTabs v-if="supportsDbSsh" v-model:value="dbTab" type="line" size="small" class="db-tabs">
        <NTabPane name="general" tab="常规">
          <NForm class="compact-form" :size="mysqlFamily ? 'medium' : 'small'" label-placement="left" :label-width="88" :show-feedback="false">
            <NFormItem label="名称">
              <NInput v-model:value="draft.name" />
            </NFormItem>
            <NFormItem :label="hostLabel(draft.engine)">
              <div class="host-port-row">
                <NInput v-model:value="draft.host" placeholder="127.0.0.1" class="host-input" />
                <span class="port-sep">:</span>
                <NInputNumber v-model:value="draft.port" :min="1" :max="65535" :show-button="false" class="port-input" placeholder="端口" />
              </div>
            </NFormItem>
            <NFormItem v-if="userHint" label="用户名">
              <NInput v-model:value="draft.username" />
            </NFormItem>
            <NFormItem label="密码">
              <NInput v-model:value="draft.password" type="password" show-password-on="click" />
            </NFormItem>
            <NFormItem v-if="redisHint" label="数据库">
              <NInputNumber v-model:value="draft.redis_db" :min="0" :max="255" style="width: 100%" />
            </NFormItem>
            <NFormItem v-else :label="draft.engine === 'oracle' ? '服务名 / SID' : '默认库'">
              <NInput v-model:value="draft.database" :placeholder="draft.engine === 'oracle' ? 'ORCL 或 XEPDB1' : '可选'" />
            </NFormItem>
          </NForm>
        </NTabPane>
        <NTabPane v-if="mysqlFamily" name="ssl">
          <template #tab><span class="ssh-tab-label">SSL<i v-if="tlsOn" class="ssh-tab-dot" /></span></template>
          <div class="transport-info">
            <NCheckbox :checked="tlsOn" @update:checked="setRoute('ssl', $event)">使用 SSL / TLS 直连</NCheckbox>
            <p>校验证书链和数据库主机名。开启后关闭 SSH 与 HTTP 隧道。</p>
          </div>
          <NForm class="compact-form" label-placement="left" :label-width="98" :show-feedback="false">
            <NFormItem v-for="field in certFields" :key="field.key" :label="field.label">
              <div class="host-port-row">
                <NInput v-model:value="tls[field.key]" :placeholder="field.hint" :disabled="!tlsOn" clearable />
                <NButton :disabled="!tlsOn" @click="chooseCert(field.key)">选择</NButton>
              </div>
            </NFormItem>
          </NForm>
        </NTabPane>
        <NTabPane name="ssh">
          <template #tab>
            <span class="ssh-tab-label">
              SSH
              <span v-if="dbSshTunnel.enabled" class="ssh-tab-dot" />
            </span>
          </template>
          <div class="transport-info">
            <NCheckbox :checked="dbSshTunnel.enabled" @update:checked="setRoute('ssh', $event)">使用 SSH 隧道</NCheckbox>
            <p>通过跳板机访问常规页中的数据库。{{ mysqlFamily ? '开启后关闭 SSL 与 HTTP。' : '' }}</p>
          </div>
          <NForm class="compact-form" :size="mysqlFamily ? 'medium' : 'small'" label-placement="left" :label-width="88" :show-feedback="false">
            <NFormItem label="主机">
              <div class="host-port-row">
                <NInput
                  v-model:value="dbSshTunnel.host"
                  :disabled="!dbSshTunnel.enabled"
                  placeholder="SSH 服务器 IP 或域名"
                  class="host-input"
                />
                <span class="port-sep">:</span>
                <NInputNumber
                  v-model:value="dbSshTunnel.port"
                  :disabled="!dbSshTunnel.enabled"
                  :min="1"
                  :max="65535"
                  :show-button="false"
                  class="port-input"
                  placeholder="22"
                />
              </div>
            </NFormItem>
            <NFormItem label="用户名">
              <NInput
                v-model:value="dbSshTunnel.username"
                :disabled="!dbSshTunnel.enabled"
                placeholder="root"
              />
            </NFormItem>
            <NFormItem label="验证方法">
              <NSelect
                v-model:value="dbSshTunnel.auth_mode"
                :disabled="!dbSshTunnel.enabled"
                :options="sshAuthOptions"
              />
            </NFormItem>
            <template v-if="dbSshTunnel.auth_mode === 'key'">
              <NFormItem label="私钥">
                <div class="host-row">
                  <NInput
                    v-model:value="dbSshTunnel.private_key_path"
                    :disabled="!dbSshTunnel.enabled"
                    placeholder="~/.ssh/id_rsa"
                  />
                  <NButton size="small" :disabled="!dbSshTunnel.enabled" :loading="picking" @click="pickSshKeyFile">选择</NButton>
                </div>
              </NFormItem>
              <NFormItem label="密码短语">
                <NInput
                  v-model:value="dbSshTunnel.private_key_pass"
                  :disabled="!dbSshTunnel.enabled"
                  type="password"
                  show-password-on="click"
                  placeholder="无密码短语可留空"
                />
              </NFormItem>
            </template>
            <NFormItem v-else label="密码">
              <NInput
                v-model:value="dbSshTunnel.password"
                :disabled="!dbSshTunnel.enabled"
                type="password"
                show-password-on="click"
              />
            </NFormItem>
            <NFormItem label=" ">
              <NCheckbox v-model:checked="dbSshTunnel.save_password" :disabled="!dbSshTunnel.enabled">
                保存密码
              </NCheckbox>
            </NFormItem>
          </NForm>
        </NTabPane>
        <NTabPane v-if="mysqlFamily" name="http">
          <template #tab><span class="ssh-tab-label">HTTP<i v-if="proxy.enabled" class="ssh-tab-dot" /></span></template>
          <div class="transport-info">
            <NCheckbox :checked="proxy.enabled" @update:checked="setRoute('http', $event)">使用 HTTP CONNECT 代理</NCheckbox>
            <p>仅适用于可信网络。代理认证与数据库流量未经 TLS 加密。开启后关闭 SSL 与 SSH。</p>
          </div>
          <NForm class="compact-form" label-placement="left" :label-width="88" :show-feedback="false" :disabled="!proxy.enabled">
            <NFormItem label="代理主机">
              <div class="host-port-row">
                <NInput v-model:value="proxy.host" placeholder="proxy.example.com" class="host-input" />
                <NInputNumber v-model:value="proxy.port" :min="1" :max="65535" :show-button="false" class="port-input" placeholder="端口" />
              </div>
            </NFormItem>
            <NFormItem label="用户名"><NInput v-model:value="proxy.username" placeholder="可选，Basic 认证" /></NFormItem>
            <NFormItem label="代理密码"><NInput v-model:value="proxy.password" type="password" show-password-on="click" placeholder="随连接保存" /></NFormItem>
          </NForm>
        </NTabPane>
      </NTabs>
      <NForm v-else label-placement="left" :label-width="sqliteHint ? 92 : 80">
        <NFormItem v-if="!isSshDraft" :label="sqliteHint ? '连接名称' : '名称'">
          <NInput v-model:value="draft.name" />
        </NFormItem>
        <template v-if="serverHint">
          <SshConfigForm
            v-if="isSshDraft"
            v-model:extras="sshExtras"
            v-model:name="draft.name"
            v-model:host="draft.host"
            v-model:port="draft.port"
            v-model:username="draft.username"
            v-model:password="draft.password"
          />
          <template v-else-if="serverKind === 'serial'">
            <NFormItem label="串口">
              <NSelect
                v-if="serialPorts.length"
                v-model:value="draft.host"
                :options="serialPorts.map((name) => ({ label: name, value: name }))"
              />
              <NInput v-else v-model:value="draft.host" placeholder="COM1" />
            </NFormItem>
            <NFormItem label="波特率">
              <NInputNumber v-model:value="draft.baud" :min="300" :max="921600" style="width: 100%" />
            </NFormItem>
          </template>
          <template v-else>
            <NFormItem label="主机">
              <NInput v-model:value="draft.host" placeholder="192.168.1.1" />
            </NFormItem>
            <NFormItem label="端口">
              <NInputNumber v-model:value="draft.port" :min="1" :max="65535" style="width: 100%" />
            </NFormItem>
            <NFormItem v-if="serverKind !== 'telnet'" label="用户名">
              <NInput v-model:value="draft.username" placeholder="root" />
            </NFormItem>
            <NFormItem label="密码">
              <NInput v-model:value="draft.password" type="password" show-password-on="click" />
            </NFormItem>
          </template>
        </template>
        <template v-else-if="sqliteHint">
          <NFormItem label="类型">
            <NRadioGroup v-model:value="sqliteMode">
              <div class="sqlite-modes">
                <NRadio value="existing">现有的数据库文件</NRadio>
                <NRadio value="create3">新建 SQLite 3</NRadio>
                <NRadio value="create2">新建 SQLite 2</NRadio>
              </div>
            </NRadioGroup>
          </NFormItem>
          <NFormItem label="数据库文件">
            <div class="host-row">
              <NInput v-model:value="draft.host" placeholder="D:\\data\\app.db" />
              <NButton :loading="picking" @click="pickSqliteFile">...</NButton>
            </div>
          </NFormItem>
          <NFormItem label="用户名">
            <NInput v-model:value="draft.username" style="max-width: 220px" />
          </NFormItem>
          <NFormItem label="密码">
            <NInput v-model:value="draft.password" type="password" show-password-on="click" style="max-width: 220px" />
          </NFormItem>
          <NFormItem :show-label="false">
            <NCheckbox v-model:checked="draft.savePassword">保存密码</NCheckbox>
          </NFormItem>
        </template>
      </NForm>
      <div v-if="draft.engine === 'oracle'" class="form-tip">
        Oracle 需本机安装 64 位 Instant Client，并把目录加入 PATH。默认库填服务名或 SID，例如 ORCL、XEPDB1；不要填 schema / 用户名。
      </div>
      <div v-else-if="draft.engine === 'mongodb'" class="form-tip">
        查询可用 JSON，例如 {"find":"users","filter":{},"limit":100}，也支持 SELECT * FROM 集合名。
      </div>
    </div>

    <template #footer>
      <NButton v-if="step === 1" size="small" quaternary @click="showUri = !showUri">
        <template #icon><NIcon><LinkOutline /></NIcon></template>通过 URI 新建
      </NButton>
      <NButton v-else size="small" :loading="testing" @click="testConnection">测试连接</NButton>
      <div style="flex: 1" />
      <NButton v-if="step === 2 && !editing" size="small" @click="step = 1">上一步</NButton>
      <NButton size="small" @click="close">取消</NButton>
      <NButton v-if="step === 1" size="small" type="primary" :disabled="!kindBlocks.length" @click="goNext">下一步</NButton>
      <NButton v-else size="small" type="primary" @click="save">保存</NButton>
    </template>

    <div v-if="showUri && step === 1" class="uri-bar">
      <NInput
        v-model:value="uriText"
        placeholder="mysql://root:root@127.0.0.1:3306/db  或 redis://:pass@127.0.0.1:6379/0"
        @keyup.enter="applyUri"
      />
      <NButton type="primary" @click="applyUri">解析</NButton>
    </div>
  </NModal>
</template>

<style scoped>
.wizard-main { padding: 0 2px; }
.kind-empty { text-align: center; padding: 52px 0; color: var(--xb-text-secondary); }
.block-title { margin: 18px 0 9px; font-weight: 600; font-size: 13px; color: var(--xb-text); }
.card-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 154px), 1fr));
  gap: 9px;
}
.kind-card {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 11px 10px;
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  background: var(--xb-surface);
  color: var(--xb-text);
  font-size: 12.5px;
  font-weight: 500;
  cursor: pointer;
  transition: background .15s, border-color .15s;
}
.kind-card:hover { background: var(--xb-surface-inset); border-color: var(--xb-primary-border); }
.kind-card.active { background: var(--xb-primary-soft); border-color: var(--xb-primary); }
.kind-check { color: var(--xb-primary); margin-left: auto; flex: none; }
.servers .card-grid { grid-template-columns: repeat(auto-fill, minmax(min(100%, 122px), 1fr)); }
.servers .kind-card { gap: 6px; padding-inline: 7px; }
.recent .card-grid { display: flex; flex-wrap: wrap; }
.recent .kind-card { font-size: 12px; gap: 7px; padding: 6px 10px; border-radius: 8px; }
.recent .server-ico { width: 20px; height: 20px; }
.recent .server-ico .n-icon { font-size: 13px !important; }
.server-ico {
  width: 30px;
  height: 30px;
  border-radius: 22%;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  color: #fff;
  flex-shrink: 0;
}
.server-ico.ssh { background: #16a34a; }
.server-ico.ssh-tunnel { background: #0d9488; }
.server-ico.rdp { background: #2563eb; }
.server-ico.telnet { background: #ca8a04; }
.server-ico.serial { background: #7c3aed; }
.form-body {
  padding-top: 8px;
  max-height: min(calc(100vh - 174px), 640px);
  overflow: auto;
}
.host-row {
  display: flex;
  gap: 8px;
  width: 100%;
}
.sqlite-modes {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.form-tip {
  font-size: 12px;
  color: var(--xb-text-muted);
  line-height: 1.5;
  padding: 0 4px 8px;
}
.uri-bar {
  display: flex;
  gap: 8px;
  margin-top: 12px;
}
:deep(.n-card-footer),
:deep(.n-card__footer) {
  display: flex;
  align-items: center;
  gap: 8px;
}
.db-tabs :deep(.n-tabs-nav) {
  margin-bottom: 10px;
}
.compact-form {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 6px 2px 8px;
}
.host-port-row {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
}
.host-input {
  flex: 1;
  min-width: 0;
}
.port-sep {
  color: var(--xb-text-muted);
  font-size: 12px;
}
.port-input {
  width: 84px;
  flex-shrink: 0;
}
.ssh-tab-label {
  display: inline-flex;
  align-items: center;
  gap: 5px;
}
.ssh-tab-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: #10b981;
}
.route-summary, .transport-info {
  padding: 14px 16px;
  border-radius: 12px;
  border: 1px solid var(--xb-border);
  background: var(--xb-surface-inset);
  margin-bottom: 14px;
}
.route-summary { display: flex; align-items: center; gap: 12px; }
.route-summary div { flex: 1; min-width: 0; }
.route-summary strong, .route-summary small { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.route-summary small { font: 12px/1.7 Menlo, monospace; color: var(--xb-text-secondary); }
.route-badge { color: var(--xb-primary); background: var(--xb-primary-soft); padding: 4px 10px; border-radius: 7px; font-size: 12px; font-weight: 600; }
.transport-info p { margin: 5px 0 0 24px; font-size: 12px; color: var(--xb-text-secondary); }
.db-tabs { min-height: 308px; }


</style>
