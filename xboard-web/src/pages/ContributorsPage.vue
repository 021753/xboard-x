<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { GithubOutlined, SafetyCertificateOutlined, SearchOutlined, TrophyOutlined } from '@ant-design/icons-vue'
import LogoMark from '../components/LogoMark.vue'
import { repos } from '../community'
import { t } from '../locale'

type Person = {login:string; avatar_url:string; html_url:string; contributions:number}
type Certificate = {login:string; prs:number; commits:number}
const auth = useRoute().query.auth
const enabled = ref(false)
const certificate = ref<Certificate|null>(null)
const people = ref<Person[]>([])
const query = ref('')
const pending = ref(false)
const failed = ref(false)
const totals = ref<(number|undefined)[]>([])
const labels = computed(()=>[t('位贡献者','Contributors'),t('个已合并 PR','Merged PRs'),t('次代码提交','Commits'), 'GitHub Stars'])
const maintainers = ['Mars','Ghost'].map(login=>({ login, avatar_url:'/community/'+login.toLowerCase()+'.jpg',html_url:'',contributions:0 }))
const matches = computed(()=>[...maintainers,...people.value].filter(p=>p.login.toLowerCase().includes(query.value.trim().toLowerCase().replace(/^@/,''))))
const printCard = () => window.print()
onMounted(async()=>{
  try {
    const response = await fetch('/api/contributors/status')
    if (!response.ok) return
    const data = await response.json()
    enabled.value = data.enabled
    certificate.value = data.certificate
  } catch { /* Public directory works independently of sign-in. */ }
})
watch(()=>repos.value.github, async (url,_,cleanup)=>{
  if (!url) return
  const controller = new AbortController()
  cleanup(()=>controller.abort())
  const path = new URL(url).pathname
  const base = '/repos'+path
  pending.value = true
  failed.value = false
  people.value = []
  totals.value = []
  async function get(endpoint:string){
    const r = await fetch('https://api.github.com'+endpoint,{signal:controller.signal})
    if (!r.ok && r.status!==204) throw Error()
    return r
  }
  const tasks = [
    async ()=>{
      for(let page=1;;page++){
        const r = await get(base+'/contributors?per_page=100&page='+page)
        if(r.status!==204) people.value.push(...await r.json())
        if(!r.headers.get('Link')?.includes('rel="next"')) break
      }
      totals.value[0] = people.value.length
    },
    async ()=>{
      const r = await get('/search/issues?per_page=1&q='+encodeURIComponent('repo:'+path.slice(1)+' is:pr is:merged'))
      const data = await r.json()
      if(!data.incomplete_results) totals.value[1] = data.total_count
    },
    async ()=>{
      const r = await get(base+'/commits?per_page=1')
      const last = r.headers.get('Link')?.match(/[?&]page=(\d+)>; rel="last"/)
      totals.value[2] = last ? Number(last[1]) : (await r.json()).length
    },
    async ()=>{ totals.value[3] = (await (await get(base)).json()).stargazers_count },
  ]
  const results = await Promise.allSettled(tasks.map(task=>task()))
  if(!controller.signal.aborted){
    pending.value = false
    failed.value = results.some(r=>r.status==='rejected')
  }
},{immediate:true})
</script>

<template>
  <main class="contributors">
    <div class="wrap">
      <section class="hero-grid">
        <div class="intro">
          <h1>{{ t('你的代码，','Your code is') }}<br>{{ t('让 ','part of ') }}<em>Xboard</em>{{ t(' 更好。','.') }}</h1>
          <p>{{ t('感谢每一次提交和每一个合并的 PR。通过 GitHub 验证身份，领取你的 Xboard 开源贡献者证书。','Every commit and merged pull request counts. Sign in with GitHub to claim your Xboard contributor certificate.') }}</p>
          <button v-if="certificate" @click="printCard">{{ t('打印证书 / 保存 PDF','Print / Save PDF') }}</button>
          <a v-else-if="enabled" class="cta" href="/api/contributors/start"><GithubOutlined /> {{ t('使用 GitHub 验证身份','Verify with GitHub') }}</a>
          <a v-else class="cta" href="#directory"><GithubOutlined /> {{ t('查看贡献者名单','Meet the contributors') }} ↓</a>
          <small v-if="auth==='empty'">{{ t('该账号暂无可查的提交或已合并 PR。','No commits or merged PRs found for this account.') }}</small>
          <small v-else-if="auth">{{ t('验证未完成，请稍后重试。','Verification failed. Please try again.') }}</small>
        </div>
        <article class="certificate">
          <header><span><LogoMark /></span> Xboard <small v-if="!certificate">{{ t('证书预览','PREVIEW') }}</small><SafetyCertificateOutlined v-else /></header>
          <div class="award">
            <div>
              <b>{{ t('开源项目贡献者','Open source contributor') }}</b>
              <strong>@{{ certificate?.login || 'YOUR_NAME' }}</strong>
              <p>{{ t('感谢你为 Xboard 贡献代码，让更多开发者从中受益。','Thank you for making Xboard better for developers everywhere.') }}</p>
            </div>
            <TrophyOutlined class="medal" />
          </div>
          <div class="numbers">
            <span><b>{{ certificate?.prs ?? '—' }}</b>{{ t('已合并 PR','MERGED PRs') }}</span>
            <span><b>{{ certificate?.commits ?? '—' }}</b>COMMITS</span>
          </div>
        </article>
      </section>
      <div class="stats">
        <div v-for="(label,i) in labels" :key="label"><b>{{ totals[i]?.toLocaleString('en-US') ?? '—' }}</b>{{ label }}</div>
      </div>
      <section id="directory">
        <header><h2>{{ t('贡献者名单','Contributors') }}</h2>
          <label><SearchOutlined /><input type="search" v-model="query" :aria-label="t('搜索贡献者','Search contributors')" :placeholder="t('搜索 GitHub 用户名','Search GitHub usernames')"></label>
        </header>
        <p v-if="pending">{{ t('正在加载 GitHub 贡献记录…','Loading GitHub contributions…') }}</p>
        <p v-else-if="failed">{{ t('部分 GitHub 数据暂不可用。','Some GitHub data is unavailable.') }}</p>
        <p v-else-if="!matches.length">{{ t('没有匹配的贡献者','No matching contributors') }}</p>
        <div class="people">
          <component v-for="c in matches" :key="c.html_url || c.login" :is="c.html_url?'a':'div'" :href="c.html_url || undefined" target="_blank" rel="noopener noreferrer">
            <img :src="c.avatar_url" alt="" loading="lazy"><div><b>{{ c.login }}</b><small>{{ c.html_url ? c.contributions+' commits' : t('项目维护者','Maintainer') }}</small></div>
          </component>
        </div>
        <div id="repos">
          <a v-if="repos.github" :href="repos.github" target="_blank" rel="noopener noreferrer">GitHub ↗</a>
          <span v-if="!repos.github">{{ t('GitHub 仓库公开后将展示贡献统计。','Statistics will appear once the GitHub repository is public.') }}</span>
        </div>
      </section>
    </div>
  </main>
</template>

<style scoped>
.contributors{background:radial-gradient(ellipse at 16% 10%,#daf7e995,transparent 42%),radial-gradient(ellipse at 86% 22%,#fff1cd78,transparent 35%),linear-gradient(#ffffffa6,#f7faf9e6);color:var(--ink);overflow:hidden}
.wrap{width:min(1180px,90%)}
.hero-grid{display:grid;grid-template-columns:1.35fr 1fr;align-items:center;gap:6%;padding:clamp(66px,8vw,115px) 0 76px}
.intro h1{font-size:clamp(42px,5.1vw,72px);line-height:1.17;font-weight:850;letter-spacing:-.055em;margin:0;color:var(--ink)}
em{color:#07864a;font-style:normal}
.intro p{color:var(--muted);font-size:18px;line-height:1.9;margin:24px 0 28px;max-width:540px}
.cta,button{display:inline-flex;align-items:center;gap:12px;font-size:16px;font-weight:700;color:white;background:#078448;box-shadow:0 5px 16px #08784320;padding:15px 22px;border-radius:12px;cursor:pointer;border:none}
.cta:hover,button:hover{background:#076b3d}
.cta .anticon{font-size:21px}
small{display:block}
.intro small{margin-top:12px;color:#a2470b}
.certificate{background:radial-gradient(circle at 102% 107%,#dbeee5 0 24%,transparent 24.2%),#fffcf5;padding:8%;color:#15382b;border-radius:6% / 7%;outline:2px solid #dcbc6d;outline-offset:-14px;box-shadow:0 20px 48px #4a472316,0 2px 6px #4a472310;transform:rotate(2deg);container-type:inline-size;min-width:0}
header,.award,.numbers,.people>*{display:flex;align-items:center}
.certificate header{font-size:4.3cqw;font-weight:800;gap:8px}
.certificate header>span:first-child{display:grid;place-items:center;background:#079950;color:white;width:7cqw;height:7cqw;border-radius:27%}
.certificate header>:last-child{margin-left:auto;color:#708177;font-size:3cqw;letter-spacing:.12em}
.award{margin:12% 0 9%;gap:5%}
.award>div{flex:1;min-width:0}
.award b,.numbers{color:#906616;font-size:3.5cqw}
.award strong{display:block;font-size:9cqw;letter-spacing:-.04em;line-height:1.15;color:#088354;overflow-wrap:anywhere;margin:4% 0}
.award p{margin:0;font-size:3.35cqw;color:#586961;line-height:1.65}
.medal{display:grid;place-items:center;border-radius:50%;font-size:10cqw;width:21cqw;height:21cqw;color:white;background:linear-gradient(140deg,#f3ce70,#c58e22);box-shadow:0 0 0 2cqw #f8eed8,inset 0 0 0 1px #f3da86}
.numbers{gap:3%;font-size:2.8cqw;letter-spacing:.08em}
.numbers span{background:#f5efdf;padding:3% 5%;border-radius:10px;width:39%}
.numbers b,.stats b{display:block;font-size:5cqw;color:#17322a}
.stats,.people{display:grid;grid-template-columns:repeat(4,1fr)}
.stats,.people>*,label{background:white;border:1px solid #dfe6e3;box-shadow:0 6px 24px #1d422b08;border-radius:18px}
.stats>div{padding:26px 10%;font-size:14px;color:var(--muted)}
.stats>div+div{border-left:1px solid #e7eee9}
.stats b{font-size:32px;color:var(--ink);margin-bottom:6px}
#directory{padding:78px 0 90px;scroll-margin-top:56px}
#directory header{justify-content:space-between;gap:20px;margin-bottom:30px;flex-wrap:wrap}
h2{font-size:clamp(28px,3vw,40px);margin:0;color:inherit}
label{display:flex;gap:12px;align-items:center;padding:12px 16px;border-radius:12px;color:#087843}
label:focus-within{border-color:currentColor}
input{background:none;outline:none;border:none;color:var(--ink);font-size:16px;width:min(270px,60vw)}
input::placeholder{color:var(--muted)}
.people{gap:14px}
.people>*{padding:18px;gap:14px;overflow-wrap:anywhere;min-width:0}
.people a:hover{border-color:#76e6aa}
.people img{width:48px;height:48px;border-radius:50%}
.people small,#repos{color:var(--muted);margin-top:4px}
#repos{margin-top:30px;display:flex;gap:20px;flex-wrap:wrap}
#repos a{color:#07864a}
@media(max-width:960px){.people{grid-template-columns:repeat(2,1fr)}.intro p{font-size:16px}}
@media(max-width:780px){
.hero-grid{grid-template-columns:1fr;gap:44px;padding:48px 0;text-align:center}
.intro p{margin-inline:auto}
.intro h1{font-size:clamp(30px,8.6vw,52px)}
.certificate{width:min(96%,440px);margin:auto;text-align:left;outline-offset:-9px}
.stats{grid-template-columns:repeat(2,1fr)}
.stats>div:nth-child(3){border-left:0}
.stats>div:nth-child(n+3){border-top:1px solid #e7eee9}
.stats>div{padding:15px}
#directory{padding:48px 0}
}
@media(max-width:540px){.people{grid-template-columns:1fr}}
@media print{
:global(.site-header),:global(.site-footer),.intro,.stats,#directory{display:none!important}
.contributors{background:white;print-color-adjust:exact}
.hero-grid{display:block}
.certificate{transform:none;box-shadow:none}
}
</style>
