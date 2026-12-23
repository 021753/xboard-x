import { randomBytes, createHash, createHmac } from 'node:crypto'
import type { Req, Res } from './admin'

export async function contributorAuth(req: Req, res: Res, url: URL, github: string) {
  const id = process.env.XB_GITHUB_CLIENT_ID
  const secret = process.env.XB_GITHUB_CLIENT_SECRET
  const callback = process.env.XB_GITHUB_CALLBACK || 'https://your-server.example/api/contributors/callback'
  const enabled = Boolean(github && id && secret)
  res.setHeader('Cache-Control','private, no-store')
  res.setHeader('Referrer-Policy','no-referrer')
  function redirect(location: string) {
    res.statusCode = 302
    res.setHeader('Location',location)
    res.end()
  }
  const cookie = String(req.headers.cookie || '').split('; ').find(c => c.startsWith('xb_contributor='))?.slice('xb_contributor='.length) || ''
  function set(value: string, age: number) {
    res.setHeader('Set-Cookie','xb_contributor='+value+'; Max-Age='+age+'; Path=/api/contributors; HttpOnly; SameSite=Lax'+(callback.startsWith('https:')?'; Secure':''))
  }
  function sign(value: string) {
    return createHmac('sha256',secret!).update('xboard-cert:'+github+':'+value).digest('base64url')
  }
  if (url.pathname === '/api/contributors/status') {
    let certificate = null
    const [data,mac] = cookie.split('.')
    if (enabled && data && mac === sign(data)) {
      const record = JSON.parse(Buffer.from(data,'base64url').toString())
      if (record.until > Date.now()) certificate = record
    }
    res.statusCode = 200
    res.setHeader('Content-Type','application/json')
    return res.end(JSON.stringify({enabled,certificate}))
  }
  if (!github || !id || !secret) return redirect('/contributors?auth=unavailable')
  if (url.pathname === '/api/contributors/start') {
    const verifier = randomBytes(48).toString('base64url')
    const state = randomBytes(24).toString('hex')
    set(state+'.'+verifier,600)
    return redirect('https://github.com/login/oauth/authorize?'+new URLSearchParams({
      client_id:id, redirect_uri:callback, state, scope:'', code_challenge_method:'S256',
      code_challenge:createHash('sha256').update(verifier).digest('base64url'),
    }))
  }
  const [state,verifier] = cookie.split('.')
  const code = url.searchParams.get('code')
  if (!code || !verifier || !/^[a-f0-9]{48}$/.test(state) || state !== url.searchParams.get('state')) return redirect('/contributors?auth=failed')
  set('',0)
  try {
    const signal = AbortSignal.timeout(18000)
    const response = await fetch('https://github.com/login/oauth/access_token',{
      method:'POST',signal,headers:{Accept:'application/json'},
      body:new URLSearchParams({client_id:id,client_secret:secret,code,redirect_uri:callback,code_verifier:verifier})
    })
    const token = (await response.json()).access_token
    if (!response.ok || !token) throw Error()
    const get = async (path:string) => {
      const r = await fetch('https://api.github.com'+path,{signal,headers:{Authorization:'Bearer '+token,Accept:'application/vnd.github+json'}})
      if (!r.ok) throw Error()
      return r.json()
    }
    const {login} = await get('/user')
    const query = 'repo:'+new URL(github).pathname.slice(1)+' author:'+login
    const [prs, commits] = await Promise.all(['issues','commits'].map(kind =>
      get('/search/'+kind+'?per_page=1&q='+encodeURIComponent(query+(kind==='issues'?' is:pr is:merged':'')))))
    if ([prs,commits].some(r=>r.incomplete_results || !Number.isInteger(r.total_count))) throw Error()
    if (!prs.total_count && !commits.total_count) return redirect('/contributors?auth=empty')
    const data = Buffer.from(JSON.stringify({login,prs:prs.total_count,commits:commits.total_count,until:Date.now()+900000})).toString('base64url')
    set(data+'.'+sign(data),900)
    return redirect('/contributors')
  } catch { return redirect('/contributors?auth=failed') }
}
