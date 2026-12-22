<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { NButton, NForm, NFormItem, NInput, NInputNumber, NModal, NSelect, useMessage } from 'naive-ui'
import { api, type RedisCfg, type RedisKeySpec } from '@/api'

const props = defineProps<{
  show: boolean
  cfg: RedisCfg | null
}>()

const emit = defineEmits<{
  'update:show': [value: boolean]
  created: [key: string]
}>()

const message = useMessage()
const saving = ref(false)
const keyName = ref('')
const keyType = ref('string')
const ttl = ref<number | null>(null)
const stringValue = ref('')
const hashText = ref('field1,value1')
const listText = ref('item1\nitem2')
const setText = ref('member1\nmember2')
const zsetText = ref('member1,1\nmember2,2')

const typeOptions = [
  { label: 'String', value: 'string' },
  { label: 'Hash', value: 'hash' },
  { label: 'List', value: 'list' },
  { label: 'Set', value: 'set' },
  { label: 'Sorted Set', value: 'zset' },
]

const show = computed({
  get: () => props.show,
  set: (v: boolean) => emit('update:show', v),
})

watch(
  () => props.show,
  (open) => {
    if (!open) return
    keyName.value = ''
    keyType.value = 'string'
    ttl.value = null
    stringValue.value = ''
    hashText.value = 'field1,value1'
    listText.value = 'item1\nitem2'
    setText.value = 'member1\nmember2'
    zsetText.value = 'member1,1\nmember2,2'
  },
)

function lines(text: string) {
  return text
    .split(/\r?\n/)
    .map((s) => s.trim())
    .filter(Boolean)
}

function buildSpec(): RedisKeySpec {
  const spec: RedisKeySpec = {
    key: keyName.value.trim(),
    key_type: keyType.value,
    ttl: ttl.value && ttl.value > 0 ? ttl.value : null,
  }
  if (keyType.value === 'string') spec.string_value = stringValue.value
  if (keyType.value === 'hash') {
    spec.hash = lines(hashText.value).map((line) => {
      const sep = line.includes('=') ? line.indexOf('=') : line.indexOf(',')
      if (sep < 0) return { field: line, value: '' }
      return { field: line.slice(0, sep).trim(), value: line.slice(sep + 1).trim() }
    })
  }
  if (keyType.value === 'list') spec.list = lines(listText.value)
  if (keyType.value === 'set') spec.set = lines(setText.value)
  if (keyType.value === 'zset') {
    spec.zset = lines(zsetText.value).map((line) => {
      const sep = line.lastIndexOf(',')
      if (sep < 0) return { member: line, score: 0 }
      return { member: line.slice(0, sep).trim(), score: Number(line.slice(sep + 1).trim()) || 0 }
    })
  }
  return spec
}

async function submit() {
  if (!props.cfg) return
  if (!keyName.value.trim()) {
    message.warning('请填写 Key 名称')
    return
  }
  saving.value = true
  try {
    const spec = buildSpec()
    await api.redisCreateKey(props.cfg, spec)
    message.success('Key 已创建')
    emit('created', spec.key)
    show.value = false
  } catch (e) {
    message.error(String(e))
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <NModal v-model:show="show" preset="card" title="添加 Key" style="width: 520px" :mask-closable="false">
    <NForm label-placement="left" label-width="88">
      <NFormItem label="名称" required>
        <NInput v-model:value="keyName" placeholder="例如 user:1" />
      </NFormItem>
      <NFormItem label="类型">
        <NSelect v-model:value="keyType" :options="typeOptions" />
      </NFormItem>
      <NFormItem label="TTL">
        <NInputNumber v-model:value="ttl" :min="1" placeholder="秒，留空为永久" style="width: 100%" />
      </NFormItem>
      <NFormItem v-if="keyType === 'string'" label="值">
        <NInput v-model:value="stringValue" type="textarea" placeholder="字符串内容" :autosize="{ minRows: 4, maxRows: 10 }" />
      </NFormItem>
      <NFormItem v-else-if="keyType === 'hash'" label="字段">
        <NInput v-model:value="hashText" type="textarea" placeholder="每行 field,value 或 field=value" :autosize="{ minRows: 4, maxRows: 10 }" />
      </NFormItem>
      <NFormItem v-else-if="keyType === 'list'" label="元素">
        <NInput v-model:value="listText" type="textarea" placeholder="每行一个元素" :autosize="{ minRows: 4, maxRows: 10 }" />
      </NFormItem>
      <NFormItem v-else-if="keyType === 'set'" label="成员">
        <NInput v-model:value="setText" type="textarea" placeholder="每行一个成员" :autosize="{ minRows: 4, maxRows: 10 }" />
      </NFormItem>
      <NFormItem v-else label="成员">
        <NInput v-model:value="zsetText" type="textarea" placeholder="每行 member,score" :autosize="{ minRows: 4, maxRows: 10 }" />
      </NFormItem>
    </NForm>
    <template #footer>
      <div class="modal-foot">
        <NButton @click="show = false">取消</NButton>
        <NButton type="primary" :loading="saving" @click="submit">创建</NButton>
      </div>
    </template>
  </NModal>
</template>

<style scoped>
.modal-foot {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
