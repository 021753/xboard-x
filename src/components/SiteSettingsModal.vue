<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { NButton, NInput, NModal, NSelect, NSwitch } from 'naive-ui'
import type { RemoteSite } from '@/utils/remoteSites'
import SiteAutoReleasePane from '@/components/SiteAutoReleasePane.vue'
import SiteReleaseLogsPane from '@/components/SiteReleaseLogsPane.vue'
import {
  applySiteEdits,
  extraListenPorts,
  parseProxyRules,
  parseServerConf,
  REWRITE_PRESETS,
  rewritePathOf,
  type ProxyRule,
  type SiteConfInfo,
} from '@/utils/siteSettings'

const props = defineProps<{
  show: boolean
  site: RemoteSite | null
  conf: string
  rewrite: string
  confPath: string
  loading: boolean
  saving: boolean
  profileId?: string
  sessionId?: string
  bt?: boolean
}>()

const emit = defineEmits<{
  'update:show': [value: boolean]
  save: [conf: string, rewrite: string]
  issueSsl: [domain: string, webroot: string]
}>()

const tab = ref('domain')
const names = ref<string[]>([])
const extraPorts = ref<string[]>([])
const domainPorts = ref<Record<string, string>>({})
const newDomain = ref('')
const root = ref('')
const indexDocs = ref('index.html index.php')
const phpVersion = ref('00')
const forceHttps = ref(false)
const rewriteBody = ref('')
const rewritePreset = ref('none')
const confText = ref('')
const info = ref<SiteConfInfo | null>(null)
const proxies = ref<ProxyRule[]>([])
const proxyPath = ref('/')
const proxyTarget = ref('http://127.0.0.1:8080')
const releasePaneRef = ref<{ save: (silent?: boolean) => Promise<unknown> } | null>(null)

const tabs = computed(() => {
  const kind = props.site?.kind
  const list = [
    { id: 'domain', label: '域名管理' },
    { id: 'root', label: '网站目录' },
    { id: 'index', label: '默认文档' },
    { id: 'rewrite', label: '伪静态' },
  ]
  if (kind === 'php' || kind === 'html' || !kind) list.push({ id: 'php', label: 'PHP' })
  list.push(
    { id: 'ssl', label: 'SSL' },
    { id: 'redirect', label: '重定向' },
    { id: 'proxy', label: '反向代理' },
    { id: 'conf', label: '配置文件' },
    { id: 'release', label: '自动发版' },
    { id: 'release-logs', label: '发版日志' },
  )
  return list
})

const phpOptions = [
  { label: '纯静态', value: '00' },
  { label: 'PHP 82', value: '82' },
  { label: 'PHP 81', value: '81' },
  { label: 'PHP 80', value: '80' },
  { label: 'PHP 74', value: '74' },
]

watch(
  () => [props.show, props.conf, props.rewrite] as const,
  ([open, conf, rewrite]) => {
    if (!open) return
    tab.value = 'domain'
    confText.value = conf
    rewriteBody.value = rewrite
    const parsed = parseServerConf(conf)
    info.value = parsed
    names.value = parsed.names.length ? parsed.names : props.site ? [props.site.name] : []
    extraPorts.value = extraListenPorts(parsed.listens)
    const fallback = extraPorts.value[0] || '80'
    domainPorts.value = Object.fromEntries(names.value.map((n) => [n, fallback]))
    root.value = parsed.root || props.site?.path || ''
    indexDocs.value = parsed.index
    phpVersion.value = parsed.phpVersion || '00'
    forceHttps.value = parsed.forceHttps
    proxies.value = parseProxyRules(conf)
    const hit = REWRITE_PRESETS.find((p) => p.body.trim() && rewrite.includes(p.body.trim().slice(0, 24)))
    rewritePreset.value = hit?.id || (rewrite.trim() ? 'custom' : 'none')
  },
)

function parseDomainLine(raw: string) {
  const line = raw.trim().replace(/^https?:\/\//, '').split('/')[0]
  if (!line) return null
  const m = line.match(/^(.+):(\d{2,5})$/)
  if (m) return { host: m[1], port: m[2] }
  return { host: line, port: '80' }
}

function addDomain() {
  const lines = newDomain.value.split(/[\n,;]+/)
  let added = false
  for (const line of lines) {
    const parsed = parseDomainLine(line)
    if (!parsed || names.value.includes(parsed.host)) continue
    names.value = [...names.value, parsed.host]
    domainPorts.value = { ...domainPorts.value, [parsed.host]: parsed.port }
    if (parsed.port !== '80' && parsed.port !== '443' && !extraPorts.value.includes(parsed.port)) {
      extraPorts.value = [...extraPorts.value, parsed.port]
    }
    added = true
  }
  if (added) newDomain.value = ''
}

function portOf(d: string) {
  const p = domainPorts.value[d] || extraPorts.value[0] || '80'
  const ssl = info.value?.listens.some((l) => l.includes('443'))
  return ssl && p === '80' ? '80 / 443' : p
}

function removeDomain(d: string) {
  if (names.value.length <= 1) return
  names.value = names.value.filter((x) => x !== d)
}

function onPreset(id: string | number) {
  const key = String(id)
  rewritePreset.value = key
  const hit = REWRITE_PRESETS.find((p) => p.id === key)
  if (hit) rewriteBody.value = hit.body
}

function buildConf() {
  const rewriteFile = props.site ? rewritePathOf(props.site) : ''
  return applySiteEdits(confText.value || props.conf, {
    names: names.value,
    root: root.value.trim(),
    index: indexDocs.value.trim(),
    phpVersion: phpVersion.value,
    forceHttps: forceHttps.value,
    extraPorts: extraPorts.value,
    includeRewrite: rewriteFile,
    proxies: proxies.value,
    sslCert: info.value?.sslCert,
    sslKey: info.value?.sslKey,
  })
}

function addProxy() {
  const path = proxyPath.value.trim() || '/'
  const target = proxyTarget.value.trim()
  if (!target) return
  if (proxies.value.some((p) => p.path === path)) return
  proxies.value = [...proxies.value, { path, target }]
}

function removeProxy(path: string) {
  proxies.value = proxies.value.filter((p) => p.path !== path)
}

function save() {
  if (tab.value === 'release') {
    void releasePaneRef.value?.save(false)
    return
  }
  emit('save', tab.value === 'conf' ? confText.value : buildConf(), rewriteBody.value)
}

function issue() {
  const domain = names.value[0] || props.site?.name || ''
  if (!domain) return
  emit('issueSsl', domain, root.value.trim() || `/www/wwwroot/${domain}`)
}
</script>

<template>
  <NModal
    :show="show"
    preset="card"
    :title="site ? `站点设置 [${site.name}]` : '站点设置'"
    style="width: 860px"
    @update:show="emit('update:show', $event)"
  >
    <div v-if="loading" class="loading">正在读取 Nginx 配置…</div>
    <div v-else class="settings">
      <aside class="nav">
        <button
          v-for="item in tabs"
          :key="item.id"
          type="button"
          :class="{ on: tab === item.id }"
          @click="tab = item.id"
        >{{ item.label }}</button>
      </aside>
      <section class="pane">
        <template v-if="tab === 'domain'">
          <div class="tip">
            如需绑定外网，请换行填写，每行一个域名，默认为 80 端口<br />
            IP 地址格式：192.168.1.199<br />
            泛解析添加方法 *.domain.com<br />
            如另加端口格式为 www.domain.com:88
          </div>
          <div class="add-bar">
            <NInput
              v-model:value="newDomain"
              type="textarea"
              :autosize="{ minRows: 2, maxRows: 4 }"
              placeholder="example.com 或 www.example.com:88"
            />
            <NButton type="primary" @click="addDomain">添加</NButton>
          </div>
          <div class="table">
            <div class="head"><span>域名</span><span>端口</span><span>操作</span></div>
            <div v-for="d in names" :key="d" class="row">
              <span class="name">{{ d }}</span>
              <span>{{ portOf(d) }}</span>
              <button type="button" class="danger" :disabled="names.length <= 1" @click="removeDomain(d)">删除</button>
            </div>
          </div>
        </template>
        <template v-else-if="tab === 'root'">
          <label>网站目录</label>
          <NInput v-model:value="root" placeholder="/www/wwwroot/example.com" />
          <p class="hint">对应 Nginx root，保存后会重载配置。</p>
        </template>
        <template v-else-if="tab === 'index'">
          <label>默认文档</label>
          <NInput v-model:value="indexDocs" placeholder="index.html index.php" />
          <p class="hint">空格分隔，靠前的优先。</p>
        </template>
        <template v-else-if="tab === 'rewrite'">
          <div class="inline">
            <span>伪静态规则</span>
            <NSelect
              v-model:value="rewritePreset"
              :options="[...REWRITE_PRESETS.map((p) => ({ label: p.label, value: p.id })), { label: '自定义', value: 'custom' }]"
              style="width: 180px"
              @update:value="onPreset"
            />
          </div>
          <NInput v-model:value="rewriteBody" type="textarea" :autosize="{ minRows: 12, maxRows: 18 }" placeholder="Nginx rewrite / location 规则" />
        </template>
        <template v-else-if="tab === 'php'">
          <label>PHP 版本</label>
          <NSelect v-model:value="phpVersion" :options="phpOptions" style="width: 200px" />
          <p class="hint">纯静态会去掉 enable-php 引用。</p>
        </template>
        <template v-else-if="tab === 'ssl'">
          <div class="ssl-box">
            <div><span>证书</span><strong :class="info?.sslCert ? 'ok' : 'warn'">{{ info?.sslCert ? '已配置' : '未部署' }}</strong></div>
            <div><span>证书路径</span><em>{{ info?.sslCert || '-' }}</em></div>
            <div class="inline">
              <span>强制 HTTPS</span>
              <NSwitch v-model:value="forceHttps" />
            </div>
            <div class="inline">
              <NButton type="primary" @click="issue">申请 / 续期证书</NButton>
            </div>
            <p class="hint">使用 acme.sh 签发 Let’s Encrypt，域名需已解析到本机。</p>
          </div>
        </template>
        <template v-else-if="tab === 'redirect'">
          <div class="inline">
            <span>强制 HTTPS</span>
            <NSwitch v-model:value="forceHttps" />
          </div>
          <p class="hint">开启后 HTTP 访问会 301 到 https://当前域名。</p>
        </template>
        <template v-else-if="tab === 'proxy'">
          <div class="add-bar">
            <NInput v-model:value="proxyPath" placeholder="路径 /api" style="width: 140px" />
            <NInput v-model:value="proxyTarget" placeholder="http://127.0.0.1:8080" />
            <NButton type="primary" @click="addProxy">添加</NButton>
          </div>
          <div class="table">
            <div class="head"><span>路径</span><span>目标</span><span>操作</span></div>
            <div v-if="!proxies.length" class="row muted">暂无反向代理</div>
            <div v-for="p in proxies" :key="p.path" class="row">
              <span class="name">{{ p.path }}</span>
              <span>{{ p.target }}</span>
              <button type="button" class="danger" @click="removeProxy(p.path)">删除</button>
            </div>
          </div>
        </template>
        <template v-else-if="tab === 'conf'">
          <p class="hint">{{ confPath || 'nginx 配置' }}</p>
          <NInput v-model:value="confText" type="textarea" :autosize="{ minRows: 16, maxRows: 22 }" class="conf" />
        </template>
        <template v-else-if="tab === 'release'">
          <SiteAutoReleasePane
            ref="releasePaneRef"
            :profile-id="profileId || ''"
            :session-id="sessionId || ''"
            :site-name="site?.name || names[0] || ''"
            :site-kind="site?.kind || 'other'"
            :remote-path="root || site?.path || ''"
            :port="site?.port || ''"
            :bt="bt"
          />
        </template>
        <template v-else-if="tab === 'release-logs'">
          <SiteReleaseLogsPane
            :profile-id="profileId || ''"
            :session-id="sessionId || ''"
            :site-name="site?.name || names[0] || ''"
            :site-kind="site?.kind || 'other'"
            :remote-path="root || site?.path || ''"
          />
        </template>
      </section>
    </div>
    <template #footer>
      <div class="footer">
        <NButton @click="emit('update:show', false)">取消</NButton>
        <NButton v-if="tab !== 'release-logs'" type="primary" :loading="saving" :disabled="loading" @click="save">
          {{ tab === 'release' ? '保存自动发版' : '保存' }}
        </NButton>
      </div>
    </template>
  </NModal>
</template>

<style scoped>
.settings { display: flex; min-height: 420px; border: 1px solid var(--xb-border); border-radius: 8px; overflow: hidden; }
.nav {
  width: 140px;
  flex-shrink: 0;
  border-right: 1px solid var(--xb-border);
  padding: 8px 0;
  background: var(--xb-bg, #fafafa);
}
.nav button {
  display: block;
  width: 100%;
  border: none;
  background: transparent;
  text-align: left;
  padding: 8px 16px;
  font-size: 13px;
  color: var(--xb-text-secondary);
  cursor: pointer;
}
.nav button.on { color: var(--xb-primary); font-weight: 600; background: var(--xb-primary-soft); }
.pane { flex: 1; padding: 16px; min-width: 0; overflow: auto; }
.add-bar { display: flex; gap: 8px; margin-bottom: 12px; align-items: flex-start; }
.table { border: 1px solid var(--xb-border); border-radius: 8px; overflow: hidden; }
.tip {
  margin-bottom: 12px;
  padding: 10px 12px;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  font-size: 12px;
  line-height: 1.7;
  color: var(--xb-text-muted);
  background: var(--xb-surface);
}
.head, .row {
  display: grid;
  grid-template-columns: 1fr minmax(90px, 1.2fr) 60px;
  gap: 8px;
  padding: 0 12px;
  min-height: 38px;
  align-items: center;
  font-size: 13px;
}
.head { background: var(--xb-surface); color: var(--xb-text-muted); border-bottom: 1px solid var(--xb-border); }
.row { border-bottom: 1px solid var(--xb-border); }
.name { color: var(--xb-primary); }
.danger { border: none; background: transparent; color: #d03050; cursor: pointer; }
.danger:disabled { opacity: 0.4; }
label { display: block; margin-bottom: 8px; font-size: 13px; color: var(--xb-text-secondary); }
.hint { margin: 10px 0 0; font-size: 12px; color: var(--xb-text-muted); }
.inline { display: flex; align-items: center; gap: 12px; margin-bottom: 10px; }
.ssl-box { display: flex; flex-direction: column; gap: 10px; font-size: 13px; }
.ssl-box em { font-style: normal; color: var(--xb-text-muted); word-break: break-all; }
.ok { color: #16a34a; }
.warn { color: #d97706; }
.muted { color: var(--xb-text-muted); }
.loading { padding: 48px; text-align: center; color: var(--xb-text-muted); }
.footer { display: flex; justify-content: flex-end; gap: 8px; }
</style>
