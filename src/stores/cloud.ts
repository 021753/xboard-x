import { defineStore } from 'pinia'
import { computed, onScopeDispose, ref, watch } from 'vue'
import {
  cloudChangePassword,
  cloudDeleteAccount,
  cloudGetQuota,
  cloudListDevices,
  cloudListLoginLogs,
  cloudListPlans,
  cloudRevokeDevice,
  cloudLogin,
  cloudLogout,
  cloudMe,
  cloudRedeem,
  cloudRegister,
  cloudResetPassword,
  cloudSendCode,
  syncProfiles,
  vaultGet,
  vaultRemove,
  vaultSet,
  type CloudDevice,
  type CloudLoginLog,
  type CloudPlan,
  type CloudQuota,
  type CloudUser,
  type RegistrationProof,
} from '@/api'
import { useSessionsStore } from '@/stores/sessions'

const TOKEN_KEY = 'xb-cloud-token'
const MODE_KEY = 'xb-data-mode'
const GUEST_QUOTA_KEY = 'xb-cloud-quota-guest'

export type MemberPlan = string

export interface QuotaPromptState {
  category: 'dev' | 'ops' | 'tunnel'
  current: number
  limit: number
}

function readCachedGuestQuota(): { dev: number; ops: number } {
  try {
    const raw = localStorage.getItem(GUEST_QUOTA_KEY)
    if (raw) {
      const parsed = JSON.parse(raw) as { dev?: number; ops?: number }
      const dev = Number(parsed.dev)
      const ops = Number(parsed.ops)
      if (Number.isFinite(dev) && dev >= 0 && Number.isFinite(ops) && ops >= 0) {
        return { dev: Math.floor(dev), ops: Math.floor(ops) }
      }
    }
  } catch {
    /* ignore */
  }
  return { dev: 2, ops: 2 }
}

function writeCachedGuestQuota(dev: number, ops: number) {
  try {
    localStorage.setItem(
      GUEST_QUOTA_KEY,
      JSON.stringify({ dev: Math.max(0, Math.floor(dev)), ops: Math.max(0, Math.floor(ops)) }),
    )
  } catch {
    /* ignore */
  }
}

export const useCloudStore = defineStore('cloud', () => {
  const user = ref<CloudUser | null>(null)
  const busy = ref(false)
  const syncedAt = ref<number | null>(null)
  const catalog = ref<CloudPlan[]>([])
  const devices = ref<CloudDevice[]>([])
  const loginLogs = ref<CloudLoginLog[]>([])
  const loginLogsLoading = ref(false)
  const dataMode = ref<'offline' | 'cloud'>('offline')
  const avatar = ref('')
  const loginAsk = ref(0)
  const upgradeAsk = ref(0)
  const quotaPrompt = ref<QuotaPromptState | null>(null)
  const cachedGuest = readCachedGuestQuota()
  const quota = ref<CloudQuota>({
    logged_in: false,
    tier: 'guest',
    plan_name: '未登录访客',
    plan_expires_at: null,
    dev_conn_limit: cachedGuest.dev,
    ops_conn_limit: cachedGuest.ops,
    device_limit: 1,
    storage_mb: 0,
    guest_dev_conn_limit: cachedGuest.dev,
    guest_ops_conn_limit: cachedGuest.ops,
  })
  let busyDepth = 0

  function avatarKey(id?: number) {
    return `xb-cloud-avatar-${id || user.value?.id || 0}`
  }

  function loadAvatar(id?: number) {
    avatar.value = id ? localStorage.getItem(avatarKey(id)) || '' : ''
  }

  function setAvatar(url: string) {
    const id = user.value?.id
    if (!id) return
    avatar.value = url
    if (url) localStorage.setItem(avatarKey(id), url)
    else localStorage.removeItem(avatarKey(id))
  }

  watch(
    () => user.value?.id,
    (id) => loadAvatar(id),
    { immediate: true },
  )

  const plan = computed<MemberPlan>(() => user.value?.plan_slug || 'free')
  const planName = computed(() => user.value?.plan_name || (plan.value === 'free' ? '基础会员' : plan.value))
  const planExpiresAt = computed(() => user.value?.plan_expires_at || null)

  async function withBusy<T>(fn: () => Promise<T>) {
    busyDepth += 1
    busy.value = true
    try {
      return await fn()
    } finally {
      busyDepth -= 1
      if (busyDepth <= 0) {
        busyDepth = 0
        busy.value = false
      }
    }
  }

  const loggedIn = computed(() => Boolean(user.value?.token))

  function fallbackPlanConnLimit(slug: string) {
    if (slug === 'free') return 3
    if (slug.startsWith('ultra_') || slug === 'life') return 20
    return 10
  }

  const effectiveDevLimit = computed(() => {
    if (!loggedIn.value) return Math.max(0, quota.value.guest_dev_conn_limit)
    if (typeof user.value?.dev_conn_limit === 'number') return Math.max(0, user.value.dev_conn_limit)
    if (quota.value.logged_in) return Math.max(0, quota.value.dev_conn_limit)
    return fallbackPlanConnLimit(plan.value)
  })

  const effectiveOpsLimit = computed(() => {
    if (!loggedIn.value) return Math.max(0, quota.value.guest_ops_conn_limit)
    if (typeof user.value?.ops_conn_limit === 'number') return Math.max(0, user.value.ops_conn_limit)
    if (quota.value.logged_in) return Math.max(0, quota.value.ops_conn_limit)
    return fallbackPlanConnLimit(plan.value)
  })

  const effectiveTunnelLimit = computed(() => {
    if (!loggedIn.value) return 1
    const slug = plan.value
    if (slug === 'free') return 1
    if (slug.startsWith('ultra_') || slug === 'life') return 10
    return 3
  })

  function askLogin() {
    loginAsk.value += 1
  }

  function askUpgrade() {
    if (!loggedIn.value) {
      askLogin()
      return
    }
    upgradeAsk.value += 1
  }

  function triggerQuotaLimit(state: QuotaPromptState) {
    quotaPrompt.value = state
  }

  function closeQuotaPrompt() {
    quotaPrompt.value = null
  }

  async function loadQuota() {
    try {
      const next = await cloudGetQuota(user.value?.token || null)
      quota.value = next
      writeCachedGuestQuota(next.guest_dev_conn_limit, next.guest_ops_conn_limit)
      return next
    } catch {
      return quota.value
    }
  }

  async function refreshUser() {
    const token = user.value?.token
    if (!token) {
      await loadQuota()
      return null
    }
    try {
      const latest = await cloudMe(token)
      if (user.value?.token !== token) return user.value
      user.value = latest
      persistToken(latest.token)
      await loadQuota()
      return latest
    } catch {
      return user.value
    }
  }

  async function bindSessions(ownerId: string | null) {
    syncStatus.value = ''
    const sessions = useSessionsStore()
    await sessions.bindAccount(ownerId)
  }

  let authGeneration = 0
  let cancelRestoreRetry: (() => void) | undefined
  onScopeDispose(() => cancelRestoreRetry?.())

  function scheduleRestoreRetry(generation: number) {
    if (typeof window === 'undefined') return
    // 单独启动 xboard-web 不会触发浏览器的 online 事件。
    const retry = () => {
      if (generation === authGeneration) void restore()
    }
    const timer = window.setTimeout(retry, 30_000)
    window.addEventListener('online', retry)
    cancelRestoreRetry = () => {
      window.clearTimeout(timer)
      window.removeEventListener('online', retry)
      cancelRestoreRetry = undefined
    }
  }

  function persistToken(token: string | null) {
    cancelRestoreRetry?.()
    authGeneration++
    localStorage.removeItem(TOKEN_KEY)
    if (token) {
      void vaultSet('cloud_token', token).catch(() => undefined)
    } else {
      dataMode.value = 'offline'
      void vaultRemove('cloud_token').catch(() => undefined)
    }
  }

  function modeKey(id?: number) {
    return `${MODE_KEY}-${id || user.value?.id || 0}`
  }

  function loadDataMode(id?: number) {
    dataMode.value = localStorage.getItem(modeKey(id)) === 'offline' ? 'offline' : 'cloud'
  }

  function setDataMode(next: 'offline' | 'cloud') {
    dataMode.value = next
    localStorage.setItem(modeKey(), next)
  }

  async function restore() {
    cancelRestoreRetry?.()
    if (user.value) return
    const generation = ++authGeneration
    let token: string | null = null
    try {
      token = await vaultGet('cloud_token')
    } catch {
      token = null
    }
    if (generation !== authGeneration) return
    if (!token) {
      const legacy = localStorage.getItem(TOKEN_KEY)
      if (legacy) {
        token = legacy
        // Keep the legacy copy until the vault confirms the migration.
        try {
          await vaultSet('cloud_token', legacy)
          if (generation !== authGeneration) return
          localStorage.removeItem(TOKEN_KEY)
        } catch {
          if (generation !== authGeneration) return
        }
      }
    }
    if (!token) {
      void loadQuota()
      return
    }
    try {
      const restored = await cloudMe(token)
      if (generation !== authGeneration) return
      user.value = restored
      persistToken(user.value.token)
      loadDataMode(user.value.id)
      await bindSessions(String(user.value.id))
      void loadQuota()
      if (dataMode.value === 'cloud') void syncAll().catch(() => {})
    } catch (error) {
      if (generation !== authGeneration) return
      if (!String(error).startsWith('AUTH_EXPIRED:')) {
        scheduleRestoreRetry(generation)
        return
      }
      user.value = null
      persistToken(null)
      await bindSessions(null)
      void loadQuota()
    }
  }

  async function sendCode(email: string, purpose: 'register' | 'reset') {
    return withBusy(() => cloudSendCode(email, purpose))
  }

  async function resetPassword(email: string, password: string, code: string) {
    return withBusy(() => cloudResetPassword(email, password, code))
  }

  async function register(username: string, password: string, proof: RegistrationProof) {
    return withBusy(async () => {
      user.value = await cloudRegister(username, password, proof)
      persistToken(user.value.token)
      loadDataMode(user.value.id)
      await bindSessions(String(user.value.id))
      void loadQuota()
      if (dataMode.value === 'cloud') void syncAll().catch(() => {})
    })
  }

  async function login(username: string, password: string) {
    return withBusy(async () => {
      user.value = await cloudLogin(username, password)
      persistToken(user.value.token)
      loadDataMode(user.value.id)
      await bindSessions(String(user.value.id))
      void loadQuota()
      if (dataMode.value === 'cloud') void syncAll().catch(() => {})
    })
  }

  async function logout() {
    const token = user.value?.token
    user.value = null
    persistToken(null)
    await bindSessions(null)
    void loadQuota()
    if (token) {
      try {
        await cloudLogout(token)
      } catch {
        /* ignore */
      }
    }
  }

  async function loadDevices() {
    const token = user.value?.token
    if (!token) {
      devices.value = []
      return []
    }
    devices.value = await cloudListDevices(token)
    return devices.value
  }

  async function loadLoginLogs(limit = 50) {
    const token = user.value?.token
    if (!token) {
      loginLogs.value = []
      return []
    }
    loginLogsLoading.value = true
    try {
      loginLogs.value = await cloudListLoginLogs(token, limit)
      return loginLogs.value
    } catch {
      return loginLogs.value
    } finally {
      loginLogsLoading.value = false
    }
  }

  async function revokeDevice(deviceId: string) {
    const token = user.value?.token
    if (!token) throw new Error('请先登录')
    const current = await withBusy(() => cloudRevokeDevice(token, deviceId))
    if (current) {
      user.value = null
      persistToken(null)
      devices.value = []
      await bindSessions(null)
      return true
    }
    await loadDevices()
    return false
  }

  async function loadPlans() {
    try {
      catalog.value = await cloudListPlans()
    } catch {
      catalog.value = []
    }
    return catalog.value
  }

  async function changePassword(password: string) {
    const token = user.value?.token
    if (!token) throw new Error('请先登录')
    return withBusy(() => cloudChangePassword(token, password))
  }

  async function deleteAccount() {
    const token = user.value?.token
    if (!token) throw new Error('请先登录')
    await withBusy(() => cloudDeleteAccount(token))
    user.value = null
    persistToken(null)
    await bindSessions(null)
  }

  async function redeem(code: string) {
    const token = user.value?.token
    if (!token) throw new Error('请先登录')
    return withBusy(async () => {
      user.value = await cloudRedeem(token, code)
      persistToken(user.value.token)
      void loadQuota()
      return user.value
    })
  }

  const syncStatus = ref('')
  async function syncAll(passphrase?: string) {
    const token = user.value?.token
    const owner = String(user.value?.id)
    if (!token || dataMode.value !== 'cloud') throw new Error('请登录并启用云端数据')
    return withBusy(async () => {
      syncStatus.value = '正在同步连接…'
      try {
        const count = await syncProfiles(token, owner, passphrase)
        if (String(user.value?.id) !== owner) return
        await useSessionsStore().reloadProfiles(owner)
        syncedAt.value = Date.now()
        syncStatus.value = `已加密同步 ${count} 条连接`
        return count
      } catch (e) {
        if (String(user.value?.id) === owner) syncStatus.value = String(e)
        throw e
      }
    })
  }

  return {
    user,
    busy,
    loggedIn,
    loginAsk,
    askLogin,
    upgradeAsk,
    askUpgrade,
    quota,
    effectiveDevLimit,
    effectiveOpsLimit,
    effectiveTunnelLimit,
    quotaPrompt,
    triggerQuotaLimit,
    closeQuotaPrompt,
    loadQuota,
    refreshUser,
    syncedAt,
    plan,
    planName,
    planExpiresAt,
    catalog,
    devices,
    loginLogs,
    loginLogsLoading,
    dataMode,
    setDataMode,
    avatar,
    setAvatar,
    restore,
    sendCode,
    resetPassword,
    register,
    login,
    logout,
    loadPlans,
    loadDevices,
    loadLoginLogs,
    revokeDevice,
    changePassword,
    deleteAccount,
    redeem,
    syncStatus,
    syncAll,
  }
})
