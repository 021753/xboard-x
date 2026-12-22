<script setup lang="ts">
import { computed, onUnmounted, reactive, ref, watch } from 'vue'
import { CheckmarkOutline, CopyOutline } from '@vicons/ionicons5'
import { NIcon, useMessage } from 'naive-ui'
import {
  aesDecrypt,
  aesEncrypt,
  compactJson,
  convertTime,
  curlToFeapder,
  curlToRequests,
  decodeText,
  decodeUrl,
  diffJson,
  diffLines,
  encodeUrl,
  formatCookies,
  formatDict,
  formatHeaders,
  formatHtml,
  formatJs,
  fromBase64,
  fromHex,
  hmacSha256,
  jsonToSql,
  matchRegex,
  md5,
  parseUrlParams,
  prettyJson,
  setDiff,
  sha,
  toBase64,
  toHex,
  type DiffLine,
} from '@/utils/spiderTools'

const props = defineProps<{ tool: string }>()
const message = useMessage()
const bag = reactive<Record<string, { input: string; extra: string; right: string; flags: string; mode: string; key: string }>>({})
const output = ref('')
const error = ref('')
const diff = ref<DiffLine[]>([])
const blocks = ref<{ label: string; value: string }[]>([])
const params = ref<{ key: string; value: string }[]>([])
const sets = ref<{ onlyLeft: string[]; onlyRight: string[]; both: string[] } | null>(null)
const image = ref('')
const imageInput = ref<HTMLInputElement | null>(null)
const copied = ref('')
let timer = 0
let copiedTimer = 0

onUnmounted(() => {
  window.clearTimeout(timer)
  window.clearTimeout(copiedTimer)
})

const titles: Record<string, { title: string; hint: string; placeholder: string; second?: string }> = {
  json: { title: 'JSON格式化', hint: '格式化、压缩、排序，也能去掉一层转义。', placeholder: '{"name":"xboard","ok":true}' },
  header: { title: 'Header格式化', hint: '把请求头转成 JSON。', placeholder: 'Connection: keep-alive\nUser-Agent: Mozilla/5.0' },
  cookie: { title: 'Cookie格式化', hint: '把 Cookie 字符串转成 JSON。', placeholder: 'session=abc; theme=light' },
  dict: { title: 'Dict格式化', hint: '把 Python 字典转成 JSON。', placeholder: "{'name': 'xboard', 'ok': True, 'n': None}" },
  js: { title: 'JS格式化', hint: '给挤在一行里的 JavaScript 换行和缩进。', placeholder: 'function add(a,b){return a+b;}' },
  html: { title: 'HTML格式化', hint: '给 HTML 换行和缩进。', placeholder: '<div><p>hello</p></div>' },
  'html-render': { title: 'HTML渲染', hint: '在隔离的预览里看这段 HTML 的效果。', placeholder: '<h1>Hello</h1><p>预览</p>' },
  'curl-requests': { title: 'curl转requests', hint: '把 curl 转成 Python requests。', placeholder: "curl 'https://example.com/api' -H 'Accept: application/json'" },
  'curl-feapder': { title: 'curl转feapder', hint: '把 curl 转成 feapder.Request。', placeholder: "curl 'https://example.com/api' -H 'Accept: application/json'" },
  'json-sql': { title: 'JSON转SQL', hint: '把 JSON 对象或数组转成 INSERT 语句。', placeholder: '[{"id":1,"name":"a"}]' },
  'url-params': { title: 'url参数提取', hint: '解析链接里的查询参数。', placeholder: 'https://example.com/search?q=xboard&page=1' },
  'url-encode': { title: 'url编码', hint: '按 encodeURIComponent 编码。', placeholder: '你好 world' },
  'url-decode': { title: 'url解码', hint: '解码百分号编码。', placeholder: '%E4%BD%A0%E5%A5%BD' },
  'json-diff': { title: 'JSON对比', hint: '先按键名排序，再对比两边的差异。', placeholder: '{"b":1,"a":2}', second: '{"a":2,"c":3}' },
  'text-diff': { title: '文本对比', hint: '按行对比两段文本。', placeholder: '第一行\n第二行', second: '第一行\n改过的第二行' },
  'set-diff': { title: '字符串差集', hint: '每行一条，计算只在左边、只在右边和两边都有的内容。', placeholder: '苹果\n香蕉', second: '香蕉\n橙子' },
  'text-decode': { title: '文本解码', hint: '尝试 URL、Unicode、Hex、HTML 实体和 Base64。', placeholder: '\\u4f60\\u597d' },
  regex: { title: '正则校验', hint: '用正则找出文本里的匹配。', placeholder: '订单 A12 和 B7' },
  time: { title: '时间转换', hint: '时间戳和日期互转。10 位按秒，13 位按毫秒。', placeholder: '1700000000' },
  crypto: { title: '加解密', hint: '编码、摘要、HMAC 和 AES。AES 密钥会先做 SHA-256，密文格式是 向量:内容。', placeholder: 'hello xboard' },
  b64img: { title: 'Base64转图片', hint: '粘贴 Base64 或选择图片。', placeholder: 'data:image/png;base64,...' },
  code: { title: '代码分享', hint: '整理一段代码并复制。内容只留在这台设备上。', placeholder: 'print("hello")' },
}

const meta = computed(() => titles[props.tool])
const slot = computed(() => {
  if (!bag[props.tool]) {
    bag[props.tool] = {
      input: '',
      extra: props.tool === 'json-sql' ? 'data_table' : props.tool === 'regex' ? '\\w+\\d+' : '',
      right: '',
      flags: 'g',
      mode: 'Base64',
      key: '',
    }
  }
  return bag[props.tool]
})
const paired = computed(() => props.tool === 'json-diff' || props.tool === 'text-diff' || props.tool === 'set-diff')
const hasResult = computed(() => Boolean(output.value || diff.value.length || blocks.value.length || sets.value || image.value))

function fail(reason: unknown) {
  error.value = reason instanceof Error ? reason.message : String(reason)
  output.value = ''
  diff.value = []
  blocks.value = []
  params.value = []
  sets.value = null
}

function show(text: string) {
  error.value = ''
  output.value = text
  diff.value = []
  blocks.value = []
  params.value = []
  sets.value = null
  image.value = ''
}

async function run() {
  const current = slot.value
  try {
    if (props.tool === 'json') show(prettyJson(current.input || '{}', 2))
    else if (props.tool === 'header') show(formatHeaders(current.input))
    else if (props.tool === 'cookie') show(formatCookies(current.input))
    else if (props.tool === 'dict') show(formatDict(current.input))
    else if (props.tool === 'js') show(formatJs(current.input))
    else if (props.tool === 'html') show(formatHtml(current.input))
    else if (props.tool === 'curl-requests') show(curlToRequests(current.input))
    else if (props.tool === 'curl-feapder') show(curlToFeapder(current.input))
    else if (props.tool === 'json-sql') show(jsonToSql(current.input, current.extra))
    else if (props.tool === 'url-params') {
      const parsed = parseUrlParams(current.input)
      show(parsed.json)
      params.value = parsed.params
    } else if (props.tool === 'url-encode') show(encodeUrl(current.input))
    else if (props.tool === 'url-decode') show(decodeUrl(current.input))
    else if (props.tool === 'json-diff') {
      diff.value = diffJson(current.input, current.right)
      error.value = ''
      output.value = ''
    } else if (props.tool === 'text-diff') {
      diff.value = diffLines(current.input, current.right)
      error.value = ''
      output.value = ''
    } else if (props.tool === 'set-diff') {
      sets.value = setDiff(current.input, current.right)
      error.value = ''
      output.value = ''
    } else if (props.tool === 'text-decode') {
      blocks.value = decodeText(current.input)
      error.value = ''
      output.value = ''
    } else if (props.tool === 'regex') {
      const found = matchRegex(current.extra || '.+', current.flags, current.input)
      blocks.value = found.map((item, index) => ({
        label: `#${index + 1} @${item.index}`,
        value: item.groups.length ? `${item.text}    分组: ${item.groups.join(' | ')}` : item.text,
      }))
      if (!found.length) throw new Error('没有匹配')
      error.value = ''
      output.value = ''
    } else if (props.tool === 'time') {
      blocks.value = convertTime(current.input || String(Date.now()))
      error.value = ''
      output.value = ''
    } else if (props.tool === 'crypto') show(await runCrypto(current))
    else if (props.tool === 'b64img') image.value = imageSrc(current.input)
    else if (props.tool === 'code') show(current.input)
    else if (props.tool === 'html-render') {
      error.value = ''
      output.value = ''
    }
  } catch (reason) {
    fail(reason)
  }
}

async function runCrypto(current: { input: string; mode: string; key: string }) {
  const text = current.input
  if (current.mode === 'Base64') return toBase64(text)
  if (current.mode === 'Base64解码') return fromBase64(text)
  if (current.mode === 'URL编码') return encodeUrl(text)
  if (current.mode === 'URL解码') return decodeUrl(text)
  if (current.mode === 'Hex编码') return toHex(text)
  if (current.mode === 'Hex解码') return fromHex(text)
  if (current.mode === 'MD5') return md5(text)
  if (current.mode === 'SHA1') return sha(text, 'SHA-1')
  if (current.mode === 'SHA256') return sha(text, 'SHA-256')
  if (current.mode === 'SHA384') return sha(text, 'SHA-384')
  if (current.mode === 'SHA512') return sha(text, 'SHA-512')
  if (current.mode === 'HMAC-SHA256') return hmacSha256(text, current.key)
  if (current.mode === 'AES加密') return aesEncrypt(text, current.key)
  if (current.mode === 'AES解密') return aesDecrypt(text, current.key)
  throw new Error('不支持的算法')
}

function imageSrc(input: string) {
  const text = input.trim()
  if (!text) return ''
  if (text.startsWith('data:image/')) return text
  return `data:image/png;base64,${text.replace(/\s/g, '')}`
}

function schedule() {
  window.clearTimeout(timer)
  timer = window.setTimeout(() => void run(), 160)
}

function sortJson() {
  try {
    show(prettyJson(slot.value.input, 2, true))
  } catch (reason) {
    fail(reason)
  }
}

function compressJson() {
  try {
    show(compactJson(slot.value.input))
  } catch (reason) {
    fail(reason)
  }
}

function diffText() {
  return diff.value.map((line) => `${line.type === 'add' ? '+ ' : line.type === 'del' ? '- ' : '  '}${line.text}`).join('\n')
}

function setsText() {
  if (!sets.value) return ''
  return [`只在左边\n${sets.value.onlyLeft.join('\n')}`, `只在右边\n${sets.value.onlyRight.join('\n')}`, `两边都有\n${sets.value.both.join('\n')}`].join('\n\n')
}

async function copyText(text: string, key: string) {
  if (!text.trim()) return
  try {
    await navigator.clipboard.writeText(text)
    copied.value = key
    window.clearTimeout(copiedTimer)
    copiedTimer = window.setTimeout(() => {
      if (copied.value === key) copied.value = ''
    }, 1400)
  } catch (reason) {
    message.error(String(reason))
  }
}

function copyOut() {
  void copyText(output.value || blocks.value.map((item) => `${item.label}\n${item.value}`).join('\n\n') || diffText() || setsText(), 'all')
}

function onImage(event: Event) {
  const file = (event.target as HTMLInputElement).files?.[0]
  ;(event.target as HTMLInputElement).value = ''
  if (!file) return
  const reader = new FileReader()
  reader.onload = () => {
    slot.value.input = String(reader.result || '')
    image.value = slot.value.input
  }
  reader.readAsDataURL(file)
}

watch(() => props.tool, () => {
  output.value = ''
  error.value = ''
  diff.value = []
  blocks.value = []
  params.value = []
  sets.value = null
  image.value = ''
  if (slot.value.input || slot.value.right) void run()
})
</script>

<template>
  <div class="work">
    <header>
      <div>
        <h2>{{ meta.title }}</h2>
        <p>{{ meta.hint }}</p>
      </div>
      <button v-if="hasResult" type="button" class="copy-main" @click="copyOut">
        <NIcon :size="14"><CheckmarkOutline v-if="copied === 'all'" /><CopyOutline v-else /></NIcon>
        {{ copied === 'all' ? '已复制' : '复制结果' }}
      </button>
    </header>

    <div class="actions">
      <template v-if="tool === 'json'">
        <button type="button" @click="run">格式化</button>
        <button type="button" @click="compressJson">压缩</button>
        <button type="button" @click="sortJson">排序</button>
      </template>
      <template v-else-if="tool === 'json-sql'">
        <input v-model="slot.extra" class="mini" placeholder="表名" @input="schedule" />
        <button type="button" @click="run">生成 SQL</button>
      </template>
      <template v-else-if="tool === 'regex'">
        <input v-model="slot.extra" class="mini grow" placeholder="正则" @input="schedule" />
        <input v-model="slot.flags" class="mini flag" placeholder="flags" @input="schedule" />
        <button type="button" @click="run">校验</button>
      </template>
      <template v-else-if="tool === 'crypto'">
        <select v-model="slot.mode" @change="run">
          <option>Base64</option>
          <option>Base64解码</option>
          <option>URL编码</option>
          <option>URL解码</option>
          <option>Hex编码</option>
          <option>Hex解码</option>
          <option>MD5</option>
          <option>SHA1</option>
          <option>SHA256</option>
          <option>SHA384</option>
          <option>SHA512</option>
          <option>HMAC-SHA256</option>
          <option>AES加密</option>
          <option>AES解密</option>
        </select>
        <input v-if="slot.mode.startsWith('AES') || slot.mode.startsWith('HMAC')" v-model="slot.key" class="mini grow" placeholder="密钥" @input="schedule" />
        <button type="button" @click="run">{{ slot.mode.includes('解密') ? '解密' : '计算' }}</button>
      </template>
      <template v-else-if="tool === 'b64img'">
        <button type="button" @click="imageInput?.click()">选择图片</button>
        <button type="button" @click="run">显示图片</button>
      </template>
      <template v-else-if="tool === 'time'">
        <button type="button" @click="slot.input = String(Date.now()); run()">现在</button>
        <button type="button" @click="run">转换</button>
      </template>
      <button v-else-if="tool !== 'html-render'" type="button" @click="run">运行</button>
    </div>

    <div class="grids" :class="{ pair: paired }">
      <label class="field">
        <span>{{ paired ? '左边' : '输入' }}</span>
        <textarea v-model="slot.input" :placeholder="meta.placeholder" @input="schedule" />
      </label>
      <label v-if="paired" class="field">
        <span>右边</span>
        <textarea v-model="slot.right" :placeholder="meta.second" @input="schedule" />
      </label>
    </div>

    <p v-if="error" class="err">{{ error }}</p>
    <iframe v-if="tool === 'html-render'" class="preview" sandbox="allow-scripts" :srcdoc="slot.input" />
    <div v-if="tool === 'b64img' && image" class="code-card shot-card">
      <div class="code-bar">
        <span>图片</span>
        <button type="button" @click="copyText(slot.input, 'img')">
          <NIcon :size="13"><CheckmarkOutline v-if="copied === 'img'" /><CopyOutline v-else /></NIcon>
          {{ copied === 'img' ? '已复制' : '复制 Base64' }}
        </button>
      </div>
      <img class="shot" :src="image" alt="" />
    </div>
    <section v-if="output" class="code-card">
      <div class="code-bar">
        <span>输出</span>
        <button type="button" @click="copyText(output, 'out')">
          <NIcon :size="13"><CheckmarkOutline v-if="copied === 'out'" /><CopyOutline v-else /></NIcon>
          {{ copied === 'out' ? '已复制' : '复制' }}
        </button>
      </div>
      <pre class="out">{{ output }}</pre>
    </section>
    <section v-if="diff.length" class="code-card">
      <div class="code-bar">
        <span>差异</span>
        <button type="button" @click="copyText(diffText(), 'diff')">
          <NIcon :size="13"><CheckmarkOutline v-if="copied === 'diff'" /><CopyOutline v-else /></NIcon>
          {{ copied === 'diff' ? '已复制' : '复制' }}
        </button>
      </div>
      <div class="diff">
        <div v-for="(line, index) in diff" :key="index" :class="line.type">{{ line.type === 'add' ? '+ ' : line.type === 'del' ? '- ' : '  ' }}{{ line.text }}</div>
      </div>
    </section>
    <div v-if="blocks.length" class="blocks">
      <article v-for="(item, index) in blocks" :key="item.label" class="code-card">
        <div class="code-bar">
          <span>{{ item.label }}</span>
          <button type="button" @click="copyText(item.value, `block-${index}`)">
            <NIcon :size="13"><CheckmarkOutline v-if="copied === `block-${index}`" /><CopyOutline v-else /></NIcon>
            {{ copied === `block-${index}` ? '已复制' : '复制' }}
          </button>
        </div>
        <pre>{{ item.value }}</pre>
      </article>
    </div>
    <table v-if="params.length">
      <thead><tr><th>参数</th><th>值</th></tr></thead>
      <tbody>
        <tr v-for="item in params" :key="item.key + item.value">
          <td>{{ item.key }}</td>
          <td>
            {{ item.value }}
            <button type="button" class="cell-copy" @click="copyText(item.value, item.key)">复制</button>
          </td>
        </tr>
      </tbody>
    </table>
    <div v-if="sets" class="sets">
      <article class="code-card">
        <div class="code-bar"><span>只在左边</span><button type="button" @click="copyText(sets.onlyLeft.join('\n'), 'left')">{{ copied === 'left' ? '已复制' : '复制' }}</button></div>
        <pre>{{ sets.onlyLeft.join('\n') || '无' }}</pre>
      </article>
      <article class="code-card">
        <div class="code-bar"><span>只在右边</span><button type="button" @click="copyText(sets.onlyRight.join('\n'), 'right')">{{ copied === 'right' ? '已复制' : '复制' }}</button></div>
        <pre>{{ sets.onlyRight.join('\n') || '无' }}</pre>
      </article>
      <article class="code-card">
        <div class="code-bar"><span>两边都有</span><button type="button" @click="copyText(sets.both.join('\n'), 'both')">{{ copied === 'both' ? '已复制' : '复制' }}</button></div>
        <pre>{{ sets.both.join('\n') || '无' }}</pre>
      </article>
    </div>
    <input ref="imageInput" class="file" type="file" accept="image/*" @change="onImage" />
  </div>
</template>

<style scoped>
.work {
  height: 100%;
  min-height: 0;
  overflow: auto;
  padding: 18px 22px 24px;
}

header {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  align-items: flex-start;
}

h2 {
  margin: 0;
  font-size: 18px;
}

header p,
.err {
  margin: 4px 0 0;
  font-size: 13px;
  color: var(--xb-text-muted);
}

.err {
  color: #e11d48;
}

.copy-main,
.actions button,
select,
.mini {
  height: 30px;
  border: 1px solid var(--xb-border-soft);
  border-radius: 8px;
  background: var(--xb-surface);
  color: var(--xb-text);
  font-size: 12px;
}

.copy-main,
.actions button {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 0 10px;
  cursor: pointer;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin: 14px 0;
}

.mini {
  width: 140px;
  padding: 0 8px;
}

.mini.grow {
  width: 220px;
}

.mini.flag {
  width: 72px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
}

.field span {
  font-size: 12px;
  color: var(--xb-text-muted);
}

.grids {
  display: grid;
  gap: 10px;
}

.grids.pair {
  grid-template-columns: 1fr 1fr;
}

textarea {
  border: 1px solid var(--xb-border-soft);
  border-radius: 8px;
  background: var(--xb-surface);
  color: var(--xb-text);
  font: 13px/1.6 ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
}

.code-card {
  margin-top: 14px;
  border-radius: 10px;
  overflow: hidden;
  background: #171717;
  color: #f5f5f5;
}

.code-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  min-height: 36px;
  padding: 0 10px 0 14px;
  background: #111;
  color: #a3a3a3;
  font-size: 12px;
}

.code-bar button,
.cell-copy {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 24px;
  padding: 0 8px;
  border: 0;
  border-radius: 6px;
  background: #2a2a2a;
  color: #fff;
  font-size: 12px;
  cursor: pointer;
}

.code-bar button:hover,
.cell-copy:hover {
  background: #3a3a3a;
}

.out,
.diff,
.code-card pre {
  margin: 0;
  padding: 14px 16px 16px;
  background: transparent;
  color: #f4f4f5;
  border: 0;
  border-radius: 0;
  font: 13px/1.7 ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  white-space: pre;
  overflow: auto;
}

textarea {
  width: 100%;
  min-height: 140px;
  padding: 10px 12px;
  resize: vertical;
}

.blocks,
.sets,
table,
.preview {
  margin-top: 12px;
}

.diff div {
  padding: 0 16px;
  white-space: pre;
}

.diff div:first-child {
  padding-top: 12px;
}

.diff div:last-child {
  padding-bottom: 14px;
}

.diff .add {
  background: rgba(34, 197, 94, 0.14);
}

.diff .del {
  background: rgba(225, 29, 72, 0.1);
}

.blocks,
.sets {
  display: grid;
  gap: 10px;
}

.sets {
  grid-template-columns: repeat(3, 1fr);
}

.blocks .code-card,
.sets .code-card {
  margin-top: 0;
  min-width: 0;
}

.blocks strong,
.sets strong {
  display: block;
  margin-bottom: 6px;
  font-size: 12px;
}

table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
}

td,
th {
  border-bottom: 1px solid var(--xb-border-soft);
  padding: 8px 6px;
  text-align: left;
}

.preview {
  width: 100%;
  min-height: 180px;
  border: 1px solid var(--xb-border-soft);
  border-radius: 8px;
  background: white;
}

.shot {
  display: block;
  width: auto;
  max-width: calc(100% - 24px);
  margin: 12px;
  border-radius: 6px;
}

.file {
  display: none;
}

@media (max-width: 760px) {
  .grids.pair,
  .sets {
    grid-template-columns: 1fr;
  }
}
</style>
