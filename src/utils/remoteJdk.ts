export interface RemoteJdkItem {
  path: string
  version: string
  source: string
  label: string
}

export type JdkMajorVersion = '8' | '11' | '17' | '21'

function shQuote(value: string) {
  return `'${value.replace(/'/g, `'\\''`)}'`
}

export function listRemoteJdksCommand(): string {
  const script = [
    '[ -f /etc/profile ] && . /etc/profile >/dev/null 2>&1 || true',
    '[ -f ~/.bash_profile ] && . ~/.bash_profile >/dev/null 2>&1 || true',
    '[ -f ~/.bashrc ] && . ~/.bashrc >/dev/null 2>&1 || true',
    'SEEN=""',
    'emit_jdk() {',
    '  B="$1"; SRC="$2"',
    '  [ -n "$B" ] && [ -x "$B" ] || return 0',
    '  REAL=$(readlink -f "$B" 2>/dev/null || echo "$B")',
    '  case " $SEEN " in *" $REAL "*) return 0 ;; esac',
    '  SEEN="$SEEN $REAL"',
    '  VER=$("$B" -version 2>&1 | head -n 1 | sed \'s/.*"\\([^"]*\\)".*/\\1/\')',
    '  [ -n "$VER" ] || VER="unknown"',
    '  echo "XB_JDK|$B|$VER|$SRC"',
    '}',
    'if [ -n "$JAVA_HOME" ] && [ -x "$JAVA_HOME/bin/java" ]; then emit_jdk "$JAVA_HOME/bin/java" "JAVA_HOME"; fi',
    'PATH_JAVA=$(command -v java 2>/dev/null || true)',
    'if [ -n "$PATH_JAVA" ]; then emit_jdk "$PATH_JAVA" "PATH"; fi',
    'for b in /www/server/java/*/bin/java /usr/lib/jvm/*/bin/java /usr/local/java/*/bin/java /opt/*/bin/java /usr/bin/java; do',
    '  [ -x "$b" ] || continue',
    '  case "$b" in /www/server/java/*) emit_jdk "$b" "宝塔" ;; *) emit_jdk "$b" "系统" ;; esac',
    'done',
    'echo XB_JDK_DONE',
  ].join('\n')
  return `bash -lc ${shQuote(script)}`
}

export function parseRemoteJdks(raw: string): RemoteJdkItem[] {
  const list: RemoteJdkItem[] = []
  const seen = new Set<string>()
  for (const line of raw.split('\n')) {
    const trimmed = line.trim()
    if (!trimmed.startsWith('XB_JDK|')) continue
    const [, path = '', version = '', source = ''] = trimmed.split('|')
    if (!path || seen.has(path)) continue
    seen.add(path)
    const tag = source === 'JAVA_HOME' ? '环境变量' : source === 'PATH' ? '系统PATH' : source || '系统'
    list.push({
      path,
      version: version || 'unknown',
      source: tag,
      label: `JDK ${version} (${tag}) [${path}]`,
    })
  }
  return list
}

export function installRemoteJdkCommand(major: JdkMajorVersion): string {
  const aptPkg = `openjdk-${major}-jdk`
  const yumPkg = major === '8' ? 'java-1.8.0-openjdk-devel' : `java-${major}-openjdk-devel`
  const apkPkg = `openjdk${major}`
  const temurinUrl = `https://api.adoptium.net/v3/binary/latest/${major}/ga/linux/x64/jdk/hotspot/normal/eclipse`

  const script = [
    'set -e',
    `echo "== 开始安装 OpenJDK ${major} =="`,
    'INSTALLED=""',
    'if command -v apt-get >/dev/null 2>&1; then',
    '  export DEBIAN_FRONTEND=noninteractive',
    `  apt-get update -y && apt-get install -y ${aptPkg} && INSTALLED=1 || true`,
    'elif command -v dnf >/dev/null 2>&1; then',
    `  dnf install -y ${yumPkg} && INSTALLED=1 || true`,
    'elif command -v yum >/dev/null 2>&1; then',
    `  yum install -y ${yumPkg} && INSTALLED=1 || true`,
    'elif command -v apk >/dev/null 2>&1; then',
    `  apk add --no-cache ${apkPkg} && INSTALLED=1 || true`,
    'fi',
    'if [ -z "$INSTALLED" ]; then',
    `  echo "== 包管理器未找到，尝试下载 Temurin JDK ${major} 到 /www/server/java =="`,
    '  mkdir -p /www/server/java /tmp/xb-jdk',
    `  curl -fsSL -L ${shQuote(temurinUrl)} -o /tmp/xb-jdk/jdk.tar.gz`,
    '  rm -rf /tmp/xb-jdk/out && mkdir -p /tmp/xb-jdk/out',
    '  tar -xzf /tmp/xb-jdk/jdk.tar.gz -C /tmp/xb-jdk/out',
    '  TOP=$(find /tmp/xb-jdk/out -mindepth 1 -maxdepth 1 -type d | head -n 1)',
    '  [ -n "$TOP" ] || { echo "XB_JDK_INSTALL_FAIL:解压 JDK 失败"; exit 1; }',
    `  DEST=/www/server/java/jdk-${major}`,
    '  rm -rf "$DEST" && mv "$TOP" "$DEST"',
    '  rm -rf /tmp/xb-jdk',
    '  mkdir -p /etc/profile.d',
    '  printf %s "export JAVA_HOME=$DEST\nexport PATH=\\$JAVA_HOME/bin:\\$PATH\n" > /etc/profile.d/xboard-java.sh',
    '  chmod 644 /etc/profile.d/xboard-java.sh',
    'fi',
    '[ -f /etc/profile ] && . /etc/profile >/dev/null 2>&1 || true',
    'JAVA_BIN=$(command -v java 2>/dev/null || ls -d /www/server/java/jdk-*/bin/java /usr/lib/jvm/*/bin/java 2>/dev/null | head -n 1)',
    '[ -x "$JAVA_BIN" ] || { echo "XB_JDK_INSTALL_FAIL:安装后未找到 java 可执行文件"; exit 1; }',
    'echo "JAVA_BIN=$JAVA_BIN"',
    '"$JAVA_BIN" -version 2>&1',
    'echo XB_JDK_INSTALL_OK',
  ].join('\n')

  return `bash -lc ${shQuote(script)}`
}
