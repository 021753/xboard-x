<script setup lang="ts">
import { reactive, ref, watch } from 'vue'
import { message } from 'ant-design-vue'
import { api } from '../admin/api'

export interface FeishuConfig {
  webhookUrl: string
  notifyOrder: boolean
  notifyRegister: boolean
}

const props = defineProps<{ open: boolean }>()
const emit = defineEmits<{
  'update:open': [value: boolean]
  updated: [config: FeishuConfig]
}>()

const loading = ref(false)
const saving = ref(false)
const testing = ref(false)
const errText = ref('')
const form = reactive<FeishuConfig>({
  webhookUrl: '',
  notifyOrder: true,
  notifyRegister: true,
})

async function loadConfig() {
  loading.value = true
  errText.value = ''
  try {
    const res = await api<{ config: FeishuConfig }>('/api/admin/notify-config')
    form.webhookUrl = res.config.webhookUrl || ''
    form.notifyOrder = Boolean(res.config.notifyOrder)
    form.notifyRegister = Boolean(res.config.notifyRegister)
  } catch (err) {
    errText.value = err instanceof Error ? err.message : '加载飞书推送配置失败'
  } finally {
    loading.value = false
  }
}

watch(
  () => props.open,
  (val) => {
    if (val) void loadConfig()
  },
)

async function save() {
  saving.value = true
  errText.value = ''
  try {
    const res = await api<{ config: FeishuConfig }>('/api/admin/notify-config', {
      method: 'PUT',
      body: {
        webhookUrl: form.webhookUrl.trim(),
        notifyOrder: form.notifyOrder,
        notifyRegister: form.notifyRegister,
      },
    })
    emit('updated', res.config)
    emit('update:open', false)
    message.success('飞书推送配置已保存')
  } catch (err) {
    errText.value = err instanceof Error ? err.message : '保存失败'
  } finally {
    saving.value = false
  }
}

async function sendTest() {
  if (!form.webhookUrl.trim()) {
    message.warning('请先填写飞书 Webhook 链接')
    return
  }
  testing.value = true
  errText.value = ''
  try {
    await api('/api/admin/notify-config/test', {
      method: 'POST',
      body: { webhookUrl: form.webhookUrl.trim() },
    })
    message.success('测试消息已发送到飞书群')
  } catch (err) {
    errText.value = err instanceof Error ? err.message : '发送测试失败'
  } finally {
    testing.value = false
  }
}
</script>

<template>
  <a-modal
    :open="open"
    title="飞书群推送设置"
    width="560px"
    @update:open="emit('update:open', $event)"
  >
    <a-alert v-if="errText" :message="errText" type="error" show-icon style="margin-bottom: 14px" />
    <a-spin :spinning="loading">
      <a-form layout="vertical">
        <a-form-item label="飞书群机器人 Webhook 地址">
          <a-input
            v-model:value="form.webhookUrl"
            placeholder="https://open.feishu.cn/open-apis/bot/v2/hook/..."
            allow-clear
          />
        </a-form-item>
        <a-form-item label="推送开关">
          <div class="feishu-switch-list">
            <div class="feishu-switch-item">
              <div>
                <strong>用户注册推送</strong>
                <p>新用户完成注册时，立即推送账号、设备与地区信息到飞书群</p>
              </div>
              <a-switch v-model:checked="form.notifyRegister" />
            </div>
            <div class="feishu-switch-item">
              <div>
                <strong>订单支付完成推送</strong>
                <p>用户下单并支付完成后，自动推送订单号、套餐、金额与激活码到飞书群</p>
              </div>
              <a-switch v-model:checked="form.notifyOrder" />
            </div>
          </div>
        </a-form-item>
      </a-form>
    </a-spin>
    <template #footer>
      <div style="display: flex; justify-content: space-between; align-items: center">
        <a-button :loading="testing" @click="sendTest">发送测试消息</a-button>
        <a-space>
          <a-button @click="emit('update:open', false)">取消</a-button>
          <a-button type="primary" :loading="saving" @click="save">保存配置</a-button>
        </a-space>
      </div>
    </template>
  </a-modal>
</template>

<style scoped>
.feishu-switch-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.feishu-switch-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 12px 14px;
  border: 1px solid #f0f0f0;
  border-radius: 8px;
  background: #fafafa;
}
.feishu-switch-item strong {
  display: block;
  font-size: 13.5px;
  color: #111827;
}
.feishu-switch-item p {
  margin: 2px 0 0;
  font-size: 12px;
  color: #6b7280;
}
</style>
