function shQuote(value: string) {
  return `'${value.replace(/'/g, `'\\''`)}'`
}

const FLAG = '/tmp/xb-acme.status'
const LOG = '/tmp/xb-acme.log'

function acmeLocate() {
  return [
    'ACME=""',
    'for p in "$HOME/.acme.sh/acme.sh" /root/.acme.sh/acme.sh /usr/local/share/acme.sh/acme.sh; do',
    '  if [ -x "$p" ]; then ACME="$p"; break; fi',
    'done',
  ].join('\n')
}

function acmeEnsure(email: string) {
  const mail = email.trim() || 'ssl@localhost'
  return [
    acmeLocate(),
    'if [ -z "$ACME" ]; then',
    `  if command -v curl >/dev/null 2>&1; then curl -fsSL https://get.acme.sh | sh -s email=${shQuote(mail)}`,
    `  elif command -v wget >/dev/null 2>&1; then wget -O - https://get.acme.sh | sh -s email=${shQuote(mail)}`,
    '  else echo "need curl or wget to install acme.sh"; exit 1; fi',
    '  ACME="$HOME/.acme.sh/acme.sh"',
    '  [ -x "$ACME" ] || ACME="/root/.acme.sh/acme.sh"',
    'fi',
    '[ -x "$ACME" ] || { echo "acme.sh install failed"; exit 1; }',
    'echo "using $ACME"',
    '$ACME --set-default-ca --server letsencrypt >/dev/null 2>&1 || true',
    email.trim() ? `$ACME --register-account -m ${shQuote(mail)} >/dev/null 2>&1 || true` : '',
  ]
    .filter(Boolean)
    .join('\n')
}

function wrapJob(body: string) {
  const script = [
    '#!/bin/bash',
    'set -e',
    `trap 'echo fail > ${FLAG}; exit 1' ERR`,
    body,
    `echo ok > ${FLAG}`,
  ].join('\n')
  return [
    `rm -f ${FLAG}`,
    `echo running > ${FLAG}`,
    `printf %s ${shQuote(script)} > /tmp/xb-acme.job.sh`,
    `echo "== $(date '+%F %T') start ==" > ${LOG}`,
    `setsid nohup bash /tmp/xb-acme.job.sh >> ${LOG} 2>&1 < /dev/null &`,
    'echo $!',
  ].join('; ')
}

export type AcmeIssueMode = 'nginx' | 'webroot' | 'standalone'

export function startIssueCert(opts: {
  domains: string[]
  mode: AcmeIssueMode
  webroot: string
  email: string
  force?: boolean
  ecc?: boolean
  deploy?: boolean
}) {
  const domains = opts.domains.map((d) => d.trim()).filter(Boolean)
  const main = domains[0]
  const dFlags = domains.map((d) => `-d ${shQuote(d)}`).join(' ')
  const mode =
    opts.mode === 'nginx' ? '--nginx' : opts.mode === 'standalone' ? '--standalone' : `-w ${shQuote(opts.webroot || `/www/wwwroot/${main}`)}`
  const extra = [opts.force ? '--force' : '', opts.ecc === false ? '--keylength 2048' : '--keylength ec-256']
    .filter(Boolean)
    .join(' ')
  const deploy = opts.deploy !== false ? installCertSnippet(main) : 'echo skip deploy'
  const body = [
    acmeEnsure(opts.email),
    'echo "== issue =="',
    `$ACME --issue ${mode} ${dFlags} --server letsencrypt ${extra}`,
    deploy,
  ].join('\n')
  return wrapJob(body)
}

export function startRenewCert(domain: string, force = false) {
  const body = [
    acmeEnsure(''),
    'echo "== renew =="',
    `$ACME --renew -d ${shQuote(domain)} ${force ? '--force' : ''} --ecc || $ACME --renew -d ${shQuote(domain)} ${force ? '--force' : ''}`,
    installCertSnippet(domain),
  ].join('\n')
  return wrapJob(body)
}

export function startRenewAll() {
  const body = [acmeEnsure(''), 'echo "== renew-all =="', '$ACME --renew-all', 'nginx -s reload >/dev/null 2>&1 || true'].join('\n')
  return wrapJob(body)
}

export function startDeployCert(domain: string) {
  const body = [acmeEnsure(''), 'echo "== install-cert =="', installCertSnippet(domain)].join('\n')
  return wrapJob(body)
}

function installCertSnippet(domain: string) {
  return [
    `D=${shQuote(domain)}`,
    'if [ -d /www/server/panel/vhost/cert ]; then CDIR="/www/server/panel/vhost/cert/$D"',
    'elif [ -d /www/server/panel/vhost/ssl ]; then CDIR="/www/server/panel/vhost/ssl/$D"',
    'else mkdir -p "/etc/nginx/ssl/$D"; CDIR="/etc/nginx/ssl/$D"; fi',
    'mkdir -p "$CDIR"',
    '$ACME --install-cert -d "$D" --ecc --key-file "$CDIR/privkey.pem" --fullchain-file "$CDIR/fullchain.pem" --reloadcmd "nginx -s reload" \\',
    '  || $ACME --install-cert -d "$D" --key-file "$CDIR/privkey.pem" --fullchain-file "$CDIR/fullchain.pem" --reloadcmd "nginx -s reload"',
    'echo "installed to $CDIR"',
  ].join('\n')
}

export function acmeStatusCommand() {
  return `echo XB_STATUS=$(cat ${FLAG} 2>/dev/null || echo idle); echo XB_LOG_BEGIN; tail -n 220 ${LOG} 2>/dev/null; echo XB_LOG_END`
}

export function parseAcmeStatus(raw: string) {
  const status = (raw.match(/XB_STATUS=(\w+)/)?.[1] || 'idle') as 'idle' | 'running' | 'ok' | 'fail'
  const begin = raw.indexOf('XB_LOG_BEGIN')
  const end = raw.indexOf('XB_LOG_END')
  const log = begin >= 0 && end > begin ? raw.slice(begin + 'XB_LOG_BEGIN'.length, end).trim() : raw.trim()
  const mapped = status === 'ok' ? 'success' : status === 'fail' ? 'fail' : status === 'running' ? 'running' : 'idle'
  return { status: mapped as 'idle' | 'running' | 'success' | 'fail', log }
}
