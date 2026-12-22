export type SshAuthMode = 'password' | 'key' | 'agent' | 'none'
export type SshTunnelKind = 'local' | 'remote' | 'socks5-local' | 'socks5-remote'
export type SshProxyMode = 'off' | 'socks5' | 'http'

export const SSH_COLORS = ['#ef4444', '#f97316', '#eab308', '#22c55e', '#06b6d4', '#3b82f6', '#8b5cf6', '#6b7280'] as const

function mixWhite(hex: string, amount: number) {
  const raw = hex.replace('#', '')
  const full = raw.length === 3 ? raw.split('').map((c) => c + c).join('') : raw
  const n = Number.parseInt(full, 16)
  if (Number.isNaN(n)) return hex
  const mix = (c: number) => Math.round(c + (255 - c) * amount)
  return `rgb(${mix((n >> 16) & 255)}, ${mix((n >> 8) & 255)}, ${mix(n & 255)})`
}

export function sshTagIconStyle(color?: string | null) {
  const value = color?.trim()
  if (!value) return undefined
  return {
    background: mixWhite(value, 0.28),
    color: '#fff',
  }
}

export const SSH_AUTH_OPTIONS: { id: SshAuthMode; label: string }[] = [
  { id: 'password', label: '密码' },
  { id: 'key', label: '私钥' },
]

export const SSH_TUNNEL_KINDS: { id: SshTunnelKind; label: string }[] = [
  { id: 'local', label: '本地' },
  { id: 'remote', label: '远程' },
  { id: 'socks5-local', label: '本地 SOCKS5' },
  { id: 'socks5-remote', label: '远程 SOCKS5' },
]

export interface SshTunnel {
  id: string
  name: string
  kind: SshTunnelKind
  bindHost: string
  bindPort: number
  destHost: string
  destPort: number
  disabled?: boolean
}

export interface SshEnvVar {
  id: string
  name: string
  value: string
}

export interface SshProxy {
  mode: SshProxyMode
  host: string
  port: number
  username: string
  password: string
  timeoutSec: number
}

export interface SshAdvanced {
  sftp: boolean
  lrzsz: boolean
  trzsz: boolean
  sftpSudo: boolean
  x11: boolean
  enhancedTerm: boolean
  rawTerm: boolean
  recordLog: boolean
  x11Display: string
  sftpCommand: string
  heartbeatSec: number
  connectTimeoutSec: number
  encoding: string
  termType: string
  sftpPath: string
  expireAt: string
}

export interface SshExtras {
  color?: string
  note?: string
  authMode?: SshAuthMode
  privateKeyPath?: string
  privateKeyPass?: string
  tunnels?: SshTunnel[]
  envVars?: SshEnvVar[]
  proxy?: SshProxy
  advanced?: SshAdvanced
}

export function defaultSshProxy(): SshProxy {
  return { mode: 'off', host: '127.0.0.1', port: 7890, username: '', password: '', timeoutSec: 5 }
}

export function defaultSshAdvanced(): SshAdvanced {
  return {
    sftp: true,
    lrzsz: true,
    trzsz: true,
    sftpSudo: false,
    x11: false,
    enhancedTerm: false,
    rawTerm: false,
    recordLog: false,
    x11Display: 'localhost:0.0',
    sftpCommand: 'sudo -S /usr/lib/openssh/sftp-server',
    heartbeatSec: 0,
    connectTimeoutSec: 15,
    encoding: 'UTF-8',
    termType: 'xterm-256color',
    sftpPath: '',
    expireAt: '',
  }
}

export function emptySshTunnel(): SshTunnel {
  return {
    id: crypto.randomUUID(),
    name: '',
    kind: 'local',
    bindHost: '127.0.0.1',
    bindPort: 0,
    destHost: '127.0.0.1',
    destPort: 0,
  }
}

export function emptySshEnv(): SshEnvVar {
  return { id: crypto.randomUUID(), name: '', value: '' }
}

export function mergeSshExtras(extra?: SshExtras | null): Required<Pick<SshExtras, 'authMode' | 'tunnels' | 'envVars'>> & SshExtras {
  return {
    color: extra?.color || '',
    note: extra?.note || '',
    authMode: extra?.authMode || 'password',
    privateKeyPath: extra?.privateKeyPath || '',
    privateKeyPass: extra?.privateKeyPass || '',
    tunnels: extra?.tunnels?.length ? extra.tunnels : [],
    envVars: extra?.envVars?.length ? extra.envVars : [],
    proxy: { ...defaultSshProxy(), ...extra?.proxy },
    advanced: { ...defaultSshAdvanced(), ...extra?.advanced },
  }
}

export function sshConnectFields(profile: {
  host: string
  port: number
  username: string
  password: string
  authMode?: SshAuthMode
  privateKeyPath?: string
  privateKeyPass?: string
  tunnels?: SshTunnel[]
  envVars?: SshEnvVar[]
  proxy?: SshProxy
  advanced?: SshAdvanced
  localPort?: number
  remoteHost?: string
  remotePort?: number
  kind?: string
}) {
  const extra = mergeSshExtras(profile)
  const tunnels = [...(extra.tunnels || [])]
  if (profile.kind === 'ssh-tunnel' && !tunnels.length && profile.localPort) {
    tunnels.push({
      id: 'legacy',
      name: '默认转发',
      kind: 'local',
      bindHost: '127.0.0.1',
      bindPort: profile.localPort,
      destHost: profile.remoteHost || '127.0.0.1',
      destPort: profile.remotePort || 3306,
    })
  }
  return {
    host: profile.host,
    port: profile.port,
    username: profile.username,
    password: profile.password,
    auth_mode: extra.authMode,
    private_key_path: extra.privateKeyPath || undefined,
    private_key_pass: extra.privateKeyPass || undefined,
    timeout_secs: extra.advanced?.connectTimeoutSec || 15,
    keepalive_secs: extra.advanced?.heartbeatSec || 15,
    term_type: extra.advanced?.termType || 'xterm-256color',
    sftp_path: extra.advanced?.sftpPath || undefined,
    env: (extra.envVars || [])
      .filter((item) => item.name.trim())
      .map((item) => ({ name: item.name, value: item.value })),
    tunnels: tunnels
      .filter((item) => !item.disabled && item.bindPort)
      .map((item) => ({
        kind: item.kind,
        bind_host: item.bindHost,
        bind_port: item.bindPort,
        dest_host: item.destHost,
        dest_port: item.destPort,
      })),
    proxy_mode: extra.proxy?.mode || 'off',
    proxy_host: extra.proxy?.host,
    proxy_port: extra.proxy?.port,
    proxy_username: extra.proxy?.username,
    proxy_password: extra.proxy?.password,
  }
}
