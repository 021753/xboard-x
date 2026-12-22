<script setup lang="ts">
import { t } from '../locale'
import { ref } from 'vue'
import { message } from 'ant-design-vue'
import { api } from '../admin/api'

const picker = ref<HTMLInputElement>()
const busy = ref(false)
const content = ref('')
const contact = ref('')
const image = ref('')
const error = ref('')
const reading = ref(false)

function choose(event: Event) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  error.value = ''
  if (!['image/jpeg', 'image/png', 'image/webp'].includes(file.type) || file.size > 5 * 1024 * 1024) {
    error.value = t('请选择 5 MB 以内的 PNG、JPEG 或 WebP 图片', 'Choose a PNG, JPEG or WebP under 5 MB')
    return
  }
  reading.value = true
  const reader = new FileReader()
  reader.onload = () => { image.value = String(reader.result) }
  reader.onerror = () => { error.value = t('图片读取失败，请重新选择', 'Could not read the image') }
  reader.onloadend = () => { reading.value = false }
  reader.readAsDataURL(file)
}

function reset() {
  content.value = contact.value = image.value = error.value = ''

}

async function submit() {
  if (busy.value || reading.value || !content.value.trim()) return
  busy.value = true
  error.value = ''
  try {
    const result = await api<{ ok: boolean }>('/api/feedback', {
      method: 'POST', auth: false,
      body: { content: content.value.trim(), contact: contact.value.trim(), image: image.value },
    })
    if (!result.ok) throw new Error(t('反馈未提交，请稍后重试', 'Please try again later'))
    reset()
    message.success(t('反馈已提交，感谢你的帮助！', 'Thanks for your feedback!'))
  } catch (err) {
    error.value = err instanceof Error ? err.message : t('提交失败，请稍后重试', 'Please try again later')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <main class="wrap feedback">
    <aside>
      <h1>{{ t('问题反馈','Feedback') }}</h1>
      <p>{{ t('发现了问题，或是有新功能想法？请告诉我们你在做什么、期待的结果，以及实际发生了什么。','Found a bug or have an idea? Tell us what you tried, what you expected and what happened.') }}</p>
      <router-link to="/docs">{{ t('查看使用文档','Read the docs') }} ↗</router-link>
      <router-link to="/community">{{ t('加入交流群','Join the community') }} ↗</router-link>
    </aside>
    <form class="feedback-form" @submit.prevent="submit">
      <label>{{ t("反馈内容", "Your feedback") }}
        <a-textarea v-model:value="content" :disabled="busy" :rows="5" :maxlength="3000" show-count
          :placeholder="t('请描述遇到的问题、操作步骤或功能建议，可附上系统和客户端版本。', 'Describe the issue or suggestion, steps, app version and OS.')" />
      </label>
      <label>{{ t("联系方式（选填）", "Contact details (optional)") }}
        <a-input v-model:value="contact" :disabled="busy" :maxlength="150" :placeholder="t('邮箱或其他联系方式，方便我们回复', 'Email or another way to reach you')" />
      </label>
      <div>
        <div v-if="image" class="attachment">
          <a-image :width="96" :src="image" :alt="t('反馈截图', 'Screenshot')" />
          <a-button type="link" danger :disabled="busy" @click="image = ''; error = ''">{{ t("移除截图", "Remove screenshot") }}</a-button>
        </div>
        <template v-else>
          <input ref="picker" type="file" hidden accept="image/png,image/jpeg,image/webp" @change="choose" />
          <a-button :disabled="busy || reading" @click="picker?.click()">{{ t("添加截图（选填）", "Add screenshot (optional)") }}</a-button>
        </template>
        <p>{{ t("可附 1 张 PNG、JPEG 或 WebP 图片，最大 5 MB。请先遮挡密码、密钥和个人信息。", "Attach one PNG, JPEG or WebP up to 5 MB. Hide passwords, keys and personal details first.") }}</p>
      </div>
      <a-alert v-if="error" type="error" :message="error" show-icon />
      <a-button type="primary" size="large" html-type="submit" :loading="busy" :disabled="!content.trim() || reading">{{ t('提交反馈','Send feedback') }}</a-button>
    </form>
  </main>
</template>

<style scoped>
.feedback{min-height:72vh;display:grid;grid-template-columns:1fr 1.65fr;gap:7%;align-items:start;padding:clamp(36px,7vw,96px) 0}
aside h1{font-size:clamp(36px,4vw,54px);letter-spacing:-.04em;margin:0}
aside p{color:var(--muted);line-height:1.9;margin:18px 0 26px}
aside a{display:block;width:fit-content;margin-top:12px;color:#087843;font-weight:600}
.feedback-form{display:grid;gap:24px;padding:clamp(20px,3vw,38px);background:white;border:1px solid #dfe8e2;border-radius:22px;box-shadow:0 12px 40px #112d2210;min-width:0}
.feedback-form button[type=submit]:enabled{background:#087843}
.feedback-form :deep(.ant-input){padding:10px 12px;font-size:16px}
@media(max-width:760px){.feedback{grid-template-columns:1fr;gap:26px}aside a{display:inline-block;margin:0 16px 0 0}}
.feedback-form label { display: grid; gap: 6px; }
.feedback-form p { margin: 8px 0 0; color: #637167; font-size: 13px; }
.attachment { display: flex; align-items: center; gap: 12px; }
</style>
