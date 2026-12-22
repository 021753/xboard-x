<script setup lang="ts">
import { computed, onActivated, onDeactivated, onUnmounted, ref } from 'vue'
import { CopyOutline, KeyOutline, RefreshOutline } from '@vicons/ionicons5'
import { NButton, NIcon, useMessage } from 'naive-ui'
import QRCode from 'qrcode'
import { generateTotp, parseOtpInput, type TotpInput } from '@/utils/totp'

const DEMO_SECRET = '7J64V3P3E77J3LKNUGSZ5QANTLRLTKVL'

const message = useMessage()
const secret = ref('')
const output = ref('')
const code = ref('')
const remaining = ref(0)
const period = ref(30)
const qrUrl = ref('')
const busy = ref(false)
const account = ref('')

let active: TotpInput | null = null
let timer = 0
let painted = ''

const spacedCode = computed(() => {
  if (!code.value) return ''
  const mid = Math.ceil(code.value.length / 2)
  return `${code.value.slice(0, mid)} ${code.value.slice(mid)}`
})

const remainRatio = computed(() => (period.value ? remaining.value / period.value : 0))

async function paint(input: TotpInput) {
  const next = await generateTotp(input)
  remaining.value = next.remaining
  period.value = next.period
  output.value = next.text
  if (next.code === painted && qrUrl.value) return
  painted = next.code
  code.value = next.code
  qrUrl.value = await QRCode.toDataURL(next.code, {
    width: 196,
    margin: 1,
    errorCorrectionLevel: 'M',
    color: { dark: '#111111', light: '#ffffff' },
  })
}

function startClock() {
  window.clearInterval(timer)
  timer = window.setInterval(() => {
    if (!active) return
    void paint(active).catch((error: unknown) => {
      window.clearInterval(timer)
      message.error(error instanceof Error ? error.message : String(error))
    })
  }, 250)
}

onActivated(() => {
  if (active) startClock()
})

onDeactivated(() => {
  window.clearInterval(timer)
})

async function submit() {
  busy.value = true
  try {
    const input = parseOtpInput(secret.value)
    active = input
    account.value = input.label
    painted = ''
    await paint(input)
    startClock()
  } catch (error) {
    message.error(error instanceof Error ? error.message : String(error))
  } finally {
    busy.value = false
  }
}

async function copyOutput() {
  const text = output.value.trim()
  if (!text) {
    message.warning('请先生成验证码')
    return
  }
  try {
    await navigator.clipboard.writeText(text)
    message.success('已复制')
  } catch {
    message.error('复制失败，请手动选择文本')
  }
}

function fillDemo() {
  secret.value = DEMO_SECRET
}

onUnmounted(() => window.clearInterval(timer))
</script>

<template>
  <div class="fa">
    <header class="off-head">
      <div>
        <h2 class="title">
          <NIcon :size="18"><KeyOutline /></NIcon>
          2FA 验证器
        </h2>
        <p>输入双重密钥，在本机生成 TOTP 验证码。密钥不会上传，验证码同时用二维码出示。</p>
      </div>
    </header>

    <div class="off-card">
      <div class="columns">
        <div class="col">
          <div class="field">
            <div class="label-row">
              <label for="fa-secret">2FA 密钥</label>
              <button type="button" class="link" @click="fillDemo">填入演示密钥</button>
            </div>
            <textarea
              id="fa-secret"
              v-model="secret"
              spellcheck="false"
              placeholder="BK5V TVQ7 D2RB..."
              @keydown.meta.enter.prevent="submit"
              @keydown.ctrl.enter.prevent="submit"
            />
          </div>
          <NButton type="primary" block :loading="busy" @click="submit">
            <template #icon><NIcon><RefreshOutline /></NIcon></template>
            提交
          </NButton>
        </div>

        <div class="col">
          <div class="field">
            <label for="fa-code">2FA 验证码</label>
            <textarea id="fa-code" :value="output" readonly placeholder="ABC | 2FA Code" />
          </div>

          <div v-if="code" class="present">
            <div class="code-side">
              <p v-if="account" class="account">{{ account }}</p>
              <strong class="digits">{{ spacedCode }}</strong>
              <p class="remain">剩余 {{ remaining }} 秒，请在倒计时结束前使用</p>
              <div class="track" role="progressbar" :aria-valuenow="remaining" :aria-valuemin="1" :aria-valuemax="period">
                <span :style="{ transform: `scaleX(${remainRatio})` }" />
              </div>
            </div>
            <figure>
              <img :src="qrUrl" :alt="`验证码 ${code} 的二维码`" width="168" height="168" />
              <figcaption>扫码得到当前验证码</figcaption>
            </figure>
          </div>
          <div v-else class="present empty">
            <span class="empty-mark" aria-hidden="true">
              <NIcon :size="22"><KeyOutline /></NIcon>
            </span>
            <p>提交密钥后，这里会显示验证码和二维码</p>
          </div>

          <NButton type="primary" block :disabled="!output" @click="copyOutput">
            <template #icon><NIcon><CopyOutline /></NIcon></template>
            复制
          </NButton>
        </div>
      </div>

      <p class="foot">
        兼容 Google Authenticator、Microsoft Authenticator 等 30 秒动态口令。也可以直接粘贴
        otpauth:// 链接。
      </p>
    </div>
  </div>
</template>

<style scoped>
.fa {
  display: flex;
  flex-direction: column;
  gap: 16px;
  flex: 1;
  width: 100%;
  min-height: 0;
  padding: 22px 26px 28px;
  overflow: auto;
}

.off-head h2 {
  margin: 0;
  font-size: 20px;
  font-weight: 600;
}

.title {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.off-head p,
.foot {
  margin: 4px 0 0;
  font-size: 13px;
  line-height: 1.6;
  color: var(--xb-text-muted);
}

.foot {
  margin: 0;
  padding-top: 4px;
  border-top: 1px solid var(--xb-border-soft);
}

.off-card {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 16px;
  min-height: 0;
  padding: 18px 20px;
  border: 1px solid var(--xb-border);
  border-radius: 12px;
  background: var(--xb-surface);
}

.columns {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  gap: 20px;
  flex: 1;
  min-height: 0;
}

.col {
  display: flex;
  flex-direction: column;
  gap: 16px;
  min-width: 0;
  min-height: 0;
}

.field {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 8px;
  min-height: 0;
}

.label-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.field label {
  font-size: 13px;
  font-weight: 600;
}

textarea {
  width: 100%;
  flex: 1;
  min-height: 120px;
  resize: none;
  padding: 12px 14px;
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  background: var(--xb-surface-inset);
  color: var(--xb-text);
  font: inherit;
  font-size: 14px;
  line-height: 1.5;
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}

textarea:focus {
  outline: 2px solid var(--xb-primary-border);
  border-color: var(--xb-text);
}

textarea[readonly] {
  cursor: text;
}

.link {
  border: 0;
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 12px;
  cursor: pointer;
  text-decoration: underline;
  text-underline-offset: 2px;
}

.link:hover {
  color: var(--xb-text);
}

.present {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 168px;
  gap: 24px;
  align-items: center;
  flex: 1;
  min-height: 180px;
  padding: 20px;
  border: 1px solid var(--xb-border);
  border-radius: 12px;
  background: var(--xb-surface-inset);
}

.present.empty {
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 12px;
  border-style: dashed;
  text-align: center;
  color: var(--xb-text-muted);
}

.empty-mark {
  display: grid;
  place-items: center;
  width: 44px;
  height: 44px;
  margin: 0 auto;
  border-radius: 12px;
  background: var(--xb-bg);
  color: var(--xb-text-secondary);
}

.present.empty p {
  margin: 0;
  font-size: 13px;
  line-height: 1.6;
}

.account {
  margin: 0 0 6px;
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.digits {
  display: block;
  font-size: 36px;
  letter-spacing: 0.08em;
  font-variant-numeric: tabular-nums;
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}

.remain {
  margin: 8px 0 10px;
  font-size: 13px;
  color: var(--xb-text-secondary);
}

.track {
  height: 6px;
  border-radius: 999px;
  background: var(--xb-border);
  overflow: hidden;
}

.track span {
  display: block;
  height: 100%;
  width: 100%;
  transform-origin: left center;
  background: var(--xb-text);
}

figure {
  margin: 0;
  text-align: center;
}

figure img {
  display: block;
  width: 168px;
  height: 168px;
  border-radius: 8px;
  background: #ffffff;
}

figcaption {
  margin-top: 6px;
  font-size: 12px;
  color: var(--xb-text-muted);
}

@media (max-width: 860px) {
  .fa {
    overflow: auto;
  }

  .columns,
  .present {
    grid-template-columns: 1fr;
  }

  .field {
    flex: none;
  }

  textarea {
    min-height: 140px;
  }

  figure img {
    margin: 0 auto;
  }
}

@media (prefers-reduced-motion: reduce) {
  .track span {
    transition: none;
  }
}
</style>
