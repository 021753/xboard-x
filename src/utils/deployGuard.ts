export function healthUrl(value?: string) {
  if (!value?.trim()) return ''
  const url = new URL(value.trim())
  if (!['http:', 'https:'].includes(url.protocol) || url.username || url.password || /[{}']/.test(url.href)) {
    throw new Error('健康检查需要不含凭据的 HTTP(S) 地址')
  }
  return url.href
}

// Both SSH and the webhook runner execute this Bash program on the target host.
export function guardedDeploy(script: string, check?: string, rollback?: string) {
  const url = healthUrl(check)
  const recovery = rollback?.trim()
  if (!url && !recovery) return script
  const probe = url ? `xb_probe() {
  for attempt in 1 2 3 4 5; do
    status=$(curl -sS --max-time 5 --connect-timeout 3 -o /dev/null -w '%{http_code}' -- '${url}') && [[ "$status" == 2?? ]] && return 0
    sleep 2
  done
  echo '[Deploy] 健康检查失败'
  return 1
}` : 'xb_probe() { return 0; }'
  const revert = recovery ? `echo '[Deploy] 开始回滚'
(
set -eo pipefail
${recovery}
)
if [[ $? -ne 0 ]] || ! xb_probe; then
  echo '[Deploy] 回滚失败，请人工核对'
  exit 2
fi
echo '[Deploy] 回滚脚本执行成功'` : "echo '[Deploy] 未配置回滚脚本'"
  return `set +e
${probe}
(
set -eo pipefail
${script.trim() || ':'}
)
if [[ $? -eq 0 ]] && xb_probe; then
  exit 0
fi
${revert}
exit 1`
}
