<script setup lang="ts">
import { computed, ref } from 'vue'
import OpsEmpty from '@/components/ftp/OpsEmpty.vue'
import { NButton, NCheckbox, NInput, NModal, NSelect } from 'naive-ui'
import type { RemoteCert, RemoteSite } from '@/utils/remoteSites'
import type { AcmeIssueMode } from '@/utils/acmeSsl'

const props = defineProps<{
  certs: RemoteCert[]
  sites: RemoteSite[]
  loading: boolean
  connected: boolean
  busy: boolean
}>()

const emit = defineEmits<{
  refresh: []
  openPath: [path: string]
  issue: [payload: { domains: string[]; mode: AcmeIssueMode; webroot: string; email: string; force: boolean; ecc: boolean; deploy: boolean }]
  renew: [domain: string, force: boolean]
  renewAll: []
  deploy: [domain: string]
  logs: []
}>()

const query = ref('')
const showIssue = ref(false)
const form = ref(emptyIssue())

const uniqueCerts = computed(() => {
  const map = new Map<string, RemoteCert>()
  for (const item of props.certs) {
    const key = (item.domain && item.domain !== '-' ? item.domain : item.name).toLowerCase()
    const prev = map.get(key)
    if (!prev) {
      map.set(key, item)
      continue
    }
    const betterCert = item.path.includes('/vhost/cert/') && !prev.path.includes('/vhost/cert/')
    const betterBind = item.usedBy && item.usedBy !== '-' && (!prev.usedBy || prev.usedBy === '-')
    if (betterCert || betterBind) map.set(key, item)
  }
  return [...map.values()]
})

const filtered = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return uniqueCerts.value
  return uniqueCerts.value.filter((c) => `${c.name} ${c.domain} ${c.issuer} ${c.usedBy} ${c.path}`.toLowerCase().includes(q))
})

const siteOptions = computed(() =>
  props.sites.map((s) => ({ label: `${s.name}  ${s.path}`, value: s.name })),
)

function emptyIssue() {
  return {
    site: '',
    domains: '',
    mode: 'nginx' as AcmeIssueMode,
    webroot: '/www/wwwroot',
    email: '',
    force: false,
    ecc: true,
    deploy: true,
  }
}

function onPickSite(name: string | number) {
  const site = props.sites.find((s) => s.name === String(name))
  if (!site) return
  form.value.domains = site.name
  form.value.webroot = site.path || `/www/wwwroot/${site.name}`
}

function openIssue() {
  form.value = emptyIssue()
  showIssue.value = true
}

function submitIssue() {
  const domains = form.value.domains
    .split(/[\s,]+/)
    .map((s) => s.trim().replace(/^https?:\/\//, '').replace(/\/.*$/, ''))
    .filter(Boolean)
  if (!domains.length) return
  showIssue.value = false
  emit('issue', {
    domains,
    mode: form.value.mode,
    webroot: form.value.webroot.trim() || `/www/wwwroot/${domains[0]}`,
    email: form.value.email.trim(),
    force: form.value.force,
    ecc: form.value.ecc,
    deploy: form.value.deploy,
  })
}

function domainOf(item: RemoteCert) {
  return item.domain && item.domain !== '-' ? item.domain : item.name
}

function remainText(days: number) {
  if (days < 0) return '已过期'
  return `${days} 天`
}

function tone(days: number) {
  if (days < 0) return 'bad'
  if (days <= 14) return 'bad'
  if (days <= 30) return 'warn'
  return 'ok'
}

function shortPath(path: string) {
  const parts = path.split('/').filter(Boolean)
  if (parts.length <= 4) return path
  return `…/${parts.slice(-3).join('/')}`
}

function displayName(item: RemoteCert) {
  return item.domain && item.domain !== '-' ? item.domain : item.name
}
</script>

<template>
  <div class="ssl-panel">
    <OpsEmpty v-if="!connected" kind="ssl" title="SSL 证书" description="双击左侧连接，查看证书有效期、申请和续期" />
    <template v-else>
      <div class="cert-summary">
        <strong>SSL 证书</strong>
        <span>共 {{ uniqueCerts.length }} 张</span>
        <span class="warn">30 天内到期 {{ uniqueCerts.filter(c => c.days >= 0 && c.days <= 30).length }}</span>
        <span class="bad">已过期 {{ uniqueCerts.filter(c => c.days < 0).length }}</span>
      </div>
      <div class="ssl-toolbar">
        <NButton size="small" type="primary" :disabled="busy" @click="openIssue">申请证书</NButton>
        <NButton size="small" :disabled="busy" @click="emit('renewAll')">全部续期</NButton>
        <NButton size="small" :disabled="busy" @click="emit('logs')">任务日志</NButton>
        <NButton size="small" :loading="loading" @click="emit('refresh')">刷新</NButton>
        <span class="meta">acme.sh · Let’s Encrypt · 申请后自动部署 Nginx</span>
        <div class="spacer" />
        <NInput v-model:value="query" size="small" clearable placeholder="搜索域名或签发者" style="width: 220px" />
      </div>
      <div class="ssl-table">
        <div class="ssl-head">
          <span>域名</span>
          <span>签发者</span>
          <span>到期时间</span>
          <span>剩余</span>
          <span>绑定站点</span>
          <span>证书路径</span>
          <span>操作</span>
        </div>
        <div v-if="loading && !certs.length" class="empty-hint compact">正在扫描证书…</div>
        <div v-else-if="!filtered.length" class="empty-hint compact">{{ query.trim() ? '没有匹配的证书' : '暂无证书，点击「申请证书」签发 Let’s Encrypt 证书' }}</div>
        <div v-for="item in filtered" :key="item.path + item.name" class="ssl-row">
          <button type="button" class="name" :title="displayName(item)" @click="emit('openPath', item.path.replace(/\/[^/]+$/, ''))">{{ displayName(item) }}</button>
          <span class="muted" :title="item.issuer">{{ item.issuer || '-' }}</span>
          <span class="mono">{{ item.end || '-' }}</span>
          <span class="remain" :class="tone(item.days)">{{ remainText(item.days) }}</span>
          <span class="muted" :title="item.usedBy">{{ item.usedBy || '-' }}</span>
          <button type="button" class="path" :title="item.path" @click="emit('openPath', item.path.replace(/\/[^/]+$/, ''))">{{ shortPath(item.path) }}</button>
          <span class="ops">
            <button type="button" :disabled="busy" @click="emit('renew', domainOf(item), false)">续期</button>
            <button type="button" :disabled="busy" @click="emit('renew', domainOf(item), true)">强制续期</button>
            <button type="button" :disabled="busy" @click="emit('deploy', domainOf(item))">部署</button>
          </span>
        </div>
      </div>
      <div class="ssl-foot">共 {{ filtered.length }} 张证书</div>
    </template>

    <NModal v-model:show="showIssue" preset="card" title="申请 SSL 证书" style="width: 640px">
      <div class="issue-form">
        <div class="row">
          <label>选择站点</label>
          <NSelect
            v-model:value="form.site"
            :options="siteOptions"
            clearable
            filterable
            placeholder="可从网站部署里选站点自动填域名和目录"
            @update:value="onPickSite"
          />
        </div>
        <div class="row">
          <label class="req">域名</label>
          <NInput
            v-model:value="form.domains"
            type="textarea"
            :autosize="{ minRows: 3, maxRows: 6 }"
            placeholder="每行或空格分隔，例如：&#10;example.com&#10;www.example.com"
          />
        </div>
        <div class="row">
          <label>验证方式</label>
          <NSelect
            v-model:value="form.mode"
            :options="[
              { label: 'Nginx 模式（推荐）', value: 'nginx' },
              { label: '网站目录 webroot', value: 'webroot' },
              { label: '独立 80 端口', value: 'standalone' },
            ]"
          />
        </div>
        <div v-if="form.mode === 'webroot'" class="row">
          <label class="req">网站目录</label>
          <NInput v-model:value="form.webroot" placeholder="/www/wwwroot/example.com" />
        </div>
        <div class="row">
          <label>账户邮箱</label>
          <NInput v-model:value="form.email" placeholder="首次安装 acme.sh 使用，可空" />
        </div>
        <div class="checks">
          <NCheckbox v-model:checked="form.ecc">ECC 证书</NCheckbox>
          <NCheckbox v-model:checked="form.deploy">申请成功后部署到 Nginx</NCheckbox>
          <NCheckbox v-model:checked="form.force">强制重新申请</NCheckbox>
        </div>
        <ul class="tips">
          <li>使用服务器上的 acme.sh 向 Let’s Encrypt 申请，没有会自动安装</li>
          <li>Nginx 模式会临时改配置完成 HTTP-01 验证，域名需已解析到这台机器</li>
          <li>部署会写入 /www/server/panel/vhost/cert 或 /etc/nginx/ssl 并 reload</li>
        </ul>
      </div>
      <template #footer>
        <div class="modal-actions">
          <NButton @click="showIssue = false">取消</NButton>
          <NButton type="primary" :disabled="!form.domains.trim()" @click="submitIssue">开始申请</NButton>
        </div>
      </template>
    </NModal>
  </div>
</template>

<style scoped>
.ssl-panel {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 12px 16px;
  overflow: hidden;
}
.cert-summary { display: flex; flex-wrap: wrap; align-items: center; gap: 16px; margin: 2px 0 12px; font-size: 12px; }
.cert-summary strong { font-size: 14px; }
.ssl-row:hover { background: var(--xb-surface-inset); }
.ssl-head, .ssl-row { min-width: 910px; }
.ssl-toolbar { display: flex; align-items: center; gap: 8px; margin-bottom: 10px; flex-wrap: wrap; }
.spacer { flex: 1; }
.meta { font-size: 12px; color: var(--xb-text-muted); }
.empty-hint {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--xb-text-muted);
  font-size: 13px;
  text-align: center;
  padding: 24px;
}
.ssl-table {
  flex: 1;
  min-height: 0;
  overflow: auto;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
}
.ssl-head,
.ssl-row {
  display: grid;
  grid-template-columns: minmax(140px, 1.3fr) 110px 108px 72px minmax(100px, 0.9fr) minmax(140px, 1.1fr) 156px;
  gap: 10px;
  align-items: center;
  padding: 0 12px;
  min-height: 40px;
  font-size: 12px;
}
.ssl-head {
  position: sticky;
  top: 0;
  background: var(--xb-surface-inset);
  color: var(--xb-text-secondary);
  font-weight: 600;
  min-height: 35px;
  border-bottom: 1px solid var(--xb-border);
  z-index: 1;
}
.ssl-row { border-bottom: 1px solid var(--xb-border); }
.ssl-row:last-child { border-bottom: none; }
.ssl-row:hover { background: rgba(0, 0, 0, 0.025); }
.name, .path {
  border: none;
  background: transparent;
  text-align: left;
  color: var(--xb-primary);
  cursor: pointer;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}
.mono { font-variant-numeric: tabular-nums; white-space: nowrap; }
.remain {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 52px;
  height: 22px;
  padding: 0 8px;
  border-radius: 999px;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  background: rgba(22, 163, 74, 0.08);
}
.remain.warn { background: rgba(217, 119, 6, 0.1); }
.remain.bad { background: rgba(220, 38, 38, 0.1); }
.ops { display: flex; gap: 10px; white-space: nowrap; }
.ops button {
  border: none;
  background: transparent;
  color: var(--xb-primary);
  cursor: pointer;
  padding: 0;
  font-size: 12px;
}
.ops button:disabled { opacity: 0.45; cursor: default; }
.muted {
  color: var(--xb-text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}
.ok { color: #16a34a; }
.warn { color: #d97706; }
.bad { color: #dc2626; }
.empty-hint.compact { min-height: 160px; flex: none; }
.ssl-foot {
  flex-shrink: 0;
  padding-top: 8px;
  font-size: 12px;
  color: var(--xb-text-muted);
}
.issue-form { display: flex; flex-direction: column; gap: 12px; }
.row { display: grid; grid-template-columns: 88px 1fr; gap: 12px; align-items: start; }
.row label { padding-top: 6px; font-size: 13px; color: var(--xb-text-secondary); text-align: right; }
.row label.req::before { content: '* '; color: #d03050; }
.checks { display: flex; flex-wrap: wrap; gap: 16px; padding-left: 100px; }
.tips { margin: 0; padding-left: 118px; color: var(--xb-text-muted); font-size: 12px; line-height: 1.7; }
.modal-actions { display: flex; justify-content: flex-end; gap: 8px; }
</style>
