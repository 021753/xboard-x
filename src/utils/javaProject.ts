import type { RemoteSite } from '@/utils/remoteSites'
import { addJavaCommand, addSiteCommand } from '@/utils/remoteSites'

function shQuote(value: string) {
  return `'${value.replace(/'/g, `'\\''`)}'`
}

export type JavaForm = {
  jar: string
  name: string
  port: string
  jdk: string
  startCmd: string
  runUser: string
  jmx: boolean
  boot: boolean
  openPort: boolean
  debug: boolean
  split: boolean
  remark: string
  domains: string[]
  mapEnabled: boolean
  mapTarget: string
  logDir: string
}

export type JavaMeta = JavaForm & {
  pid: string
  running: boolean
  log: string
  logFile: string
  logSize: string
  conf: string
  confPath: string
}

function metaPath(name: string) {
  return `/www/server/panel/vhost/java/${name}.json`
}

function logPath(jar: string, name: string) {
  const dir = jar.includes('/') ? jar.replace(/\/[^/]+$/, '') : '/www/wwwroot'
  return `${dir}/${name}.log`
}

function findJavaLogSnippet(name: string, jar: string, pid = '', hint = '') {
  return [
    `N=${shQuote(name)}`,
    `J=${shQuote(jar)}`,
    `HINT=${shQuote(hint)}`,
    `[ -n "$HINT" ] || HINT=$(grep -o '"logDir":"[^"]*"' ${shQuote(metaPath(name))} 2>/dev/null | head -1 | cut -d'"' -f4)`,
    `PID=${shQuote(pid)}`,
    'D=$(dirname "$J")',
    'STEM=$(basename "$N" _jar)',
    'BASE=$(basename "$J" .jar)',
    'PREFIX=$(echo "$STEM" | sed "s/[-_][0-9].*//")',
    '[ -n "$PID" ] || PID=$(pgrep -f "$BASE.jar" 2>/dev/null | head -1)',
    'LOGF=""',
    'if [ -n "$HINT" ]; then',
    '  if [ -f "$HINT" ]; then LOGF="$HINT"',
    '  elif [ -d "$HINT" ]; then',
    '    for p in "$HINT/$N.log" "$HINT/$STEM.log" "$HINT/$BASE.log"; do [ -f "$p" ] && LOGF="$p" && break; done',
    '    if [ -z "$LOGF" ] && [ "${#PREFIX}" -ge 3 ]; then LOGF=$(ls -t "$HINT"/*"$PREFIX"*.log "$HINT"/*"$PREFIX"*.out 2>/dev/null | head -1); fi',
    '  fi',
    'fi',
    'if [ -z "$LOGF" ] && [ -n "$PID" ] && [ -d "/proc/$PID/fd" ]; then',
    '  for f in /proc/$PID/fd/*; do',
    '    t=$(readlink "$f" 2>/dev/null) || continue',
    '    case "$t" in *wwwlogs*|*.log|*nohup.out) LOGF="$t"; break ;; esac',
    '  done',
    'fi',
    'if [ -z "$LOGF" ]; then',
    '  for p in \\',
    '    "$D/$N.log" \\',
    '    "$D/$STEM.log" \\',
    '    "$D/$BASE.log" \\',
    '    "$D/app.log" \\',
    '    "$D/nohup.out" \\',
    '    "/www/wwwlogs/java/springboot/$N.log" \\',
    '    "/www/wwwlogs/java/springboot/$STEM.log" \\',
    '    "/www/wwwlogs/java/springboot/$BASE.log" \\',
    '    "/www/wwwlogs/java/$N.log" \\',
    '    "/www/wwwlogs/$N.log" \\',
    '    "$D/logs/spring.log" \\',
    '    "$D/logs/application.log" \\',
    '    "$D/logs/$BASE.log"',
    '  do [ -f "$p" ] && LOGF="$p" && break; done',
    'fi',
    'if [ -z "$LOGF" ]; then',
    '  if [ "${#PREFIX}" -ge 3 ]; then',
    '    LOGF=$(ls -t /www/wwwlogs/java/springboot/*"$PREFIX"*.log /www/wwwlogs/java/*"$PREFIX"*.log "$D"/logs/*.log "$D"/*.log 2>/dev/null | head -1)',
    '  else',
    '    LOGF=$(ls -t "$D"/logs/*.log "$D"/*.log 2>/dev/null | head -1)',
    '  fi',
    'fi',
    'echo XB_LOG_PATH="$LOGF"',
    'if [ -f "$LOGF" ]; then echo XB_LOG_SIZE=$(du -h "$LOGF" 2>/dev/null | awk \'{print $1}\')',
    'else echo XB_LOG_SIZE=-; fi',
    'echo XB_LOG_BEGIN',
    'if [ -f "$LOGF" ]; then tail -n 220 "$LOGF"',
    'else echo "暂无该项目日志（项目启动后会自动写入 $D/$N.log）"',
    'fi',
    'echo XB_LOG_END',
  ].join('\n')
}

export function readJavaMetaCommand(site: RemoteSite, logHint = '') {
  const name = site.name
  const jar = site.path
  const file = jar.split('/').pop() || name
  const confA = `/www/server/panel/vhost/nginx/${name}.conf`
  const confB = `/etc/nginx/conf.d/${name}.conf`
  const script = [
    `echo XB_META_BEGIN`,
    `cat ${shQuote(metaPath(name))} 2>/dev/null || true`,
    `echo XB_META_END`,
    `echo XB_PS_BEGIN`,
    `ps -eo pid,user,args | grep -F ${shQuote(file)} | grep -v grep || true`,
    `echo XB_PS_END`,
    `echo XB_UNIT=$(systemctl is-enabled xb-${name} 2>/dev/null || echo disabled)`,
    `echo XB_CONF_PATH=`,
    `if [ -f ${shQuote(confA)} ]; then echo XB_CONF_PATH=${shQuote(confA)}; elif [ -f ${shQuote(confB)} ]; then echo XB_CONF_PATH=${shQuote(confB)}; fi`,
    `echo XB_CONF_BEGIN`,
    `cat ${shQuote(confA)} ${shQuote(confB)} 2>/dev/null || true`,
    `echo XB_CONF_END`,
    findJavaLogSnippet(name, jar, site.pid || '', logHint),
  ].join('\n')
  return `bash -lc ${shQuote(script)}`
}

function sliceBlock(raw: string, begin: string, end: string) {
  const a = raw.indexOf(begin)
  const b = raw.indexOf(end)
  if (a < 0 || b <= a) return ''
  return raw.slice(a + begin.length, b).replace(/^\n/, '').trim()
}

function stripAnsi(text: string) {
  // eslint-disable-next-line no-control-regex
  return text.replace(/\u001b\[[0-9;]*[a-zA-Z]/g, '')
}

export function parseJavaMeta(raw: string, site: RemoteSite): JavaMeta {
  let saved: Partial<JavaForm> = {}
  try {
    const json = sliceBlock(raw, 'XB_META_BEGIN', 'XB_META_END')
    if (json) saved = JSON.parse(json)
  } catch {
    saved = {}
  }
  const ps = sliceBlock(raw, 'XB_PS_BEGIN', 'XB_PS_END')
  const pid = ps.match(/^\s*(\d+)/)?.[1] || site.pid || ''
  const cmdLine = ps.replace(/^\s*\d+\s+\S+\s+/, '').trim()
  const jdk = saved.jdk || cmdLine.match(/^(\S*java\b)/)?.[1] || '/www/server/java/jdk-17.0.8/bin/java'
  const port =
    saved.port ||
    cmdLine.match(/--server\.port=(\d+)/)?.[1] ||
    site.port ||
    '8080'
  const conf = sliceBlock(raw, 'XB_CONF_BEGIN', 'XB_CONF_END')
  const confPath = raw.match(/XB_CONF_PATH=(.*)/)?.[1]?.replace(/^"|"$/g, '') || ''
  const names =
    conf
      .match(/server_name\s+([^;]+);/)?.[1]
      .trim()
      .split(/\s+/)
      .filter((n) => n && n !== '_') || saved.domains || []
  const target = conf.match(/proxy_pass\s+([^;]+);/)?.[1]?.trim() || `http://127.0.0.1:${port}`
  const boot = /XB_UNIT=enabled/.test(raw) || !!saved.boot
  const startCmd = saved.startCmd || cmdLine || `${jdk} -Xmx1024M -Xms256M -jar ${site.path}`
  return {
    jar: saved.jar || site.path,
    name: saved.name || site.name,
    port,
    jdk,
    startCmd,
    runUser: saved.runUser || ps.split(/\s+/)[1] || 'www',
    jmx: saved.jmx ?? /jmxremote/.test(startCmd),
    boot,
    openPort: !!saved.openPort,
    debug: saved.debug ?? /jdwp/.test(startCmd),
    split: !!saved.split,
    remark: saved.remark || site.remark || site.name,
    domains: names.length ? names : saved.domains || [],
    mapEnabled: /proxy_pass/.test(conf) || !!saved.mapEnabled,
    mapTarget: saved.mapTarget || target.replace(/\/$/, ''),
    logDir:
      saved.logDir ||
      (() => {
        const found = raw.match(/XB_LOG_PATH=(.*)/)?.[1]?.trim() || ''
        if (!found) return '/www/wwwlogs/java/springboot'
        return found.replace(/\/[^/]+\.(log|out)$/i, '') || found
      })(),
    pid,
    running: !!pid,
    log: stripAnsi(sliceBlock(raw, 'XB_LOG_BEGIN', 'XB_LOG_END')),
    logFile: raw.match(/XB_LOG_PATH=(.*)/)?.[1]?.trim() || '',
    logSize: raw.match(/XB_LOG_SIZE=(.*)/)?.[1]?.trim() || '-',
    conf,
    confPath,
  }
}

export function saveJavaCommand(form: JavaForm) {
  const name = form.name.replace(/[^\w.-]/g, '_')
  const meta = JSON.stringify({
    jar: form.jar,
    name,
    port: form.port,
    jdk: form.jdk,
    startCmd: form.startCmd,
    runUser: form.runUser,
    jmx: form.jmx,
    boot: form.boot,
    openPort: form.openPort,
    debug: form.debug,
    split: form.split,
    remark: form.remark,
    domains: form.domains,
    mapEnabled: form.mapEnabled,
    mapTarget: form.mapTarget,
    logDir: form.logDir,
  })
  const steps = [
    'mkdir -p /www/server/panel/vhost/java',
    `printf %s ${shQuote(meta)} > ${shQuote(metaPath(name))}`,
    addJavaCommand({
      name,
      path: form.jar,
      port: form.port,
      startCmd: form.startCmd,
      jdk: form.jdk,
      runUser: form.runUser,
      openPort: form.openPort,
      boot: form.boot,
    }),
  ]
  if (form.mapEnabled && form.domains.length) {
    steps.push(
      addSiteCommand({
        name: form.domains[0],
        path: form.jar.includes('/') ? form.jar.replace(/\/[^/]+$/, '') : '/www/wwwroot',
        kind: 'proxy',
        remark: name,
        port: '80',
        proxyTarget: (form.mapTarget || `http://127.0.0.1:${form.port || '8080'}`).replace(/\/?$/, '/'),
        domains: form.domains,
        proxyHost: '$http_host',
      }),
    )
  } else if (!form.mapEnabled && form.domains.length) {
    const d0 = form.domains[0]
    steps.push(
      `rm -f ${shQuote(`/www/server/panel/vhost/nginx/${d0}.conf`)} ${shQuote(`/etc/nginx/conf.d/${d0}.conf`)} && (nginx -s reload >/dev/null 2>&1 || true)`,
    )
  }
  return steps.join(' ; ')
}

function safeKillJavaSnippet(fileVar = '$FILE', portVar = '$PORT') {
  return [
    `PIDS=$(ps -eo pid=,args= | grep -F ${fileVar} | grep -i java | grep -v grep | awk '{print $1}')`,
    `if [ -n ${portVar} ]; then`,
    `  PP=$(ss -lntp 2>/dev/null | awk -v p=":${portVar.replace(/^"|"$/g, '')}" '$4 ~ p"$" {print $0}' | grep -oE 'pid=[0-9]+' | cut -d= -f2)`,
    `  [ -n "$PP" ] || PP=$(lsof -ti :${portVar} 2>/dev/null || true)`,
    '  PIDS="$PIDS $PP"',
    'fi',
    'for P in $PIDS; do [ -n "$P" ] && [ "$P" != "$$" ] && [ "$P" != "$PPID" ] && kill "$P" 2>/dev/null || true; done',
    'for _ in 1 2 3 4 5; do',
    '  ALIVE=""',
    '  for P in $PIDS; do [ -n "$P" ] && [ "$P" != "$$" ] && [ "$P" != "$PPID" ] && kill -0 "$P" 2>/dev/null && ALIVE=1; done',
    '  [ -z "$ALIVE" ] && break',
    '  sleep 1',
    'done',
    'for P in $PIDS; do [ -n "$P" ] && [ "$P" != "$$" ] && [ "$P" != "$PPID" ] && kill -0 "$P" 2>/dev/null && kill -9 "$P" 2>/dev/null || true; done',
    `if [ -n ${portVar} ]; then fuser -k -9 "${portVar.replace(/^"|"$/g, '')}/tcp" >/dev/null 2>&1 || true; fi`,
  ].join('\n')
}

export function javaControlCommand(
  site: RemoteSite,
  action: 'start' | 'stop' | 'restart',
  startCmd?: string,
  runUser?: string,
) {
  const jar = site.path.trim()
  const file = jar.split('/').pop() || site.name
  const dir = jar.includes('/') ? jar.replace(/\/[^/]+$/, '') : '/www/wwwroot'
  const log = logPath(jar, site.name)
  const port = (site.port || '').replace(/[^\d]/g, '')
  if (action === 'stop') {
    const stopScript = [
      `FILE=${shQuote(file)}`,
      `PORT=${shQuote(port)}`,
      safeKillJavaSnippet('"$FILE"', '"$PORT"'),
      'sleep 0.5',
      'echo XB_JAVA_STOPPED',
    ].join('\n')
    return `bash -lc ${shQuote(stopScript)}`
  }

  const script = [
    `JAR=${shQuote(jar)}`,
    `FILE=${shQuote(file)}`,
    `PORT=${shQuote(port)}`,
    `DIR=${shQuote(dir)}`,
    `LOG=${shQuote(log)}`,
    `META=${shQuote(metaPath(site.name))}`,
    `CMD=${shQuote((startCmd || '').trim())}`,
    `RUN_USER=${shQuote((runUser || '').trim())}`,
    '[ -f /etc/profile ] && . /etc/profile >/dev/null 2>&1 || true',
    '[ -f "$JAR" ] || { echo "XB_JAVA_FAIL:找不到 Jar 文件: $JAR"; exit 0; }',
    'if [ -z "$PORT" ] && [ -f "$META" ]; then',
    '  PORT=$(python3 -c "import json,sys; d=json.load(open(sys.argv[1])); print(d.get(\'port\',\'\'))" "$META" 2>/dev/null | tr -cd "0-9" || true)',
    'fi',
    'if [ -z "$CMD" ] && [ -f "$META" ]; then',
    '  CMD=$(python3 -c "import json,sys; d=json.load(open(sys.argv[1])); print(d.get(\'startCmd\',\'\'))" "$META" 2>/dev/null || true)',
    'fi',
    'if [ -z "$RUN_USER" ] && [ -f "$META" ]; then',
    '  RUN_USER=$(python3 -c "import json,sys; d=json.load(open(sys.argv[1])); print(d.get(\'runUser\',\'www\'))" "$META" 2>/dev/null || true)',
    'fi',
    'JAVA=$(ls -d /www/server/java/jdk-*/bin/java 2>/dev/null | sort -V | tail -1)',
    '[ -x "$JAVA" ] || JAVA=$(command -v java 2>/dev/null || echo /usr/bin/java)',
    '[ -x "$JAVA" ] || { echo "XB_JAVA_FAIL:服务器未安装 JDK，请先在「项目信息」里点击安装 JDK"; exit 0; }',
    'if [ -z "$CMD" ]; then',
    '  CMD="$JAVA -Xmx1024M -Xms256M -jar $JAR"',
    'else',
    '  FIRST=$(echo "$CMD" | awk \'{print $1}\')',
    '  if [ -n "$FIRST" ] && [ ! -x "$FIRST" ]; then',
    '    CMD="$JAVA ${CMD#$FIRST}"',
    '  fi',
    'fi',
    safeKillJavaSnippet('"$FILE"', '"$PORT"'),
    'sleep 1',
    'mkdir -p "$DIR"',
    'u=${RUN_USER:-www}; id "$u" >/dev/null 2>&1 || u=root',
    'touch "$LOG"',
    'chown "$u":"$u" "$LOG" 2>/dev/null || true',
    'chmod a+r "$JAR" 2>/dev/null || true',
    'RUN_SH="$DIR/.xb-run.sh"',
    'cat > "$RUN_SH" << XBEOF',
    '#!/bin/bash',
    'cd "$DIR"',
    'exec $CMD',
    'XBEOF',
    'chmod 755 "$RUN_SH"',
    'chown "$u":"$u" "$RUN_SH" 2>/dev/null || true',
    'PID_FILE="$DIR/.xb-run.pid"',
    'rm -f "$PID_FILE" && touch "$PID_FILE" && chown "$u":"$u" "$PID_FILE" 2>/dev/null || true',
    'su -s /bin/bash "$u" -c "setsid nohup \\"$RUN_SH\\" >> \\"$LOG\\" 2>&1 < /dev/null & echo \\$! > \\"$PID_FILE\\"" >/dev/null 2>&1',
    'sleep 1.2',
    'NEW_PID=$(cat "$PID_FILE" 2>/dev/null | tr -d "[:space:]")',
    'if [ -n "$NEW_PID" ] && kill -0 "$NEW_PID" 2>/dev/null; then',
    '  echo "XB_JAVA_OK:$NEW_PID"',
    'else',
    '  ERR=$(tail -n 15 "$LOG" 2>/dev/null | tr \'\\n\' \' \')',
    '  echo "XB_JAVA_FAIL:${ERR:-进程启动后立即退出，请检查 JDK 与端口配置}"',
    'fi',
  ]
    .filter(Boolean)
    .join('\n')

  return `bash -lc ${shQuote(script)}`
}
