<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { message } from 'ant-design-vue'
import { api } from '../../admin/api'
import type { Community, Group } from '../../community'

type Settings = Community & { revision: number }
const config = ref<Settings>()
const error = ref('')
const saving = ref(false)
const reading = ref(0)
const endpoint = '/api/admin/community'
async function load() {
  error.value = ''
  try { config.value = await api<Settings>(endpoint) }
  catch (e) { error.value = String(e) }
}
onMounted(load)
function add(type: Group['type']) {
  config.value?.groups.push({ type, name: '', nameEn: '', link: '', qr: '', number: '', enabled: true })
}
function move(index: number, delta: number) {
  const groups = config.value!.groups
  groups.splice(index + delta, 0, ...groups.splice(index, 1))
}
function upload(event: Event, group: Group) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  if (!['image/png', 'image/jpeg', 'image/webp'].includes(file.type) || file.size > 512 * 1024) {
    message.error('请上传 512 KB 以内的 PNG、JPG 或 WebP 二维码')
    return
  }
  const reader = new FileReader()
  reading.value++
  reader.onload = () => { group.qr = String(reader.result) }
  reader.onerror = () => message.error('图片读取失败')
  reader.onloadend = () => reading.value--
  reader.readAsDataURL(file)
}
async function save() {
  if (!config.value || saving.value || reading.value) return
  saving.value = true
  try {
    config.value = await api<Settings>(endpoint, { method: 'PUT', body: config.value })
    message.success('官网社区设置已保存')
  } catch (e) { message.error(String(e)) }
  finally { saving.value = false }
}
</script>

<template>
  <a-alert v-if="error" type="error" :message="error"><template #action><a-button @click="load">重试</a-button></template></a-alert>
  <a-spin v-else :spinning="!config || saving">
    <a-form v-if="config" :model="config" layout="vertical" :disabled="saving" @finish="save">
      <a-card title="开源仓库">
        <div class="fields">
          <a-form-item label="GitHub"><a-input v-model:value="config.github" placeholder="https://github.com/组织/仓库" allow-clear /></a-form-item>
          <a-form-item label="码云 Gitee"><a-input v-model:value="config.gitee" placeholder="https://gitee.com/组织/仓库" allow-clear /></a-form-item>
        </div>
      </a-card>
      <div class="controls">
        <strong>交流群 · {{ config.groups.length }}</strong>
        <a-button @click="add('qq')">新增 QQ 群</a-button>
        <a-button @click="add('wechat')">新增微信群</a-button>
        <a-button type="primary" html-type="submit" :loading="saving" :disabled="!!reading">保存全部</a-button>
      </div>
      <a-empty v-if="!config.groups.length" description="暂无交流群" />
      <a-card v-for="(g,i) in config.groups" :key="i" :title="(g.type === 'qq' ? 'QQ 群' : '微信群') + ' · ' + (i+1)">
        <template #extra>
          <a-space wrap>
            <a-switch v-model:checked="g.enabled" checked-children="显示" un-checked-children="隐藏" />
            <a-button size="small" :disabled="i===0" @click="move(i,-1)">上移</a-button>
            <a-button size="small" :disabled="i===config.groups.length-1" @click="move(i,1)">下移</a-button>
            <a-popconfirm title="从列表移除？保存后生效。" @confirm="config.groups.splice(i,1)"><a-button danger size="small">删除</a-button></a-popconfirm>
          </a-space>
        </template>
        <div class="fields">
          <a-form-item label="群名称" required><a-input v-model:value="g.name" :maxlength="80" /></a-form-item>
          <a-form-item label="英文名称（可选）"><a-input v-model:value="g.nameEn" :maxlength="80" /></a-form-item>
          <a-form-item v-if="g.type==='qq'" label="QQ群号"><a-input v-model:value="g.number" :maxlength="16" /></a-form-item>
          <a-form-item label="加群链接"><a-input v-model:value="g.link" placeholder="https://" allow-clear /></a-form-item>
          <a-form-item label="二维码地址或上传图片（512 KB 以内）">
            <a-input v-if="!g.qr.startsWith('data:')" v-model:value="g.qr" placeholder="https://" allow-clear />
            <input type="file" accept="image/png,image/jpeg,image/webp" @change="upload($event,g)" />
          </a-form-item>
          <a-space v-if="g.qr"><img :src="g.qr" alt="二维码预览" width="96" referrerpolicy="no-referrer" /><a-button @click="g.qr=''">移除图片</a-button></a-space>
        </div>
      </a-card>
    </a-form>
  </a-spin>
</template>
<style scoped>
.controls { display:flex;align-items:center;gap:10px;flex-wrap:wrap;padding:14px 0;position:sticky;top:0;background:#f5f6f8;z-index:2 }
.controls strong{margin-right:auto}
.fields{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,300px),1fr));gap:0 24px}
.ant-card{margin-bottom:12px}
input[type=file]{margin-top:10px;max-width:100%}
</style>
