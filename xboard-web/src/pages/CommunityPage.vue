<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { message } from 'ant-design-vue'
import { CopyOutlined, ExportOutlined, QqOutlined, WechatOutlined } from '@ant-design/icons-vue'
import { api } from '../admin/api'
import { type Community, type Group } from '../community'
import { english, t } from '../locale'

const route = useRoute()
const section = computed(() => route.params.section)
const groups = ref<Group[]>([])
const loading = ref(false)
const failed = ref(false)
const sponsors = [
  ['mars-cloud','火星云服务器','Mars Cloud','https://mars-cloud.cn/','云服务器与应用部署','Cloud hosting and deployment'],
  ['sms','码到成功','Mars SMS','https://sms.mars-coder.cn/','手机验证码与邮箱服务','SMS and email services'],
  ['ai-shop','AI 小铺','AI Shop','https://aishopx.cn','Codex、GPT 与 Cursor','Codex, GPT and Cursor'],
]
const partners = [
  ['mars-ai','Mars 专属 AI 小店','Mars AI Shop','https://wzyp.cn/shop/mars666'],
  ['planet','火星知识星球','Mars Community','https://planet.mars-coder.cn/'],
  ['taotao','淘淘小铺','Taotao Shop','https://taotaoshop.cn/'],
  ['pghub','PGHub 技术论坛','PGHub','https://pghub.cc'],
  ['xtunnel','xtunnel','xtunnel','https://xtunnel.pghub.site/'],
  ['goofish','闲鱼超级管家','Goofish Plus','https://goofish.plus/'],
  ['starimg','星云图免费图床','StarImg','https://www.starimg.vip/'],
  ['marsadmin','MarsAdmin','MarsAdmin','https://marsadmin.cn/'],
  ['spider','爬虫工具库','Spider Tools','https://spidertools.cn/#/curl2Request'],
]
async function load() {
  loading.value = true
  failed.value = false
  try { groups.value = (await api<Community>('/api/community', { auth:false })).groups }
  catch { failed.value = true }
  finally { loading.value = false }
}
watch(section, tab => { if (tab === 'community') void load() }, { immediate:true })
async function copy(number:string) {
  try { await navigator.clipboard.writeText(number); message.success(t('群号已复制','Group ID copied')) }
  catch { message.info(t('请手动复制群号','Select the group ID to copy it')) }
}
</script>

<template>
  <main class="subpage wrap hub">
    <template v-if="section==='community'">
      <h1>{{ t('加入交流群','Join the community') }}</h1>
      <p class="lead">{{ t('与其他开发者交流使用技巧、反馈问题和分享项目。','Share projects, swap tips and get help from other developers.') }}</p>
      <p v-if="loading">{{ t('加载中…','Loading…') }}</p>
      <button v-else-if="failed" @click="load">{{ t('加载失败，点击重试','Could not load groups. Retry') }}</button>
      <p v-else-if="!groups.length">{{ t('暂时没有开放的交流群','No groups are open right now.') }}</p>
      <div v-else class="grid">
        <article v-for="(group,i) in groups" :key="i">
          <strong v-if="group.type==='qq'" class="qq"><QqOutlined /> QQ</strong>
          <strong v-else><WechatOutlined /> {{ t('微信','WeChat') }}</strong>
          <h2>{{ english && group.nameEn || group.name }}</h2>
          <a v-if="group.qr" :href="group.qr.startsWith('data:') ? undefined : group.qr" target="_blank" rel="noopener noreferrer">
            <img class="qr" :src="group.qr" :alt="t('加群二维码','Group QR code')" referrerpolicy="no-referrer"/>
          </a>
          <p v-if="group.qr">{{ t('扫码加入群聊','Scan to join') }}</p>
          <button v-if="group.number" @click="copy(group.number)">{{ group.number }} <CopyOutlined /> {{ t('复制群号','Copy ID') }}</button>
          <a v-if="group.link" class="action" :href="group.link" target="_blank" rel="noopener noreferrer">{{ t('立即加群','Join group') }} <ExportOutlined /></a>
        </article>
      </div>
    </template>
    <template v-else-if="section==='sponsors'">
      <h1>{{ t('赞助商','Sponsors') }}</h1>
      <p class="lead">{{ t('感谢以下赞助商对 Xboard 的支持。','Thank you to the sponsors who support Xboard.') }}</p>
      <div class="grid sponsors">
        <a v-for="s in sponsors" :key="s[0]" :href="s[3]" target="_blank" rel="noopener noreferrer sponsored">
          <div class="poster">
            <img :src="'/community/'+s[0]+'.jpg'" alt="" />
          </div>
          <div class="caption">
            <h2>{{ t(s[1],s[2]) }}</h2>
            <p>{{ t(s[4],s[5]) }}</p>
            <ExportOutlined class="external" />
          </div>
        </a>
      </div>
      <h2>{{ t('合作伙伴与友情链接','Partners and resources') }}</h2>
      <div class="grid">
        <a class="partner" v-for="p in partners" :key="p[0]" :href="p[3]" target="_blank" rel="noopener noreferrer">
          <img :src="p[0]==='spider'?'/community/spider-tools.svg':'/community/'+p[0]+'-preview.jpg'" alt="" />{{ t(p[1],p[2]) }}
        </a>
      </div>
    </template>
  </main>
</template>

<style scoped>
.hub{text-align:center;min-height:64vh;padding-bottom:80px}
.hub>.lead{margin-inline:auto;text-align:center}
.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(290px,100%),1fr));gap:20px;margin:28px auto;max-width:1050px}
.grid>article,.grid>a{background:white;border:1px solid #dfe8e2;border-radius:18px;padding:26px;box-shadow:0 8px 32px #182d2209;overflow-wrap:anywhere}
.grid>a:hover{border-color:#55b786;box-shadow:0 9px 24px #11794812}
.grid strong{color:#087e48}
.grid .qq{color:#1677de}
.grid h2{font-size:20px;margin:12px 0}
.hub>h2{margin:44px 0 20px;scroll-margin-top:100px}
.grid p{font-size:14px;color:var(--muted)}
.qr{display:block;margin:14px auto;width:210px;height:210px;object-fit:contain}
.sponsors{grid-template-columns:repeat(3,minmax(0,1fr))}
.sponsors>a{padding:10px;text-align:left;border-color:#e0e4ea;border-radius:20px;box-shadow:0 3px 12px #15253608}
.poster{aspect-ratio:1.47;display:grid;align-items:center}
.poster img{display:block;width:100%;height:auto;border-radius:12px}
.caption{position:relative;padding:16px 45px 10px 10px}
.caption h2{font-size:18px;line-height:1.4;margin:0 0 5px}
.caption p{margin:0;line-height:1.55}
.external{position:absolute;right:8px;top:18px;display:grid;place-items:center;width:32px;height:32px;border-radius:50%;background:#f3f6f5;color:#52615b;font-size:15px}
.sponsors>a:is(:hover,:focus-visible) .external{background:#e6f8ee;color:#087843}
@media(max-width:820px){
  .sponsors{grid-template-columns:1fr;max-width:440px}
}
@media(prefers-reduced-motion:no-preference){
  .sponsors>a{transition:transform .2s,border-color .2s,box-shadow .2s}
  .sponsors>a:hover{transform:translateY(-3px)}
}
.partner{display:flex;align-items:center;gap:14px;font-weight:600}
.grid .partner{padding:14px 16px;text-align:left;border-radius:14px}
.partner img{width:72px;height:auto;max-height:60px;object-fit:contain;flex:none;border-radius:7px}
.action,button{display:block;width:fit-content;margin:14px auto 0;background:#087843;color:white;border:none;border-radius:9px;padding:10px 16px;cursor:pointer;font-weight:600}
button{color:#087843;background:#eaf8f0}
</style>
