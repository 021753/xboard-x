export type SiteKind = 'php' | 'java' | 'node' | 'go' | 'python' | 'net' | 'proxy' | 'html' | 'other'

export type RemoteSite = {
  name: string
  path: string
  status: 'running' | 'stopped'
  backup: string
  traffic: string
  expire: string
  remark: string
  runtime: string
  sslDays: string
  sslOk: boolean
  kind: SiteKind
  conf?: string
  projectType?: string
  port?: string
  pid?: string
}

export type RemoteCert = {
  name: string
  domain: string
  issuer: string
  end: string
  days: number
  path: string
  usedBy: string
}

export type RemoteSiteScan = {
  sites: RemoteSite[]
  certs: RemoteCert[]
  nginx: boolean
  bt: boolean
}

export const SITE_KINDS: { id: SiteKind; label: string }[] = [
  { id: 'php', label: 'PHP项目' },
  { id: 'java', label: 'Java项目' },
  { id: 'node', label: 'Node项目' },
  { id: 'go', label: 'Go项目' },
  { id: 'python', label: 'Python项目' },
  { id: 'net', label: 'Net项目' },
  { id: 'proxy', label: '反向代理' },
  { id: 'html', label: 'HTML项目' },
  { id: 'other', label: '其他项目' },
]

export const DISCOVER_SITES_PY = String.raw`
import json,os,re,glob,sqlite3,subprocess,time
now=time.time()
def sh(args, env_extra=None):
  try:
    env=dict(os.environ)
    if env_extra: env.update(env_extra)
    return subprocess.check_output(args,shell=False,stderr=subprocess.DEVNULL,timeout=6,env=env).decode("utf-8","ignore")
  except: return ""
PS=sh(["ps","-eo","pid,args"])
def kind_from_ptype(ptype):
  t=(ptype or "").strip().lower()
  m={"php":"php","java":"java","node":"node","nodejs":"node","go":"go","python":"python","net":"net","dotnet":"net","proxy":"proxy","reverse_proxy":"proxy","html":"html","static":"html","other":"other"}
  return m.get(t,"")
def kind_of(name,path,conf,ptype=""):
  k=kind_from_ptype(ptype)
  if k: return k
  blob=(name+" "+path+" "+conf).lower()
  if "proxy_pass" in blob: return "proxy"
  if path.endswith(".jar") or "spring" in blob or "tomcat" in blob: return "java"
  if "pm2" in blob: return "node"
  if os.path.exists(os.path.join(path,"index.php")): return "php"
  if os.path.exists(os.path.join(path,"index.html")): return "html"
  return "php"
def fmt_expire(v):
  s=str(v or "").strip()
  if (not s) or s.startswith("0000") or s in ("0","None","none"): return "永久"
  return s[:10] if len(s)>=10 and s[4:5]=="-" else s
def fmt_php(v):
  s=str(v or "").strip().replace("php-","")
  if s in ("","00","0","static","pure"): return "静态"
  return s
def ssl_label(days):
  if days is None: return "未部署", False
  if days<0: return "已过期", False
  return "剩余%d天"%days, True
def cert_days(p):
  t=sh(["openssl","x509","-in",p,"-noout","-enddate"],{"LC_ALL":"C"})
  m=re.search(r"notAfter=(.*)",t)
  if not m: return "", None
  s=re.sub(r"\s+GMT$","",m.group(1).strip())
  s=re.sub(r"\s+"," ",s)
  try:
    end=time.mktime(time.strptime(s,"%b %d %H:%M:%S %Y"))
    return time.strftime("%Y-%m-%d",time.localtime(end)), int((end-now)/86400)
  except:
    return "", None
def parse_cfg(raw):
  if not raw: return {}
  if not isinstance(raw,str):
    try: raw=str(raw)
    except: return {}
  try: return json.loads(raw)
  except: return {}
def alive(token):
  if not token or len(str(token))<4: return False, ""
  key=os.path.basename(str(token))
  for line in PS.splitlines():
    if key in line and "python" not in line.lower():
      pid=line.strip().split(None,1)[0]
      if pid.isdigit(): return True, pid
  return False, ""
def cert_meta(p):
  raw=sh(["openssl","x509","-in",p,"-noout","-subject","-issuer","-enddate"],{"LC_ALL":"C"})
  def grab(k):
    m=re.search(k+r"\s*=\s*([^,\n/]+)",raw)
    return (m.group(1).strip() if m else "")
  end,days=cert_days(p)
  cn=grab("CN")
  issuer=grab("O") or grab("CN") or ""
  if "Let's Encrypt" in raw or "Lets Encrypt" in raw or "isrg" in raw.lower(): issuer="Let's Encrypt"
  return {"name":os.path.basename(os.path.dirname(p)) or os.path.basename(p),"domain":cn,"issuer":issuer,"end":end,"days":-1 if days is None else days,"path":p,"usedBy":""}
sites=[]; seen=set(); bt=False
def ingest(d):
  cfg=parse_cfg(d.get("project_config") or d.get("config") or d.get("project_conf") or d.get("info"))
  if not cfg and isinstance(d.get("project_config"), dict): cfg=d.get("project_config")
  name=str(d.get("name") or d.get("sname") or d.get("project_name") or cfg.get("project_name") or "")
  path=str(d.get("path") or d.get("project_cwd") or cfg.get("project_cwd") or "")
  jar=str(cfg.get("project_jar") or cfg.get("jar_path") or cfg.get("project_jar_path") or d.get("jar") or d.get("jar_path") or "")
  ptype=str(d.get("project_type") or d.get("projectType") or "")
  if not name:
    if jar: name=os.path.basename(jar).replace(".jar","")+"_jar"
    elif path: name=os.path.basename(path.rstrip("/"))
  if not name or name in seen: return
  is_java=("java" in ptype.lower()) or bool(cfg.get("java_type")) or jar.endswith(".jar") or path.endswith(".jar") or str(name).endswith("_jar")
  kind="java" if is_java else kind_of(name,path,"",ptype)
  port=str(cfg.get("port") or cfg.get("project_port") or cfg.get("bind_port") or d.get("port") or "")
  jtype=str(cfg.get("java_type") or "")
  pid=""
  if kind=="java":
    if (jtype or "").lower()=="springboot" or jar.endswith(".jar") or path.endswith(".jar"): jtype="SpringBoot"
    elif jtype: jtype=jtype[:1].upper()+jtype[1:]
    else: jtype="SpringBoot"
    token=jar or path or name
    run,pid=alive(token)
    if not run and jar: run,pid=alive(os.path.basename(jar))
    st="running" if run else "stopped"
    if jar: path=jar
  elif kind in ("node","go","python","net"):
    run,pid=alive(str(cfg.get("project_cwd") or name))
    st="running" if run else "stopped"
  else:
    st="running" if str(d.get("status","1")) in ("1","true","True") else "stopped"
  seen.add(name)
  sites.append({"name":name,"path":path or jar,"status":st,"backup":"无备份","traffic":"查看","expire":fmt_expire(d.get("edate")),"remark":str(d.get("ps") or d.get("remark") or name),"runtime":fmt_php(d.get("php_version") or cfg.get("php_version") or ""),"sslDays":"未部署","sslOk":False,"kind":kind,"conf":"","projectType":jtype if kind=="java" else "","port":port,"pid":pid if kind!="php" else ""})
db_files=[]
for g in ["/www/server/panel/data/*.db","/www/server/panel/data/db/*.db","/www/server/panel/plugin/*/*.db","/www/server/panel/plugin/*/*/*.db"]:
  db_files += glob.glob(g)
for extra in ["/www/server/panel/data/default.db","/www/server/panel/data/db/site.db"]:
  if extra not in db_files: db_files.append(extra)
for db in db_files:
  if not os.path.isfile(db): continue
  try:
    con=sqlite3.connect(db, timeout=4); cur=con.cursor()
    tables=[r[0] for r in cur.execute("select name from sqlite_master where type='table'")]
    for tbl in tables:
      try:
        cols=[r[1] for r in cur.execute("PRAGMA table_info(%s)"%tbl)]
      except: continue
      cl=",".join(cols).lower()
      if "name" not in cl and "project_name" not in cl: continue
      if tbl=="sites" or "project_type" in cl or "project_config" in cl or "jar" in cl or "java" in tbl.lower():
        if tbl=="sites": bt=True
        try: rows=cur.execute("select * from %s"%tbl).fetchall()
        except: continue
        for row in rows:
          ingest(dict(zip(cols,row)))
    con.close()
  except: pass
for jf in glob.glob("/www/server/panel/plugin/java/*.json")+glob.glob("/www/server/panel/data/java*.json"):
  try:
    data=json.loads(open(jf,errors="ignore").read())
    items=data if isinstance(data,list) else data.get("data") or data.get("list") or data.get("project") or []
    if isinstance(items,dict): items=list(items.values())
    for it in items:
      if isinstance(it,dict): ingest(it)
  except: pass
for jar in glob.glob("/www/wwwroot/*/*.jar")+glob.glob("/www/wwwroot/*/*/*.jar")+glob.glob("/home/deploy/*/*.jar")+glob.glob("/home/deploy/*/*/*.jar"):
  base=os.path.basename(jar)
  nm=base[:-4]+"_jar" if base.endswith(".jar") else base
  ingest({"name":nm,"path":jar,"project_type":"Java","project_config":json.dumps({"project_jar":jar,"java_type":"springboot"}),"ps":nm.replace("_jar","")})
confs=glob.glob("/www/server/panel/vhost/nginx/*.conf")+glob.glob("/etc/nginx/conf.d/*.conf")+glob.glob("/etc/nginx/sites-enabled/*")+glob.glob("/usr/local/nginx/conf/vhost/*.conf")
for f in confs:
  if f.endswith(".bak") or f.endswith(".off") or "0.default" in f: continue
  try: txt=open(f,"r",errors="ignore").read()
  except: continue
  names=re.findall(r"server_name\s+([^;]+);",txt)
  roots=re.findall(r"^\s*root\s+([^;]+);",txt,re.M)
  name=(names[0].split()[0] if names else os.path.basename(f).replace(".conf",""))
  path=(roots[0].strip() if roots else "/www/wwwroot/"+name)
  php=re.search(r"enable-php-(\d+)",txt)
  ssl=bool(re.search(r"ssl_certificate\s+",txt))
  item=None
  for s in sites:
    if s["name"]==name: item=s; break
  if not item:
    if name in seen: continue
    seen.add(name)
    item={"name":name,"path":path,"status":"running","backup":"无备份","traffic":"查看","expire":"永久","remark":name,"runtime":"静态","sslDays":"未部署","sslOk":False,"kind":kind_of(name,path,txt,""),"conf":f,"projectType":"","port":"","pid":""}
    sites.append(item)
  item["conf"]=f
  if php and item["kind"]=="php": item["runtime"]=fmt_php(php.group(1))
  if ssl:
    m=re.search(r"ssl_certificate\s+([^;]+);",txt)
    if m:
      end,days=cert_days(m.group(1).strip())
      lab,ok=ssl_label(days)
      item["sslDays"]=lab
      item["sslOk"]=ok
if not sites and os.path.isdir("/www/wwwroot"):
  for n in os.listdir("/www/wwwroot"):
    p=os.path.join("/www/wwwroot",n)
    if os.path.isdir(p) and n not in seen:
      sites.append({"name":n,"path":p,"status":"running","backup":"无备份","traffic":"查看","expire":"永久","remark":n,"runtime":"静态","sslDays":"未部署","sslOk":False,"kind":kind_of(n,p,"",""),"conf":"","projectType":"","port":"","pid":""})
certs=[]; cseen=set()
for pat in ["/etc/letsencrypt/live/*/fullchain.pem","/www/server/panel/vhost/ssl/*/fullchain.pem","/www/server/panel/vhost/cert/*/fullchain.pem"]:
  for p in glob.glob(pat):
    if p in cseen: continue
    cseen.add(p)
    info=cert_meta(p)
    lab,ok=ssl_label(info["days"] if info.get("end") else None)
    for s in sites:
      if s["name"] in (info["domain"] or "") or info["name"]==s["name"]:
        info["usedBy"]=s["name"]
        if s["sslDays"] in ("","未部署"):
          s["sslDays"]=lab; s["sslOk"]=ok
    certs.append(info)
print(json.dumps({"sites":sites,"certs":certs,"nginx":bool(confs),"bt":bt},ensure_ascii=False))
`.trim()

function toBase64(text: string) {
  const bytes = new TextEncoder().encode(text)
  let bin = ''
  for (const b of bytes) bin += String.fromCharCode(b)
  return btoa(bin)
}

export function discoverSitesCommand() {
  const b64 = toBase64(DISCOVER_SITES_PY.replace(/\r\n/g, '\n').trim())
  return [
    'export PYTHONIOENCODING=utf-8',
    `B64=${JSON.stringify(b64)}`,
    'if command -v python3 >/dev/null 2>&1; then P=python3',
    'elif command -v python >/dev/null 2>&1; then P=python',
    'else echo \'{"sites":[],"certs":[],"nginx":false,"bt":false}\'; echo XB_NO_PYTHON >&2; exit 0; fi',
    'PY=$(printf %s "$B64" | (base64 -d 2>/dev/null || base64 --decode 2>/dev/null || openssl base64 -d -A))',
    'printf %s "$PY" | $P - 2>/tmp/xb-site-scan.err',
    'if [ $? -ne 0 ]; then echo XB_PY_FAIL; cat /tmp/xb-site-scan.err 2>/dev/null; fi',
  ].join('\n')
}

export function parseSiteScan(raw: string): RemoteSiteScan {
  const text = raw.trim()
  const marker = '{"sites"'
  const start = text.indexOf(marker)
  const end = start >= 0 ? text.lastIndexOf('}') : -1
  if (start < 0 || end <= start) {
    if (/XB_NO_PYTHON/.test(text) || /python3?: not found/i.test(text)) {
      throw new Error('服务器没有 python3，无法扫描站点。仍可手动添加项目部署。')
    }
    if (/XB_PY_FAIL/.test(text) || /SyntaxError/.test(text)) {
      throw new Error('站点扫描脚本执行失败，请刷新重试')
    }
    throw new Error(text.slice(0, 240) || '未扫描到站点数据')
  }
  try {
    const data = JSON.parse(text.slice(start, end + 1)) as RemoteSiteScan
    return {
      sites: Array.isArray(data.sites) ? data.sites : [],
      certs: Array.isArray(data.certs) ? data.certs : [],
      nginx: Boolean(data.nginx),
      bt: Boolean(data.bt),
    }
  } catch {
    throw new Error('站点扫描结果无法解析，请刷新重试')
  }
}

export function nginxReloadCommand() {
  return `(nginx -t && nginx -s reload) 2>&1; nginx -v 2>&1 | head -1`
}

export function runtimeInfoCommand(kind: SiteKind) {
  switch (kind) {
    case 'php':
      return 'php -v 2>/dev/null | head -1; echo; ls /www/server/php 2>/dev/null; ls /etc/php 2>/dev/null'
    case 'java':
      return 'java -version 2>&1 | head -3; echo; echo JAVA_HOME=$JAVA_HOME'
    case 'node':
      return 'node -v 2>/dev/null; npm -v 2>/dev/null; command -v nvm >/dev/null && nvm ls 2>/dev/null | head -20'
    case 'go':
      return 'go version 2>/dev/null; echo GOPATH=$GOPATH'
    case 'python':
      return 'python3 --version 2>/dev/null; python --version 2>/dev/null; which python3 python 2>/dev/null'
    case 'net':
      return 'dotnet --list-sdks 2>/dev/null; dotnet --version 2>/dev/null'
    default:
      return 'nginx -v 2>&1; php -v 2>/dev/null | head -1'
  }
}

export function pm2ListCommand() {
  return `pm2 list 2>/dev/null || npx --yes pm2 list 2>/dev/null || echo '未安装 PM2'`
}

function shQuote(value: string) {
  return `'${value.replace(/'/g, `'\\''`)}'`
}

function safePort(raw?: string) {
  return (raw || '').trim().replace(/[^\d]/g, '')
}

export const BT_JAVA_HOME = '/www/server/java/jdk-17.0.8/bin/java'
export const BT_JVM_OPTS = '-Xmx1024M -Xms256M'

export function buildJavaCommand(opts: { jdk?: string; jar: string; jvmOpts?: string; jmx?: boolean; debug?: boolean }) {
  const jdk = (opts.jdk || BT_JAVA_HOME).trim()
  const optsText = (opts.jvmOpts ?? BT_JVM_OPTS).trim()
  const extra = [
    optsText,
    opts.jmx
      ? '-Dcom.sun.management.jmxremote -Dcom.sun.management.jmxremote.port=9999 -Dcom.sun.management.jmxremote.authenticate=false -Dcom.sun.management.jmxremote.ssl=false'
      : '',
    opts.debug ? '-agentlib:jdwp=transport=dt_socket,server=y,suspend=n,address=*:5005' : '',
  ]
    .filter(Boolean)
    .join(' ')
  return `${jdk}${extra ? ` ${extra}` : ''} -jar ${opts.jar.trim()}`
}

export function addJavaCommand(opts: {
  name: string
  path: string
  port?: string
  startCmd?: string
  jdk?: string
  runUser?: string
  openPort?: boolean
  boot?: boolean
}) {
  const jar = opts.path.trim()
  const file = jar.split('/').pop() || 'app.jar'
  const name = (opts.name.trim() || file.replace(/\.jar$/i, '') + '_jar').replace(/[^\w.-]/g, '_')
  const port = (opts.port || '').trim() || '8080'
  const jdk = (opts.jdk || BT_JAVA_HOME).trim()
  const user = (opts.runUser || 'www').trim()
  const dir = jar.includes('/') ? jar.replace(/\/[^/]+$/, '') : '/www/wwwroot'
  const cmd = (opts.startCmd || buildJavaCommand({ jdk, jar })).trim()
  const log = `${dir}/${name}.log`
  const portDigits = safePort(port)
  const steps = [
    `mkdir -p ${shQuote(dir)}`,
    `u=${shQuote(user)}; id "$u" >/dev/null 2>&1 || u=root`,
    `for P in $(ps -eo pid=,args= | grep -F ${shQuote(file)} | grep -i java | grep -v grep | awk '{print $1}'); do [ "$P" = "$$" ] || [ "$P" = "$PPID" ] && continue; kill "$P" 2>/dev/null || true; done`,
  ]
  if (opts.openPort && portDigits) {
    steps.push(
      `(firewall-cmd --permanent --add-port=${portDigits}/tcp && firewall-cmd --reload) >/dev/null 2>&1 || ufw allow ${portDigits}/tcp >/dev/null 2>&1 || true`,
    )
  }
  steps.push(
    `su -s /bin/bash "$u" -c ${shQuote(`cd ${shQuote(dir)} && setsid nohup ${cmd} >> ${shQuote(log)} 2>&1 < /dev/null & echo $!`)}`,
  )
  if (opts.boot) {
    const unit = [
      '[Unit]',
      `Description=${name}`,
      'After=network.target',
      '[Service]',
      `User=${user}`,
      `WorkingDirectory=${dir}`,
      `ExecStart=/bin/bash -lc "${cmd.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`,
      'Restart=on-failure',
      '[Install]',
      'WantedBy=multi-user.target',
      '',
    ].join('\n')
    steps.push(`printf %s ${shQuote(unit)} > /etc/systemd/system/xb-${name}.service`)
    steps.push('systemctl daemon-reload >/dev/null 2>&1 || true')
    steps.push(`systemctl enable --now xb-${name} >/dev/null 2>&1 || true`)
  }
  steps.push('echo OK')
  return steps.join(' ; ')
}

export function addAppCommand(opts: {
  kind: SiteKind
  name: string
  path: string
  port?: string
  startCmd?: string
  runUser?: string
  openPort?: boolean
  boot?: boolean
  pkg?: string
  domains?: string[]
  reqPath?: string
}) {
  const name = opts.name.trim().replace(/[^\w.-]/g, '_') || 'app'
  const dir = opts.path.trim() || `/www/wwwroot/${name}`
  const port = safePort(opts.port)
  const user = (opts.runUser || 'www').trim()
  const pkg = opts.pkg === 'yarn' ? 'yarn' : opts.pkg === 'pnpm' ? 'pnpm' : 'npm'
  let cmd = (opts.startCmd || '').trim()
  if (!cmd) {
    if (opts.kind === 'node') cmd = pkg === 'yarn' ? 'yarn start' : pkg === 'pnpm' ? 'pnpm start' : 'npm start'
    else if (opts.kind === 'go') cmd = `./${name}`
    else if (opts.kind === 'python') cmd = 'python3 app.py'
    else if (opts.kind === 'net') cmd = 'dotnet run'
  }
  if (port && opts.kind === 'node' && !/\bPORT=/.test(cmd)) cmd = `PORT=${port} ${cmd}`
  const log = `${dir}/${name}.log`
  const steps = [
    `mkdir -p ${shQuote(dir)}`,
    `u=${shQuote(user)}; id "$u" >/dev/null 2>&1 || u=root`,
    `pkill -f ${shQuote(name)} >/dev/null 2>&1 || true`,
  ]
  if (opts.reqPath) {
    steps.push(`su -s /bin/bash "$u" -c ${shQuote(`cd ${shQuote(dir)} && pip3 install -r ${shQuote(opts.reqPath)} -q || true`)}`)
  }
  if (opts.kind === 'node') {
    steps.push(`su -s /bin/bash "$u" -c ${shQuote(`cd ${shQuote(dir)} && ${pkg} install --omit=dev >/dev/null 2>&1 || ${pkg} install >/dev/null 2>&1 || true`)}`)
  }
  if (opts.openPort && port) {
    steps.push(
      `(firewall-cmd --permanent --add-port=${port}/tcp && firewall-cmd --reload) >/dev/null 2>&1 || ufw allow ${port}/tcp >/dev/null 2>&1 || true`,
    )
  }
  steps.push(`su -s /bin/bash "$u" -c ${shQuote(`cd ${shQuote(dir)} && nohup ${cmd} >> ${shQuote(log)} 2>&1 & echo $!`)}`)
  if (opts.boot) {
    const unit = [
      '[Unit]',
      `Description=${name}`,
      'After=network.target',
      '[Service]',
      `User=${user}`,
      `WorkingDirectory=${dir}`,
      `Environment=PORT=${port || '8080'}`,
      `ExecStart=/bin/bash -lc ${shQuote(cmd)}`,
      'Restart=on-failure',
      '[Install]',
      'WantedBy=multi-user.target',
      '',
    ].join('\n')
    steps.push(`printf %s ${shQuote(unit)} > /etc/systemd/system/xb-${name}.service`)
    steps.push('systemctl daemon-reload >/dev/null 2>&1 || true')
    steps.push(`systemctl enable --now xb-${name} >/dev/null 2>&1 || true`)
  }
  if (opts.domains?.length) {
    steps.push(
      addSiteCommand({
        name: opts.domains[0].replace(/:\d+$/, ''),
        path: dir,
        kind: 'proxy',
        remark: name,
        proxyTarget: `http://127.0.0.1:${port || '8080'}/`,
        domains: opts.domains,
        proxyHost: '$http_host',
      }),
    )
  }
  steps.push('echo OK')
  return steps.join(' ; ')
}

export function addSiteCommand(opts: {
  name: string
  path: string
  kind: SiteKind
  remark: string
  port?: string
  proxyTarget?: string
  phpVersion?: string
  domains?: string[]
  proxyHost?: string
}) {
  const name = opts.name.trim()
  const path = opts.path.trim() || `/www/wwwroot/${name}`
  const names = (opts.domains?.length ? opts.domains : [name])
    .map((d) => d.replace(/:\d+$/, '').trim())
    .filter(Boolean)
    .join(' ')
  const listen = opts.domains?.find((d) => /:\d+$/.test(d))?.split(':').pop()
  const conf = `/www/server/panel/vhost/nginx/${name}.conf`
  const alt = `/etc/nginx/conf.d/${name}.conf`
  const phpVer = (opts.phpVersion || '00').replace(/^php/i, '')
  const location =
    opts.kind === 'proxy' && opts.proxyTarget
      ? [
          '  location / {',
          `    proxy_pass ${opts.proxyTarget.replace(/\/?$/, '/')};`,
          `    proxy_set_header Host ${opts.proxyHost || '$http_host'};`,
          '    proxy_set_header X-Real-IP $remote_addr;',
          '    proxy_http_version 1.1;',
          '    proxy_set_header Upgrade $http_upgrade;',
          '    proxy_set_header Connection "upgrade";',
          '  }',
        ]
      : opts.kind === 'php' && phpVer && phpVer !== '00'
        ? [`  include enable-php-${phpVer}.conf;`, '  location / { try_files $uri $uri/ /index.php?$query_string; }']
        : ['  location / { try_files $uri $uri/ /index.html; }']
  const body = [
    'server {',
    `  listen ${listen || '80'};`,
    `  server_name ${names || name};`,
    opts.kind === 'proxy' ? '' : `  root ${path};`,
    opts.kind === 'proxy' ? '' : '  index index.html index.php;',
    ...location,
    '}',
  ]
    .filter(Boolean)
    .join('\n')
  return [
    `mkdir -p ${shQuote(path)}`,
    `if [ -d /www/server/panel/vhost/nginx ]; then C=${shQuote(conf)}; else C=${shQuote(alt)}; mkdir -p /etc/nginx/conf.d; fi`,
    `printf %s ${shQuote(body)} > "$C"`,
    `(nginx -t && nginx -s reload) >/dev/null 2>&1 || true`,
    `echo OK`,
  ].join(' && ')
}

export function removeSiteCommand(site: Pick<RemoteSite, 'name' | 'conf'>) {
  const conf = site.conf || `/www/server/panel/vhost/nginx/${site.name}.conf`
  return `rm -f ${shQuote(conf)} ${shQuote(`/etc/nginx/conf.d/${site.name}.conf`)} ; (nginx -s reload) >/dev/null 2>&1 || true ; echo OK`
}

export function toggleSiteCommand(site: RemoteSite) {
  const conf = site.conf || `/www/server/panel/vhost/nginx/${site.name}.conf`
  if (site.status === 'running') {
    return `if [ -f ${shQuote(conf)} ]; then mv ${shQuote(conf)} ${shQuote(conf + '.off')}; fi ; (nginx -s reload) >/dev/null 2>&1 || true ; echo OK`
  }
  return `if [ -f ${shQuote(conf + '.off')} ]; then mv ${shQuote(conf + '.off')} ${shQuote(conf)}; fi ; (nginx -s reload) >/dev/null 2>&1 || true ; echo OK`
}
