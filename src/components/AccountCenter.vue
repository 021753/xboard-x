<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue'
import {
  CameraOutline,
  CheckmarkCircle,
  CheckmarkCircleOutline,
  ChevronForwardOutline,
  CloseOutline,
  CloudOutline,
  DesktopOutline,
  DiamondOutline,
  FlaskOutline,
  GitNetworkOutline,
  KeyOutline,
  LogoApple,
  LogoTux,
  LogoWindows,
  LogOutOutline,
  OpenOutline,
  PhonePortraitOutline,
  RefreshOutline,
  RibbonOutline,
  ServerOutline,
  SettingsOutline,
  ShieldOutline,
  SparklesOutline,
  SyncOutline,
  TimeOutline,
  TrashOutline,
} from '@vicons/ionicons5'
import { NButton, NIcon, NInput, NModal, NQrCode, NSpin, useMessage } from 'naive-ui'
import { open } from '@tauri-apps/plugin-shell'
import {
  cloudNotesPull,
  cloudOrderCreate,
  cloudOrderStatus,
  cloudUploadImage,
  type CloudDevice,
  type CloudNote,
  type CloudPayOrder,
  type CloudPlan,
} from '@/api'
import { useCloudStore } from '@/stores/cloud'
import { useSessionsStore } from '@/stores/sessions'
import { useSettingsStore } from '@/stores/settings'
import TermsModal from '@/components/TermsModal.vue'

const props = defineProps<{ show: boolean }>()
const emit = defineEmits<{ 'update:show': [boolean]; logout: [] }>()

const cloud = useCloudStore()
const sessions = useSessionsStore()
const settingsStore = useSettingsStore()
const message = useMessage()
const noteBytes = ref(0)
const imageBytes = ref(0)
const configBytes = ref(0)
const nav = ref<'vip' | 'data' | 'devices' | 'logs' | 'settings'>('vip')
const payOpen = ref(false)
const paySlug = ref('')
const payMethod = ref<'wxpay' | 'alipay'>('wxpay')
const payOrder = ref<CloudPayOrder | null>(null)
const payLoading = ref(false)
const payError = ref('')
const paySuccess = ref(false)
let payPollTimer = 0
let payReqSeq = 0
const redeemOpen = ref(false)
const license = ref('')
const redeemBusy = ref(false)
const pwdOpen = ref(false)
const pwd = ref('')
const pwd2 = ref('')
const pwdBusy = ref(false)
const delOpen = ref(false)
const delBusy = ref(false)
const kickTarget = ref<CloudDevice | null>(null)
const kickBusy = ref(false)
const modeTarget = ref<'offline' | 'cloud' | null>(null)
const logoutOpen = ref(false)
const termsOpen = ref(false)
const avatarInput = ref<HTMLInputElement | null>(null)
const avatarBusy = ref(false)

function confirmLogout() {
  logoutOpen.value = false
  emit('logout')
}

function cropAvatar(file: File, size = 256): Promise<{ dataUrl: string; b64: string; mime: string }> {
  return new Promise((resolve, reject) => {
    const img = new Image()
    const url = URL.createObjectURL(file)
    img.onload = () => {
      try {
        const canvas = document.createElement('canvas')
        canvas.width = size
        canvas.height = size
        const ctx = canvas.getContext('2d')
        if (!ctx) throw new Error('无法初始化画布')
        const side = Math.min(img.width, img.height)
        const sx = (img.width - side) / 2
        const sy = (img.height - side) / 2
        ctx.drawImage(img, sx, sy, side, side, 0, 0, size, size)
        const mime = 'image/jpeg'
        const dataUrl = canvas.toDataURL(mime, 0.86)
        const comma = dataUrl.indexOf(',')
        resolve({ dataUrl, b64: comma >= 0 ? dataUrl.slice(comma + 1) : dataUrl, mime })
      } catch (err) {
        reject(err)
      } finally {
        URL.revokeObjectURL(url)
      }
    }
    img.onerror = () => {
      URL.revokeObjectURL(url)
      reject(new Error('无法读取该图片'))
    }
    img.src = url
  })
}

async function onPickAvatar(event: Event) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  if (!file.type.startsWith('image/')) {
    message.warning('请选择图片文件')
    return
  }
  if (file.size > 10 * 1024 * 1024) {
    message.warning('图片不能超过 10MB')
    return
  }
  avatarBusy.value = true
  try {
    const { dataUrl, b64, mime } = await cropAvatar(file, 256)
    let finalUrl = dataUrl
    try {
      finalUrl = await cloudUploadImage(`avatar-${cloud.user?.id || 'u'}.jpg`, mime, b64)
    } catch {
      /* 图床不可用时回退到本地压缩后的 Data URL */
    }
    cloud.setAvatar(finalUrl)
    message.success('头像已更新')
  } catch (e) {
    message.error(e instanceof Error ? e.message : String(e))
  } finally {
    avatarBusy.value = false
  }
}

const email = computed(() => cloud.user?.username || '')
const nick = computed(() => cloud.user?.nickname || email.value.split('@')[0] || '用户')
const initial = computed(() => nick.value.slice(0, 1).toUpperCase())
const plan = computed(() => cloud.plan)
const isVip = computed(() => plan.value !== 'free')
const vipTier = computed<'ultra' | 'pro' | 'free'>(() => {
  const s = plan.value
  if (s === 'free') return 'free'
  if (s.startsWith('ultra_') || s === 'life') return 'ultra'
  return 'pro'
})
const vipBadgeText = computed(() => (vipTier.value === 'ultra' ? 'ULTRA' : vipTier.value === 'pro' ? 'PRO' : 'FREE'))

const fallbackPlans: CloudPlan[] = [
  { id: 0, slug: 'free', name: '免费版', subtitle: '满足个人日常开发与运维核心需求', price: 0, period_label: '永久免费', device_limit: 1, storage_mb: 100, dev_conn_limit: 5, ops_conn_limit: 5, features: [], recommended: false },
  { id: 0, slug: 'pro_month', name: '专业版（按月）', subtitle: '', price: 29, period_label: '按月订阅', duration_days: 30, device_limit: 3, storage_mb: 1024, dev_conn_limit: 20, ops_conn_limit: 20, features: [], recommended: true },
  { id: 0, slug: 'pro_year', name: '专业版（按年）', subtitle: '', price: 99, period_label: '按年订阅', duration_days: 365, device_limit: 3, storage_mb: 1024, dev_conn_limit: 20, ops_conn_limit: 20, features: [], recommended: true },
  { id: 0, slug: 'pro_life', name: '专业版（永久）', subtitle: '', price: 499, period_label: '一次买断', duration_days: null, device_limit: 3, storage_mb: 1024, dev_conn_limit: 20, ops_conn_limit: 20, features: [], recommended: true },
  { id: 0, slug: 'ultra_month', name: '旗舰版（按月）', subtitle: '', price: 49, period_label: '按月订阅', duration_days: 30, device_limit: 6, storage_mb: 2048, dev_conn_limit: 0, ops_conn_limit: 0, features: [], recommended: false },
  { id: 0, slug: 'ultra_year', name: '旗舰版（按年）', subtitle: '', price: 499, period_label: '按年订阅', duration_days: 365, device_limit: 6, storage_mb: 2048, dev_conn_limit: 0, ops_conn_limit: 0, features: [], recommended: false },
  { id: 0, slug: 'ultra_life', name: '旗舰版（永久）', subtitle: '', price: 1999, period_label: '一次买断', duration_days: null, device_limit: 6, storage_mb: 2048, dev_conn_limit: 0, ops_conn_limit: 0, features: [], recommended: false },
]

const plans = computed(() => (cloud.catalog.length ? cloud.catalog : fallbackPlans))

const proBilling = ref<'month' | 'year' | 'life'>('year')
const ultraBilling = ref<'month' | 'year' | 'life'>('year')

function findPlan(slug: string, fallbackSlug?: string): CloudPlan {
  const fromCatalog = plans.value.find((p) => p.slug === slug)
    || (fallbackSlug ? plans.value.find((p) => p.slug === fallbackSlug) : undefined)
  if (fromCatalog) return fromCatalog
  return fallbackPlans.find((p) => p.slug === slug) || fallbackPlans[0]
}

const tierCards = computed(() => {
  const freePlan = findPlan('free')
  const proPlan =
    proBilling.value === 'month'
      ? findPlan('pro_month', 'month')
      : proBilling.value === 'year'
        ? findPlan('pro_year', 'year')
        : findPlan('pro_life', 'life')
  const ultraPlan =
    ultraBilling.value === 'month'
      ? findPlan('ultra_month')
      : ultraBilling.value === 'year'
        ? findPlan('ultra_year')
        : findPlan('ultra_life')
  return [
    { key: 'free' as const, en: 'Free', label: '免费版', plan: freePlan, recommended: false, hasToggle: false },
    { key: 'pro' as const, en: 'Pro', label: '专业版', plan: proPlan, recommended: true, hasToggle: true },
    { key: 'ultra' as const, en: 'Ultra', label: '旗舰版', plan: ultraPlan, recommended: false, hasToggle: true },
  ]
})

const selectedPlan = computed(
  () => plans.value.find((item) => item.slug === paySlug.value)
    || tierCards.value.find((t) => t.plan.slug === paySlug.value)?.plan
    || tierCards.value[1].plan,
)

function selectTier(tierKey: 'free' | 'pro' | 'ultra') {
  const card = tierCards.value.find((t) => t.key === tierKey)
  if (card) paySlug.value = card.plan.slug
}

function setTierBilling(tierKey: 'pro' | 'ultra', mode: 'month' | 'year' | 'life') {
  if (tierKey === 'pro') {
    proBilling.value = mode
    paySlug.value =
      mode === 'month'
        ? findPlan('pro_month', 'month').slug
        : mode === 'year'
          ? findPlan('pro_year', 'year').slug
          : findPlan('pro_life', 'life').slug
  } else {
    ultraBilling.value = mode
    paySlug.value =
      mode === 'month'
        ? findPlan('ultra_month').slug
        : mode === 'year'
          ? findPlan('ultra_year').slug
          : findPlan('ultra_life').slug
  }
}

const devUsedCount = computed(
  () => sessions.mysqlProfiles.length + sessions.extraProfiles.length + sessions.redisProfiles.length,
)
const opsUsedCount = computed(() => sessions.ftpProfiles.length)

function formatConnShort(dev?: number, ops?: number) {
  const d = Math.max(0, Number(dev ?? 0))
  const o = Math.max(0, Number(ops ?? 0))
  if (d === 0 && o === 0) return '连接不限'
  if (d === o) return `开发/运维各${d}个`
  const dText = d === 0 ? '不限' : `${d}`
  const oText = o === 0 ? '不限' : `${o}`
  return `开发${dText}/运维${oText}`
}

function formatConnDetail(dev?: number, ops?: number) {
  const d = Math.max(0, Number(dev ?? 0))
  const o = Math.max(0, Number(ops ?? 0))
  if (d === 0 && o === 0) return '开发（数据库/Redis）与运维（SSH/隧道）连接数量无限制'
  const dText = d === 0 ? '不限' : `${d} 个`
  const oText = o === 0 ? '不限' : `${o} 个`
  return `开发连接上限 ${dText}，运维连接上限 ${oText}`
}

function formatStorageShort(mb?: number, slug?: string) {
  const raw = Number(mb ?? 0)
  const effective = raw > 0 ? raw : slug === 'life' ? 2048 : slug === 'free' ? 100 : 1024
  if (effective >= 1024) {
    const gb = effective / 1024
    return `${Number.isInteger(gb) ? gb : gb.toFixed(1)}G空间`
  }
  return `${effective}MB空间`
}

function planQuotaSummary(p: Pick<CloudPlan, 'slug' | 'device_limit' | 'storage_mb' | 'dev_conn_limit' | 'ops_conn_limit'>) {
  const dev = p.device_limit || (p.slug === 'life' ? 6 : p.slug === 'free' ? 1 : 3)
  const connText = formatConnShort(p.dev_conn_limit, p.ops_conn_limit)
  const storage = formatStorageShort(p.storage_mb, p.slug)
  return `${connText} · ${dev}台设备 · ${storage}`
}

const currentQuotaSummary = computed(() => {
  const dLimit = cloud.effectiveDevLimit
  const oLimit = cloud.effectiveOpsLimit
  const dStr = dLimit > 0 ? `${devUsedCount.value}/${dLimit}` : `${devUsedCount.value}/不限`
  const oStr = oLimit > 0 ? `${opsUsedCount.value}/${oLimit}` : `${opsUsedCount.value}/不限`
  const deviceLim = cloud.user?.device_limit || cloud.quota.device_limit || (plan.value === 'life' ? 6 : isVip.value ? 3 : 1)
  const storage = formatStorageShort(cloud.user?.storage_mb || cloud.quota.storage_mb, plan.value)
  return `开发连接 ${dStr} · 运维连接 ${oStr} · ${deviceLim}台设备 · ${storage}`
})

function buildBenefits(targetSlug: string, opts: { devLimit?: number; opsLimit?: number; deviceLimit?: number; storageMb?: number }) {
  const vip = targetSlug !== 'free'
  const isUltra = targetSlug.startsWith('ultra_') || targetSlug === 'life'
  const dLim = opts.devLimit ?? (isUltra ? 20 : vip ? 10 : 3)
  const oLim = opts.opsLimit ?? (isUltra ? 20 : vip ? 10 : 3)
  const devDevices = opts.deviceLimit || (isUltra ? 6 : vip ? 3 : 1)
  const storageText = formatStorageShort(opts.storageMb, targetSlug).replace('空间', '')
  const tunnelCount = isUltra ? 10 : vip ? 3 : 1

  return [
    {
      key: 'connections',
      icon: DesktopOutline,
      title: '开发与运维连接',
      desc: formatConnDetail(dLim, oLim),
      free: true,
      tag: formatConnShort(dLim, oLim),
    },
    {
      key: 'tunnel',
      icon: GitNetworkOutline,
      title: '内网穿透',
      desc: vip ? `最多 ${tunnelCount} 条隧道 · 实时流量监控` : '免费 1 条，VIP 最高 10 条隧道',
      free: true,
      tag: vip ? `${tunnelCount} 条` : '免费 1 条',
    },
    {
      key: 'cloud',
      icon: CloudOutline,
      title: '端到端加密云存储',
      desc: vip ? `${storageText} 云空间，图床/云笔记/配置同步` : `免费 ${storageText}，VIP 最高 2GB`,
      free: true,
      tag: storageText,
    },
    {
      key: 'sync',
      icon: SyncOutline,
      title: '多设备实时同步',
      desc: vip ? `最多 ${devDevices} 台设备同时在线，连接与配置自动漫游` : `当前 ${devDevices} 台设备，升级 VIP 支持 3–6 台`,
      free: false,
      tag: `${devDevices} 台设备`,
    },
    {
      key: 'ai',
      icon: SparklesOutline,
      title: 'AI 助手与工具箱',
      desc: 'AI 查库写 SQL、AI 运维诊断、批量去背景与文件转换',
      free: false,
      tag: 'VIP 专享',
    },
    {
      key: 'ops',
      icon: ServerOutline,
      title: '运维与压测增强',
      desc: '多服务器 Docker / 站点一键部署、SSL 自动续期与高并发压测',
      free: false,
      tag: 'VIP 专享',
    },
    {
      key: 'beta',
      icon: FlaskOutline,
      title: '内测与优先支持',
      desc: '抢先体验新版本功能，问题反馈优先响应处理',
      free: false,
      tag: '优先响应',
    },
    {
      key: 'badge',
      icon: RibbonOutline,
      title: 'VIP 专属徽章',
      desc: '尊贵会员身份标识，全桌面端（Win/Mac/Linux）通用',
      free: false,
      tag: '全桌面端',
    },
    {
      key: 'privacy',
      icon: ShieldOutline,
      title: '团队与私有化部署',
      desc: '支持团队共享连接池与私有化同步服务',
      free: false,
      soon: true,
      tag: '规划中',
    },
  ]
}

const benefits = computed(() =>
  buildBenefits(plan.value, {
    devLimit: cloud.effectiveDevLimit,
    opsLimit: cloud.effectiveOpsLimit,
    deviceLimit: cloud.user?.device_limit || cloud.quota.device_limit,
    storageMb: cloud.user?.storage_mb || cloud.quota.storage_mb,
  }),
)

const payBenefits = computed(() => {
  const p = selectedPlan.value
  return buildBenefits(p?.slug || 'year', {
    devLimit: p?.dev_conn_limit,
    opsLimit: p?.ops_conn_limit,
    deviceLimit: p?.device_limit,
    storageMb: p?.storage_mb,
  }).filter((b) => !b.soon)
})

const navItems = [
  { key: 'vip' as const, label: '会员权益', icon: DiamondOutline },
  { key: 'data' as const, label: '数据管理', icon: CloudOutline },
  { key: 'devices' as const, label: '登录设备', icon: PhonePortraitOutline },
  { key: 'logs' as const, label: '登录日志', icon: TimeOutline },
  { key: 'settings' as const, label: '账号设置', icon: SettingsOutline },
]

function loginActionMeta(action: string) {
  switch (action) {
    case 'register':
      return { label: '注册登录', cls: 'is-login' }
    case 'logout':
      return { label: '退出登录', cls: 'is-logout' }
    case 'kick':
      return { label: '踢出设备', cls: 'is-kick' }
    default:
      return { label: '密码登录', cls: 'is-login' }
  }
}

let openRefreshTimer = 0
watch(
  () => props.show,
  (show) => {
    window.clearTimeout(openRefreshTimer)
    if (show) {
      openRefreshTimer = window.setTimeout(() => {
        if (!props.show) return
        void cloud.refreshUser()
        void cloud.loadPlans()
        if (nav.value === 'data') void refreshUsage()
        if (nav.value === 'devices') void cloud.loadDevices()
        if (nav.value === 'logs') void cloud.loadLoginLogs()
      }, 60)
    }
  },
)

watch(nav, (value) => {
  if (!props.show) return
  if (value === 'devices') void cloud.loadDevices()
  if (value === 'logs') void cloud.loadLoginLogs()
  if (value === 'data') void refreshUsage()
})

const qrContent = computed(() => payOrder.value?.qrcode || payOrder.value?.payurl || '')

function stopPayPoll() {
  if (payPollTimer) {
    window.clearInterval(payPollTimer)
    payPollTimer = 0
  }
}

async function pollPayOrder(orderNo: string, queryToken: string, seq: number) {
  if (!payOpen.value || seq !== payReqSeq) return
  try {
    const res = await cloudOrderStatus(orderNo, queryToken)
    if (!payOpen.value || seq !== payReqSeq) return
    if (payOrder.value && res.qrcode && !payOrder.value.qrcode) {
      payOrder.value = { ...payOrder.value, qrcode: res.qrcode, payurl: res.payurl || payOrder.value.payurl }
    }
    if (res.status === 'paid' && res.licenseCode) {
      stopPayPoll()
      paySuccess.value = true
      try {
        await cloud.redeem(res.licenseCode)
        message.success('支付成功，会员权益已自动生效！')
      } catch (e) {
        message.warning(`支付成功（激活码 ${res.licenseCode}），自动兑换失败：${String(e)}`)
      }
      window.setTimeout(() => {
        if (paySuccess.value) payOpen.value = false
      }, 1600)
    }
  } catch {
    /* 轮询单次网络波动忽略 */
  }
}

async function createPayOrder() {
  stopPayPoll()
  paySuccess.value = false
  payError.value = ''
  payOrder.value = null
  const seq = ++payReqSeq

  if (!plans.value.some((p) => p.id > 0)) {
    payLoading.value = true
    try {
      await cloud.loadPlans()
    } catch {
      /* ignore */
    }
  }
  if (!payOpen.value || seq !== payReqSeq) return

  const target = selectedPlan.value
  if (!target || target.price <= 0 || target.slug === 'free') {
    payLoading.value = false
    return
  }
  if (target.id <= 0) {
    payLoading.value = false
    payError.value = '暂未获取到可用套餐信息，请稍后重试'
    return
  }
  const userEmail = email.value.trim()
  if (!userEmail.includes('@')) {
    payLoading.value = false
    payError.value = '当前账号未绑定有效邮箱，请先登录邮箱账号'
    return
  }

  payLoading.value = true
  try {
    const order = await cloudOrderCreate(target.id, userEmail, payMethod.value)
    if (!payOpen.value || seq !== payReqSeq) return
    payOrder.value = order
    if (order.orderNo && order.queryToken) {
      payPollTimer = window.setInterval(() => {
        void pollPayOrder(order.orderNo, order.queryToken, seq)
      }, 2500)
    }
  } catch (e) {
    if (seq !== payReqSeq) return
    payError.value = e instanceof Error ? e.message : String(e)
  } finally {
    if (seq === payReqSeq) payLoading.value = false
  }
}

async function openPayUrl() {
  const url = payOrder.value?.payurl || 'https://xboard.com.cn/pricing'
  try {
    await open(url)
  } catch (e) {
    message.error(String(e))
  }
}

async function openPay() {
  if (!plans.value.some((p) => p.id > 0)) {
    await cloud.loadPlans().catch(() => undefined)
  }
  proBilling.value = 'year'
  ultraBilling.value = 'year'
  paySlug.value = tierCards.value[1]?.plan.slug || plans.value.find((item) => item.recommended && item.price > 0)?.slug || ''
  payOpen.value = true
}

watch([payOpen, paySlug, payMethod], ([opened]) => {
  if (!opened) {
    stopPayPoll()
    payReqSeq += 1
    return
  }
  void createPayOrder()
})

onUnmounted(() => {
  stopPayPoll()
})

function planLabel() {
  return cloud.planName
}

function priceText(value: number) {
  return Number.isInteger(value) ? String(value) : value.toFixed(1)
}

const storageLimit = computed(() => {
  const slug = cloud.plan
  if (slug === 'life') return 2048 * 1024 * 1024
  if (slug === 'year' || slug === 'month') return 1024 * 1024 * 1024
  return 100 * 1024 * 1024
})

const connectionBytes = computed(() => {
  try {
    return new Blob([JSON.stringify(sessions.dumpAllProfiles())]).size
  } catch {
    return 0
  }
})

function utf8Bytes(text: string) {
  return new Blob([text]).size
}

async function refreshUsage() {
  // 1. 读取云笔记（优先云端，回退本地缓存），并拆分出内嵌 base64 图片体积
  let notes: CloudNote[] = []
  const token = cloud.user?.token
  if (token && cloud.dataMode === 'cloud') {
    try {
      notes = await cloudNotesPull(token)
    } catch {
      notes = []
    }
  }
  if (!notes.length) {
    try {
      const raw = localStorage.getItem(`xb-cloud-notes:${cloud.user?.id || 'local'}`)
      const parsed = raw ? (JSON.parse(raw) as CloudNote[]) : []
      if (Array.isArray(parsed)) notes = parsed
    } catch {
      notes = []
    }
  }
  let notesSize = 0
  let embeddedImgSize = 0
  const dataImgRe = /data:image\/[a-z0-9.+-]+;base64,([A-Za-z0-9+/=]+)/gi
  for (const item of notes) {
    if (item.deleted) continue
    const content = item.content || ''
    let match: RegExpExecArray | null
    dataImgRe.lastIndex = 0
    while ((match = dataImgRe.exec(content)) !== null) {
      embeddedImgSize += Math.floor((match[1].length * 3) / 4)
    }
    const stripped = content.replace(dataImgRe, '')
    notesSize += utf8Bytes(`${item.title || ''}\n${stripped}`)
  }
  noteBytes.value = notesSize

  // 2. 统计图床历史图片体积 + 笔记内嵌图片体积
  let bedSize = 0
  try {
    const rawBed = localStorage.getItem('xb-image-bed')
    const bed = rawBed ? (JSON.parse(rawBed) as Array<{ size?: number }>) : []
    if (Array.isArray(bed)) {
      bedSize = bed.reduce((sum, item) => sum + (Number(item?.size) || 0), 0)
    }
  } catch {
    bedSize = 0
  }
  imageBytes.value = bedSize + embeddedImgSize

  // 3. 统计配置体积（应用设置 + 部署配置 + 接口集合）
  let cfgSize = 0
  try {
    cfgSize += utf8Bytes(JSON.stringify(settingsStore.settings || {}))
    for (const key of ['xb-ssh-deploy-v1', 'xb-api-collections-v1', 'xb-api-saved-v1']) {
      const val = localStorage.getItem(key)
      if (val) cfgSize += utf8Bytes(val)
    }
  } catch {
    /* ignore */
  }
  configBytes.value = cfgSize
}

const usageSlices = computed(() => {
  const conn = connectionBytes.value
  const notes = noteBytes.value
  const images = imageBytes.value
  const cfg = configBytes.value
  const used = conn + notes + images + cfg
  const remain = Math.max(0, storageLimit.value - used)
  return [
    { key: 'conn', label: '连接', color: '#3b82f6', bytes: conn },
    { key: 'notes', label: '云笔记', color: '#8b5cf6', bytes: notes },
    { key: 'images', label: '图片', color: '#06b6d4', bytes: images },
    { key: 'cfg', label: '配置', color: '#ec4899', bytes: cfg },
    { key: 'free', label: '剩余空间', color: '#43b56a', bytes: remain },
  ]
})

const donut = computed(() => {
  const total = Math.max(1, usageSlices.value.reduce((sum, item) => sum + item.bytes, 0))
  const radius = 52
  const circ = 2 * Math.PI * radius
  let offset = 0
  return usageSlices.value.map((item) => {
    const len = (item.bytes / total) * circ
    const slice = { ...item, radius, circ, dash: `${len} ${circ}`, offset: -offset }
    offset += len
    return slice
  })
})

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(bytes >= 10240 ? 0 : 1)} KB`
  return `${(bytes / 1024 / 1024).toFixed(bytes >= 10 * 1024 * 1024 ? 0 : 1)} MB`
}

const syncSecret = ref('')
const syncRepeat = ref('')
function clearSyncFields() {
  syncSecret.value = ''
  syncRepeat.value = ''
}
watch([() => props.show, () => cloud.user?.id, nav], clearSyncFields)
async function syncConnections() {
  if (syncSecret.value !== syncRepeat.value) return message.warning('两次口令不一致')
  try {
    await cloud.syncAll(syncSecret.value || undefined)
    message.success('连接同步完成')
  } catch (e) {
    message.warning(String(e))
  } finally {
    clearSyncFields()
  }
}

function askMode(next: 'offline' | 'cloud') {
  if (cloud.dataMode === next) return
  modeTarget.value = next
}

async function confirmMode() {
  if (!modeTarget.value) return
  const next = modeTarget.value
  cloud.setDataMode(next)
  modeTarget.value = null
  if (next === 'cloud' && cloud.loggedIn) {
    try {
      await cloud.syncAll()
    } catch (e) {
      message.warning(`已切换为云端数据，同步未完成：${String(e)}`)
      return
    }
  }
  message.success(next === 'cloud' ? '已切换为云端数据' : '已切换为离线数据')
}

function openRedeem() {
  license.value = ''
  redeemOpen.value = true
}

async function redeem() {
  redeemBusy.value = true
  try {
    await cloud.redeem(license.value)
    redeemOpen.value = false
    payOpen.value = false
    message.success(`已开通${cloud.planName}`)
  } catch (e) {
    message.error(String(e))
  } finally {
    redeemBusy.value = false
  }
}

function openPwd() {
  pwd.value = ''
  pwd2.value = ''
  pwdOpen.value = true
}

async function submitPwd() {
  if (pwd.value.trim().length < 8) {
    message.error('密码至少 8 位字母、数字或特殊字符组合')
    return
  }
  if (pwd.value !== pwd2.value) {
    message.error('两次输入的密码不一致')
    return
  }
  pwdBusy.value = true
  try {
    await cloud.changePassword(pwd.value)
    pwdOpen.value = false
    message.success('密码已修改，其他设备需要重新登录')
  } catch (e) {
    message.error(String(e))
  } finally {
    pwdBusy.value = false
  }
}

function deviceIcon(platform: string) {
  if (platform === 'mac') return LogoApple
  if (platform === 'windows') return LogoWindows
  if (platform === 'linux') return LogoTux
  return DesktopOutline
}

function openKick(item: CloudDevice) {
  kickTarget.value = item
}

async function confirmKick() {
  const item = kickTarget.value
  if (!item) return
  kickBusy.value = true
  try {
    const current = await cloud.revokeDevice(item.id)
    kickTarget.value = null
    if (current) {
      emit('update:show', false)
      message.success('已退出当前设备')
    } else {
      message.success(`已将「${item.name}」退出登录`)
    }
  } catch (e) {
    message.error(String(e))
  } finally {
    kickBusy.value = false
  }
}

async function submitDelete() {
  delBusy.value = true
  try {
    await cloud.deleteAccount()
    delOpen.value = false
    emit('update:show', false)
    message.success('账号已删除')
  } catch (e) {
    message.error(String(e))
  } finally {
    delBusy.value = false
  }
}

</script>

<template>
  <NModal :show="props.show" :auto-focus="false" :trap-focus="false" :z-index="4400" @update:show="emit('update:show', $event)">
    <div class="center-win">
      <header class="center-hero">
        <button
          type="button"
          class="avatar lg avatar-btn"
          :disabled="avatarBusy"
          title="点击更换头像"
          @click="avatarInput?.click()"
        >
          <img v-if="cloud.avatar" :src="cloud.avatar" alt="" class="avatar-img" />
          <span v-else>{{ initial }}</span>
          <span class="avatar-mask" :class="{ show: avatarBusy }">
            <NIcon :size="18"><CameraOutline /></NIcon>
          </span>
        </button>
        <input ref="avatarInput" type="file" accept="image/*" hidden @change="onPickAvatar" />
        <div class="hero-meta">
          <div class="hero-name-row">
            <strong>{{ nick }}</strong>
            <span class="vip-pill" :class="vipTier" :title="cloud.planName">
              <svg v-if="vipTier !== 'free'" class="vip-crown" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
                <path d="M2.2 12.2h11.6l.9-7.1-3.3 2.6L8 3.2 4.6 7.7 1.3 5.1l.9 7.1zm.4 1.3h10.8a.6.6 0 0 0 0-1.2H2.6a.6.6 0 0 0 0 1.2z" />
              </svg>
              {{ vipBadgeText }}
            </span>
          </div>
          <span>{{ email }}</span>
        </div>
        <button type="button" class="hero-out" title="关闭" @click="emit('update:show', false)">
          <NIcon :size="18"><CloseOutline /></NIcon>
        </button>
      </header>
      <div class="center-body">
        <aside>
          <button
            v-for="item in navItems"
            :key="item.key"
            type="button"
            :class="{ on: nav === item.key }"
            @click="nav = item.key"
          >
            <NIcon :size="16"><component :is="item.icon" /></NIcon>
            {{ item.label }}
          </button>
          <button type="button" class="nav-logout" @click="logoutOpen = true">
            <NIcon :size="16"><LogOutOutline /></NIcon>
            退出登录
          </button>
        </aside>
        <section v-if="nav === 'vip'" class="pane">
          <div class="vip-banner">
            <div>
              <h3>{{ planLabel() }}</h3>
              <p>
                {{ isVip ? '已解锁高级会员权益' : '升级高级会员，解锁更多连接数与 VIP 权益' }}
                <span v-if="cloud.planExpiresAt"> · 到期 {{ cloud.planExpiresAt }}</span>
              </p>
              <p class="vip-quota-line">{{ currentQuotaSummary }}</p>
            </div>
            <div class="vip-actions">
              <button type="button" class="old-tip" @click="openRedeem">兑换激活码</button>
              <NButton type="primary" size="small" @click="openPay">{{ isVip ? '管理套餐' : '立即升级' }}</NButton>
            </div>
          </div>
          <h4>会员权益</h4>
          <div class="benefit-grid">
            <article v-for="item in benefits" :key="item.key" :class="{ locked: !item.free && !isVip }">
              <span class="b-icon"><NIcon :size="22"><component :is="item.icon" /></NIcon></span>
              <strong>{{ item.title }}</strong>
              <p>{{ item.desc }}</p>
              <small v-if="item.soon">规划中</small>
              <small v-else-if="item.free || isVip" class="ok">
                {{ item.tag ? `${item.tag} · 已解锁` : '已解锁' }}
              </small>
              <small v-else>{{ item.tag || 'VIP 专享' }}</small>
            </article>
          </div>
          <p class="foot-tip">* 升级高级会员可获得更多云端存储空间</p>
        </section>
        <section v-else-if="nav === 'data'" class="pane data-pane">
          <h4 class="quiet">数据模式</h4>
          <button type="button" class="mode-card" :class="{ on: cloud.dataMode === 'offline' }" @click="askMode('offline')">
            <div>
              <strong>离线数据</strong>
              <p>数据将不会上传到云端，您仅可以在当前设备访问和编辑这些数据（包括未登录状态）。</p>
            </div>
            <NIcon v-if="cloud.dataMode === 'offline'" :size="22" class="gold"><CheckmarkCircleOutline /></NIcon>
          </button>
          <button type="button" class="mode-card" :class="{ on: cloud.dataMode === 'cloud' }" @click="askMode('cloud')">
            <div>
              <strong>云端数据</strong>
              <p>数据将会同步到云端，您可以在不同设备上访问和实时编辑这些数据。</p>
            </div>
            <NIcon v-if="cloud.dataMode === 'cloud'" :size="22" class="gold"><CheckmarkCircleOutline /></NIcon>
          </button>
          <section v-if="cloud.loggedIn && cloud.dataMode === 'cloud'" style="display:grid;gap:8px;margin:16px 0">
            <strong>连接加密同步</strong>
            <small>首次同步会加密迁移云端已有凭据。请设置独立口令并妥善保管，各设备使用同一口令，忘记后无法从云端找回。此设备会保存受本机密钥保护的同步密钥。</small>
            <NInput type="password" v-model:value="syncSecret" placeholder="同步口令（至少 12 位，已设置可留空）" />
            <NInput v-if="syncSecret" type="password" v-model:value="syncRepeat" placeholder="再次输入同步口令" />
            <NButton :loading="cloud.busy" @click="syncConnections">同步连接</NButton>
            <small role="status">{{ cloud.syncStatus }}</small>
          </section>
          <div class="usage-head">
            <h4 class="quiet">云端用量</h4>
            <button type="button" class="more-space" @click="openPay">更多空间?</button>
          </div>
          <div class="usage-box">
            <svg class="donut" viewBox="0 0 160 160" aria-hidden="true">
              <circle cx="80" cy="80" r="52" fill="none" stroke="var(--xb-surface-inset)" stroke-width="32" />
              <circle
                v-for="item in donut.filter((slice) => slice.bytes > 0)"
                :key="item.key"
                cx="80"
                cy="80"
                :r="item.radius"
                fill="none"
                :stroke="item.color"
                stroke-width="32"
                stroke-linecap="butt"
                :stroke-dasharray="item.dash"
                :stroke-dashoffset="item.offset"
                transform="rotate(-90 80 80)"
              />
            </svg>
            <ul class="usage-legend">
              <li v-for="item in usageSlices" :key="item.key">
                <i :style="{ background: item.color }" />
                <span>{{ item.label }} {{ formatBytes(item.bytes) }}</span>
              </li>
            </ul>
          </div>
        </section>
        <section v-else-if="nav === 'devices'" class="pane">
          <h4>我的设备</h4>
          <div class="device-list">
            <div
              v-for="item in cloud.devices"
              :key="item.id"
              class="device-card"
              :class="{ current: item.current }"
            >
              <span class="os-ico">
                <NIcon :size="22"><component :is="deviceIcon(item.platform)" /></NIcon>
              </span>
              <div>
                <strong>{{ item.name }}</strong>
                <p>
                  {{ item.current ? '当前设备' : item.last_seen ? `最近活跃 ${item.last_seen}` : '已登录' }}
                  <template v-if="item.ip"> · {{ item.ip }}</template>
                  <template v-if="item.location"> · {{ item.location }}</template>
                </p>
              </div>
              <NIcon v-if="item.current" :size="20" class="ok"><CheckmarkCircle /></NIcon>
              <button
                v-else
                type="button"
                class="device-kick-btn"
                @click="openKick(item)"
              >
                <NIcon :size="14"><LogOutOutline /></NIcon>
                退出
              </button>
            </div>
            <p v-if="!cloud.devices.length" class="lead">暂无登录设备</p>
          </div>
        </section>
        <section v-else-if="nav === 'logs'" class="pane">
          <div class="pane-head-row">
            <h4>登录日志</h4>
            <button
              type="button"
              class="pane-refresh-btn"
              :disabled="cloud.loginLogsLoading"
              @click="cloud.loadLoginLogs()"
            >
              <NIcon :size="14" :class="{ spin: cloud.loginLogsLoading }"><RefreshOutline /></NIcon>
              刷新
            </button>
          </div>
          <div class="log-list">
            <div v-for="item in cloud.loginLogs" :key="item.id" class="log-card">
              <span class="os-ico">
                <NIcon :size="20"><component :is="deviceIcon(item.platform)" /></NIcon>
              </span>
              <div class="log-main">
                <div class="log-top">
                  <strong>{{ item.device_name }}</strong>
                  <span class="log-tag" :class="loginActionMeta(item.action).cls">
                    {{ loginActionMeta(item.action).label }}
                  </span>
                </div>
                <p>
                  <span>{{ item.created_at }}</span>
                  <template v-if="item.ip"> · {{ item.ip }}</template>
                  <template v-if="item.location"> · {{ item.location }}</template>
                </p>
              </div>
            </div>
            <p v-if="!cloud.loginLogsLoading && !cloud.loginLogs.length" class="lead">暂无登录日志</p>
          </div>
        </section>
        <section v-else class="pane">
          <h4>账号安全</h4>
          <div class="set-list">
            <button type="button" class="set-item" @click="openPwd">
              <NIcon :size="18"><KeyOutline /></NIcon>
              <span>修改密码</span>
              <NIcon :size="16" class="chev"><ChevronForwardOutline /></NIcon>
            </button>
            <button type="button" class="set-item danger" @click="delOpen = true">
              <NIcon :size="18"><TrashOutline /></NIcon>
              <span>删除账号</span>
              <NIcon :size="16" class="chev"><ChevronForwardOutline /></NIcon>
            </button>
          </div>
        </section>
      </div>
    </div>
  </NModal>

  <NModal v-model:show="payOpen" :auto-focus="false" :trap-focus="false" :z-index="4500">
    <div class="pay-win pay-modal">
      <header class="pay-head">
        <div>
          <h3 class="pay-heading">开通会员</h3>
          <p class="pay-sub">一次付费无自动续费，全桌面端通用，支付完成后自动激活会员</p>
        </div>
        <button type="button" class="pay-close" title="关闭" @click="payOpen = false">
          <NIcon :size="18"><CloseOutline /></NIcon>
        </button>
      </header>
      <div class="pay-split">
        <div class="pay-left">
          <div class="pay-plans">
            <div
              v-for="card in tierCards"
              :key="card.key"
              role="button"
              tabindex="0"
              class="plan-card"
              :class="{ on: selectedPlan.slug === card.plan.slug, rec: card.recommended, 'plan-grid-bg': card.recommended }"
              @click="selectTier(card.key)"
              @keydown.enter.prevent="selectTier(card.key)"
            >
              <div class="plan-card-top">
                <span class="plan-en">{{ card.en }}</span>
                <span v-if="card.recommended" class="plan-badge-pill">推荐方案</span>
              </div>
              <div v-if="card.hasToggle" class="plan-toggle" @click.stop>
                <button
                  type="button"
                  :class="{ on: (card.key === 'pro' ? proBilling : ultraBilling) === 'month' }"
                  @click="setTierBilling(card.key as 'pro' | 'ultra', 'month')"
                >按月</button>
                <button
                  type="button"
                  :class="{ on: (card.key === 'pro' ? proBilling : ultraBilling) === 'year' }"
                  @click="setTierBilling(card.key as 'pro' | 'ultra', 'year')"
                >按年</button>
                <button
                  type="button"
                  :class="{ on: (card.key === 'pro' ? proBilling : ultraBilling) === 'life' }"
                  @click="setTierBilling(card.key as 'pro' | 'ultra', 'life')"
                >永久</button>
              </div>
              <div v-else class="plan-toggle-spacer" />
              <span class="plan-name">{{ card.label }}</span>
              <strong class="plan-price">
                <em>¥</em>{{ priceText(card.plan.price) }}
                <small class="plan-period-inline">{{ card.plan.period_label }}</small>
              </strong>
              <span class="plan-quota">{{ planQuotaSummary(card.plan) }}</span>
            </div>
          </div>
          <div class="pay-sec-head">
            <h4>会员权益</h4>
            <span v-if="selectedPlan" class="pay-sec-meta">
              {{ selectedPlan.name }} · {{ planQuotaSummary(selectedPlan) }}
            </span>
          </div>
          <div class="pay-list">
            <div v-for="item in payBenefits" :key="item.key" class="pay-perk">
              <span class="pay-perk-ico"><NIcon :size="17"><component :is="item.icon" /></NIcon></span>
              <div class="pay-perk-body">
                <div class="pay-perk-top">
                  <strong>{{ item.title }}</strong>
                  <span v-if="item.tag" class="pay-perk-tag">{{ item.tag }}</span>
                </div>
                <p>{{ item.desc }}</p>
              </div>
            </div>
          </div>
        </div>

        <aside class="pay-right">
          <div class="pay-methods">
            <button
              type="button"
              class="pay-method-btn"
              :class="{ on: payMethod === 'wxpay' }"
              @click="payMethod = 'wxpay'"
            >
              <svg class="pay-logo" viewBox="0 0 24 24" aria-hidden="true">
                <rect width="24" height="24" rx="5" fill="#07C160" />
                <path
                  fill="#FFFFFF"
                  d="M9.6 6.2c-3.1 0-5.6 2.1-5.6 4.7 0 1.5.8 2.8 2.1 3.6l-.5 1.7 1.9-1c.7.2 1.4.3 2.1.3h.4c-.1-.4-.2-.8-.2-1.2 0-2.5 2.4-4.5 5.4-4.5h.4c-.5-2.1-2.9-3.6-6-3.6zm-1.9 3.7a.85.85 0 1 1 0-1.7.85.85 0 0 1 0 1.7zm3.8 0a.85.85 0 1 1 0-1.7.85.85 0 0 1 0 1.7zm3.7.7c-2.6 0-4.7 1.7-4.7 3.9s2.1 3.9 4.7 3.9c.6 0 1.2-.1 1.7-.3l1.6.8-.4-1.4c1.1-.7 1.8-1.8 1.8-3 0-2.2-2.1-3.9-4.7-3.9zm-1.6 3.1a.7.7 0 1 1 0-1.4.7.7 0 0 1 0 1.4zm3.2 0a.7.7 0 1 1 0-1.4.7.7 0 0 1 0 1.4z"
                />
              </svg>
              微信支付
            </button>
            <button
              type="button"
              class="pay-method-btn"
              :class="{ on: payMethod === 'alipay' }"
              @click="payMethod = 'alipay'"
            >
              <svg class="pay-logo" viewBox="0 0 24 24" aria-hidden="true">
                <rect width="24" height="24" rx="5" fill="#1677FF" />
                <path
                  fill="#FFFFFF"
                  d="M19.8 15.6c-1.8-.6-3.7-1.4-4.8-1.9.7-1.2 1.2-2.6 1.5-4.1h-3.6V8.2h4.4V7h-4.4V4.8h-1.8c-.2 0-.3.1-.3.3V7H6.6v1.2h4.2v1.4H7.3v1.2h7c-.3 1-.7 2-1.2 2.8-1.5-.6-3.1-1-4.3-.9-1.9.2-3 1.4-2.8 3 .2 1.7 1.7 2.8 3.8 2.8 1.9 0 3.5-1 4.6-2.5 1.3.7 3.5 1.7 5.4 2.5v-2.9zm-10 1.6c-1.4 0-2.2-.6-2.2-1.5 0-.9.8-1.5 2-1.5 1 0 2.1.4 3.2 1-.8 1.2-1.9 2-3 2z"
                />
              </svg>
              支付宝
            </button>
          </div>

          <div v-if="selectedPlan" class="pay-summary">
            <div class="pay-amount"><em>¥</em>{{ priceText(selectedPlan.price) }}</div>
            <div class="pay-amount-meta">{{ selectedPlan.name }} · {{ selectedPlan.period_label }}</div>
          </div>

          <div class="pay-qr-box">
            <div v-if="selectedPlan.price <= 0 || selectedPlan.slug === 'free'" class="pay-qr-state">
              <strong>免费版 · ¥0</strong>
              <span>永久免费使用基础功能</span>
              <NButton size="small" type="primary" style="margin-top: 6px" @click="selectTier('pro')">
                选择 Pro 专业版升级
              </NButton>
            </div>
            <div v-else-if="paySuccess" class="pay-qr-state ok">
              <NIcon :size="38"><CheckmarkCircle /></NIcon>
              <strong>支付成功</strong>
              <span>会员权益已自动激活</span>
            </div>
            <div v-else-if="payLoading" class="pay-qr-state">
              <NSpin size="medium" />
              <span>正在拉起支付…</span>
            </div>
            <div v-else-if="payError" class="pay-qr-state err">
              <p>{{ payError }}</p>
              <NButton size="small" @click="createPayOrder">
                <template #icon><NIcon><RefreshOutline /></NIcon></template>
                重新获取
              </NButton>
            </div>
            <div v-else-if="qrContent" class="pay-qr-code">
              <NQrCode :value="qrContent" :size="168" :padding="6" color="#111111" background-color="#ffffff" />
            </div>
            <div v-else class="pay-qr-state">
              <span>暂无收款码</span>
              <NButton size="small" @click="createPayOrder">点击刷新</NButton>
            </div>
          </div>

          <p class="pay-qr-tip">
            <template v-if="paySuccess">感谢支持，窗口即将自动关闭</template>
            <template v-else-if="qrContent">
              请使用<strong>{{ payMethod === 'alipay' ? '支付宝' : '微信' }}</strong>扫一扫完成支付
            </template>
            <template v-else>选择套餐后自动生成收款码</template>
          </p>

          <div v-if="payOrder?.payurl && !paySuccess" class="pay-alt-link">
            <button type="button" class="link-btn" @click="openPayUrl">
              <NIcon :size="13"><OpenOutline /></NIcon>
              浏览器打开支付页
            </button>
            <button type="button" class="link-btn" :disabled="payLoading" @click="createPayOrder">
              <NIcon :size="13"><RefreshOutline /></NIcon>
              刷新二维码
            </button>
          </div>

          <div class="pay-right-foot">
            <NButton block size="small" secondary @click="openRedeem">已有激活码？立即兑换</NButton>
            <p class="pay-terms">
              支付即同意 <a href="#" @click.prevent="termsOpen = true">《服务条款》</a>，过期不自动续费
            </p>
          </div>
        </aside>
      </div>
    </div>
  </NModal>

  <NModal v-model:show="redeemOpen" :auto-focus="true" :trap-focus="false" :z-index="4600">
    <div class="pay-win redeem-win">
      <header class="pay-title">兑换激活码</header>
      <p class="pay-note">把官网购买邮件里的激活码粘贴到这里，例如 XB-XXXX-XXXX-XXXX。</p>
      <NInput v-model:value="license" placeholder="XB-XXXX-XXXX-XXXX" size="large" />
      <NButton type="primary" block size="large" :loading="redeemBusy" class="redeem-btn" @click="redeem">确认兑换</NButton>
    </div>
  </NModal>

  <NModal v-model:show="pwdOpen" :auto-focus="false" :trap-focus="false" :z-index="4600">
    <div class="pay-win pwd-win">
      <button type="button" class="pwd-close" @click="pwdOpen = false">
        <NIcon :size="18"><CloseOutline /></NIcon>
      </button>
      <header class="pay-title">修改密码</header>
      <label class="pwd-label">新密码</label>
      <NInput v-model:value="pwd" type="password" show-password-on="click" placeholder="至少8位字母、数字或特殊字符组合" size="large" />
      <label class="pwd-label">确认新密码</label>
      <NInput v-model:value="pwd2" type="password" show-password-on="click" placeholder="再次输入新密码" size="large" />
      <NButton type="primary" block size="large" :loading="pwdBusy" class="redeem-btn" @click="submitPwd">提交</NButton>
      <p class="pwd-warn">* 修改密码后其他设备均需要使用新密码重新登录。</p>
    </div>
  </NModal>

  <NModal v-model:show="delOpen" :auto-focus="false" :trap-focus="false" :z-index="4600">
    <div class="pay-win pwd-win">
      <button type="button" class="pwd-close" @click="delOpen = false">
        <NIcon :size="18"><CloseOutline /></NIcon>
      </button>
      <header class="pay-title">删除账号</header>
      <p class="pay-note">删除后无法恢复。云端保存的连接同步数据会被清除，本地连接不受影响。已购买的未兑换激活码仍可在新账号使用。</p>
      <NButton type="error" block size="large" :loading="delBusy" @click="submitDelete">确认删除</NButton>
    </div>
  </NModal>

  <NModal :show="Boolean(modeTarget)" :auto-focus="false" :trap-focus="false" :z-index="4600" @update:show="modeTarget = $event ? modeTarget : null">
    <div class="kick-win">
      <p>离线数据和云端数据独立不互通，切换数据模式将会丢失当前未保存的修改，是否确定要切换？</p>
      <div class="kick-actions">
        <button type="button" class="kick-cancel" @click="modeTarget = null">取消</button>
        <button type="button" class="kick-ok" @click="confirmMode">切换</button>
      </div>
    </div>
  </NModal>

  <NModal :show="Boolean(kickTarget)" :auto-focus="false" :trap-focus="false" :z-index="4600" @update:show="kickTarget = $event ? kickTarget : null">
    <div class="kick-win">
      <p>
        {{ kickTarget?.current ? '确定退出当前设备登录吗？退出后需要重新登录。' : `确定将「${kickTarget?.name}」退出登录吗？该设备需要重新登录后才能继续使用。` }}
      </p>
      <div class="kick-actions">
        <button type="button" class="kick-cancel" @click="kickTarget = null">取消</button>
        <button type="button" class="kick-ok" :disabled="kickBusy" @click="confirmKick">退出</button>
      </div>
    </div>
  </NModal>

  <NModal v-model:show="logoutOpen" :auto-focus="false" :trap-focus="false" :z-index="4600">
    <div class="kick-win">
      <p>确定退出当前账号登录吗？退出后需要重新登录才能同步云端数据。</p>
      <div class="kick-actions">
        <button type="button" class="kick-cancel" @click="logoutOpen = false">取消</button>
        <button type="button" class="kick-ok" @click="confirmLogout">退出登录</button>
      </div>
    </div>
  </NModal>
  <TermsModal v-model:show="termsOpen" />
</template>

<style scoped>
.center-win,
.pay-win {
  background: var(--xb-surface, #fff);
  color: var(--xb-text, #111);
  box-shadow: var(--xb-shadow-lg);
}

.center-win {
  width: min(920px, 94vw);
  height: min(640px, 86vh);
  border-radius: 12px;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.center-hero {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 22px 24px 16px;
  border-bottom: 1px solid var(--xb-border);
}

.avatar.lg {
  width: 52px;
  height: 52px;
  border-radius: 50%;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--xb-primary);
  color: var(--xb-on-primary);
  font-size: 20px;
  font-weight: 700;
  position: relative;
  overflow: hidden;
  padding: 0;
  border: 0;
  flex-shrink: 0;
}

.avatar-btn {
  cursor: pointer;
}

.avatar-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.avatar-mask {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.52);
  color: #fff;
  opacity: 0;
  transition: opacity 0.18s ease;
}

.avatar-btn:hover .avatar-mask,
.avatar-mask.show {
  opacity: 1;
}

.hero-meta {
  min-width: 0;
  flex: 1;
}

.hero-name-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.vip-pill {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.04em;
  line-height: 1.3;
  user-select: none;
}

.vip-pill.free {
  background: rgba(0, 0, 0, 0.06);
  color: var(--xb-text-muted);
}

.vip-pill.pro {
  background: linear-gradient(135deg, #1f1b14 0%, #3a2e16 100%);
  color: #f6d57a;
  border: 1px solid rgba(212, 161, 56, 0.45);
  box-shadow: 0 2px 8px -2px rgba(212, 161, 56, 0.35);
}

.vip-pill.ultra {
  background: linear-gradient(135deg, #2e1065 0%, #5b21b6 55%, #b45309 100%);
  color: #fef3c7;
  border: 1px solid rgba(251, 191, 36, 0.5);
  box-shadow: 0 2px 10px -2px rgba(139, 92, 246, 0.42);
}

.vip-crown {
  width: 11px;
  height: 11px;
  flex-shrink: 0;
}

html.dark .vip-pill.free {
  background: rgba(255, 255, 255, 0.08);
}

.hero-meta strong {
  display: block;
  font-size: 16px;
}

.hero-meta span {
  font-size: 13px;
  color: var(--xb-text-muted);
}

.hero-out {
  border: 0;
  background: transparent;
  color: var(--xb-text-secondary);
  cursor: pointer;
  padding: 6px;
  border-radius: 8px;
}

.hero-out:hover {
  background: var(--xb-primary-soft);
}

.center-body {
  display: grid;
  grid-template-columns: 168px 1fr;
  min-height: 0;
  flex: 1;
}

aside {
  padding: 16px 10px;
  border-right: 1px solid var(--xb-border);
  display: flex;
  flex-direction: column;
  gap: 4px;
}

aside button {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 38px;
  padding: 0 12px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--xb-text-secondary);
  cursor: pointer;
  font-size: 13px;
  text-align: left;
}

aside button.on,
aside button:hover {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}

aside button.nav-logout:hover {
  background: rgba(239, 68, 68, 0.1);
  color: #dc2626;
}

.pane {
  padding: 20px 24px 16px;
  overflow: auto;
}

.pane h4 {
  margin: 0 0 12px;
  font-size: 14px;
}

.pane h4.quiet {
  margin: 0 0 10px;
  font-size: 13px;
  font-weight: 500;
  color: var(--xb-text-muted);
}

.lead {
  color: var(--xb-text-secondary);
  font-size: 13px;
  line-height: 1.6;
  margin: 0 0 14px;
}

.vip-banner {
  display: flex;
  justify-content: space-between;
  gap: 16px;
  padding: 16px 18px;
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  margin-bottom: 18px;
}

.vip-banner h3 {
  margin: 0 0 4px;
  font-size: 16px;
}

.vip-banner p {
  margin: 0;
  font-size: 13px;
  color: var(--xb-text-secondary);
}

.vip-quota-line {
  margin-top: 6px !important;
  font-size: 12px !important;
  color: var(--xb-text-muted) !important;
}

.vip-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-shrink: 0;
}

.old-tip {
  font-size: 12px;
  color: var(--xb-primary);
  border: 0;
  background: transparent;
  cursor: pointer;
  padding: 0;
}

.benefit-grid {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 12px;
}

.benefit-grid article {
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  padding: 16px 12px 12px;
  text-align: center;
}

.benefit-grid article.locked {
  opacity: 0.72;
}

.b-icon {
  display: inline-flex;
  color: var(--xb-text-secondary);
  margin-bottom: 8px;
}

.benefit-grid strong {
  display: block;
  font-size: 13px;
  margin-bottom: 4px;
}

.benefit-grid p,
.benefit-grid small {
  font-size: 12px;
  color: var(--xb-text-muted);
}

.benefit-grid small.ok {
  color: #16a34a;
}

.foot-tip {
  margin: 14px 0 0;
  font-size: 12px;
  color: var(--xb-primary);
}

.mode-card {
  display: flex;
  align-items: center;
  gap: 16px;
  width: 100%;
  margin-bottom: 12px;
  padding: 14px 16px;
  border: 1px solid var(--xb-border-soft);
  border-radius: 8px;
  background: var(--xb-surface);
  color: inherit;
  cursor: pointer;
  text-align: left;
}

.mode-card strong {
  display: block;
  font-size: 14px;
  font-weight: 600;
  margin-bottom: 4px;
  color: var(--xb-text);
}

.mode-card p {
  margin: 0;
  font-size: 12px;
  line-height: 1.65;
  color: var(--xb-text-muted);
}

.mode-card .gold {
  color: #f0b429;
  flex-shrink: 0;
}

.mode-card.on {
  border-color: #f0c14b;
}

.usage-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin: 8px 0 0;
}

.usage-head h4 {
  margin: 0;
}

.more-space {
  border: 0;
  background: transparent;
  color: #f5a623;
  cursor: pointer;
  font-size: 13px;
  padding: 0;
}

.usage-box {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 72px;
  padding: 28px 8px 8px;
}

.donut {
  width: 168px;
  height: 168px;
  flex-shrink: 0;
}

.usage-legend {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  gap: 12px;
  font-size: 13px;
  color: var(--xb-text-secondary);
}

.usage-legend li {
  display: flex;
  align-items: center;
  gap: 8px;
  white-space: nowrap;
}

.usage-legend i {
  width: 10px;
  height: 10px;
  border-radius: 1px;
  flex-shrink: 0;
}

.device-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.device-card {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  padding: 12px 14px;
  border: 1px solid var(--xb-border-soft);
  border-radius: 8px;
  background: var(--xb-surface);
  color: inherit;
  text-align: left;
  box-sizing: border-box;
}

.device-card.current {
  border-color: var(--xb-border);
}

.device-kick-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 28px;
  padding: 0 10px;
  border: 1px solid var(--xb-border);
  border-radius: 7px;
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
  flex-shrink: 0;
  transition: color 0.15s, border-color 0.15s, background 0.15s;
}

.device-kick-btn:hover {
  color: #d03050;
  border-color: rgba(208, 48, 80, 0.35);
  background: rgba(208, 48, 80, 0.06);
}

.device-card .os-ico {
  width: 36px;
  height: 36px;
  display: grid;
  place-items: center;
  color: var(--xb-text-secondary);
}

.device-card div {
  flex: 1;
  min-width: 0;
}

.device-card p {
  margin: 2px 0 0;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.device-card .ok {
  color: var(--xb-primary);
  flex-shrink: 0;
}

.pane-head-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 12px;
}

.pane-head-row h4 {
  margin: 0;
}

.pane-refresh-btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 28px;
  padding: 0 10px;
  border: 1px solid var(--xb-border);
  border-radius: 7px;
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 12px;
  cursor: pointer;
  transition: color 0.15s, border-color 0.15s, background 0.15s;
}

.pane-refresh-btn:hover:not(:disabled) {
  color: var(--xb-text);
  background: var(--xb-hover);
}

.pane-refresh-btn:disabled {
  opacity: 0.55;
  cursor: default;
}

.pane-refresh-btn .spin {
  animation: xb-spin 0.9s linear infinite;
}

@keyframes xb-spin {
  to {
    transform: rotate(360deg);
  }
}

.log-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.log-card {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 11px 14px;
  border: 1px solid var(--xb-border-soft);
  border-radius: 8px;
  background: var(--xb-surface);
}

.log-card .os-ico {
  width: 32px;
  height: 32px;
  display: grid;
  place-items: center;
  color: var(--xb-text-secondary);
  flex-shrink: 0;
}

.log-main {
  flex: 1;
  min-width: 0;
}

.log-top {
  display: flex;
  align-items: center;
  gap: 8px;
}

.log-top strong {
  font-size: 13.5px;
  font-weight: 600;
  color: var(--xb-text);
}

.log-tag {
  display: inline-flex;
  align-items: center;
  height: 19px;
  padding: 0 7px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 500;
}

.log-tag.is-login {
  color: #18a058;
  background: rgba(24, 160, 88, 0.1);
}

.log-tag.is-logout {
  color: var(--xb-text-muted);
  background: var(--xb-hover);
}

.log-tag.is-kick {
  color: #d03050;
  background: rgba(208, 48, 80, 0.1);
}

.log-main p {
  margin: 3px 0 0;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.kick-win {
  width: min(360px, 90vw);
  background: var(--xb-surface, #fff);
  color: var(--xb-text, #111);
  border-radius: 12px;
  padding: 22px 22px 16px;
  box-shadow: var(--xb-shadow-lg);
}

.kick-win p {
  margin: 0 0 18px;
  font-size: 14px;
  line-height: 1.6;
}

.kick-actions {
  display: flex;
  justify-content: flex-end;
  gap: 18px;
}

.kick-cancel,
.kick-ok {
  border: 0;
  background: transparent;
  cursor: pointer;
  font-size: 14px;
  font-weight: 600;
}

.kick-cancel {
  color: var(--xb-primary);
}

.kick-ok {
  color: #e11d48;
}

.pay-win {
  width: min(460px, 92vw);
  max-height: 86vh;
  overflow: auto;
  border-radius: 14px;
  padding: 22px 24px 20px;
}

.pay-win.pay-modal {
  width: min(920px, 94vw);
  max-height: 88vh;
  padding: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.pay-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 18px 24px 14px;
  border-bottom: 1px solid var(--xb-border);
  flex-shrink: 0;
}

.pay-heading {
  margin: 0;
  font-size: 18px;
  font-weight: 700;
  line-height: 1.3;
}

.pay-sub {
  margin: 4px 0 0;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.pay-close {
  border: 0;
  background: transparent;
  color: var(--xb-text-muted);
  cursor: pointer;
  padding: 6px;
  border-radius: 8px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  transition: background 0.15s ease, color 0.15s ease;
}

.pay-close:hover {
  background: var(--xb-hover, rgba(128, 128, 128, 0.12));
  color: var(--xb-text);
}

.pay-split {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 292px;
  flex: 1;
  min-height: 0;
  overflow: hidden;
}

.pay-left {
  padding: 18px 22px 20px;
  overflow-y: auto;
  min-height: 0;
}

.pay-right {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 18px 20px 18px;
  border-left: 1px solid var(--xb-border);
  background: var(--xb-surface-subtle, rgba(128, 128, 128, 0.03));
  overflow-y: auto;
  min-height: 0;
}

.pay-methods {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
  width: 100%;
}

.pay-method-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  height: 36px;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  background: var(--xb-surface);
  color: var(--xb-text-secondary);
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  transition: border-color 0.15s ease, color 0.15s ease, background 0.15s ease;
}

.pay-method-btn.on {
  border-color: var(--xb-primary);
  color: var(--xb-text);
  font-weight: 600;
  background: color-mix(in srgb, var(--xb-primary) 6%, var(--xb-surface));
}

.pay-logo {
  width: 17px;
  height: 17px;
  flex-shrink: 0;
  display: block;
}

.pay-summary {
  margin-top: 14px;
  text-align: center;
}

.pay-amount {
  font-size: 30px;
  font-weight: 700;
  line-height: 1.1;
  color: var(--xb-primary);
}

.pay-amount em {
  font-style: normal;
  font-size: 15px;
  margin-right: 2px;
}

.pay-amount-meta {
  margin-top: 4px;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.pay-qr-box {
  margin-top: 14px;
  width: 188px;
  height: 188px;
  border-radius: 12px;
  border: 1px solid var(--xb-border);
  background: #ffffff;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 8px;
  box-sizing: border-box;
  box-shadow: 0 2px 10px rgba(0, 0, 0, 0.04);
}

.pay-qr-code {
  display: flex;
  align-items: center;
  justify-content: center;
}

.pay-qr-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  text-align: center;
  color: #555;
  font-size: 12px;
  padding: 8px;
}

.pay-qr-state.ok {
  color: #16a34a;
}

.pay-qr-state.ok strong {
  font-size: 15px;
}

.pay-qr-state.err p {
  margin: 0;
  color: #e11d48;
  font-size: 12px;
  line-height: 1.45;
  word-break: break-word;
}

.pay-qr-tip {
  margin: 12px 0 0;
  font-size: 12px;
  color: var(--xb-text-secondary);
  text-align: center;
}

.pay-alt-link {
  margin-top: 8px;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 14px;
}

.link-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border: 0;
  background: transparent;
  color: var(--xb-primary);
  font-size: 12px;
  cursor: pointer;
  padding: 2px 0;
}

.link-btn:hover {
  text-decoration: underline;
}

.link-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.pay-right-foot {
  margin-top: auto;
  padding-top: 16px;
  width: 100%;
  border-top: 1px dashed var(--xb-border);
}

.pay-terms {
  margin: 8px 0 0;
  font-size: 11px;
  color: var(--xb-text-muted);
  text-align: center;
  line-height: 1.5;
}

.pay-terms a {
  color: var(--xb-primary);
}

.pay-title {
  text-align: center;
  font-size: 16px;
  font-weight: 700;
  margin-bottom: 18px;
}

.redeem-win .redeem-btn,
.pwd-win .redeem-btn {
  margin-top: 14px;
}

.set-list {
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  overflow: hidden;
}

.set-item {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  height: 48px;
  padding: 0 14px;
  border: 0;
  border-bottom: 1px solid var(--xb-border);
  background: var(--xb-surface);
  color: inherit;
  cursor: pointer;
  font-size: 14px;
  text-align: left;
}

.set-item:last-child {
  border-bottom: 0;
}

.set-item span {
  flex: 1;
}

.set-item .chev {
  color: var(--xb-text-muted);
}

.set-item.danger {
  color: #e11d48;
}

.pwd-win {
  position: relative;
}

.pwd-close {
  position: absolute;
  top: 16px;
  right: 16px;
  border: 0;
  background: transparent;
  color: var(--xb-text-muted);
  cursor: pointer;
  padding: 4px;
}

.pwd-label {
  display: block;
  margin: 12px 0 6px;
  font-size: 13px;
}

.pwd-warn {
  margin: 12px 0 0;
  font-size: 12px;
  color: #e11d48;
}

.pay-plans {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 12px;
}

.pay-plans .plan-card {
  position: relative;
  border: 1.5px solid var(--xb-border);
  background: var(--xb-surface);
  border-radius: 14px;
  padding: 14px 14px 14px;
  cursor: pointer;
  color: inherit;
  text-align: left;
  display: flex;
  flex-direction: column;
  gap: 6px;
  transition: border-color 0.15s ease, box-shadow 0.15s ease, background 0.15s ease, transform 0.15s ease;
}

.pay-plans .plan-card.plan-grid-bg {
  background-image:
    linear-gradient(to right, rgba(0, 0, 0, 0.032) 1px, transparent 1px),
    linear-gradient(to bottom, rgba(0, 0, 0, 0.032) 1px, transparent 1px);
  background-size: 16px 16px;
}

.plan-card-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 20px;
}

.plan-en {
  font-size: 12px;
  font-weight: 500;
  color: var(--xb-text-muted);
}

.plan-badge-pill {
  padding: 2px 8px;
  border-radius: 999px;
  border: 1px solid var(--xb-border);
  background: var(--xb-surface);
  font-size: 11px;
  font-weight: 500;
  color: var(--xb-text-secondary);
}

.plan-toggle {
  display: inline-flex;
  align-self: flex-start;
  padding: 2px;
  border-radius: 999px;
  border: 1px solid var(--xb-border);
  background: var(--xb-surface);
  gap: 2px;
}

.plan-toggle button {
  border: 0;
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 11px;
  font-weight: 500;
  padding: 3px 10px;
  border-radius: 999px;
  cursor: pointer;
  transition: background 0.15s, color 0.15s;
}

.plan-toggle button.on {
  background: #111;
  color: #fff;
}

.plan-toggle-spacer {
  height: 24px;
}

.plan-period-inline {
  font-size: 12px;
  font-weight: 400;
  color: var(--xb-text-muted);
  margin-left: 4px;
}

html.dark .plan-toggle button.on {
  background: #fff;
  color: #111;
}

.pay-plans .plan-card:hover {
  border-color: color-mix(in srgb, var(--xb-primary) 55%, var(--xb-border));
}

.pay-plans .plan-card.on {
  border-color: var(--xb-primary);
  background: color-mix(in srgb, var(--xb-primary) 5%, var(--xb-surface));
  box-shadow: 0 4px 14px -4px color-mix(in srgb, var(--xb-primary) 24%, transparent);
}

.plan-badge {
  position: absolute;
  top: -1px;
  right: 12px;
  padding: 2px 8px;
  border-radius: 0 0 6px 6px;
  font-size: 11px;
  font-weight: 600;
  background: var(--xb-primary);
  color: var(--xb-on-primary, #fff);
}

.plan-name {
  display: block;
  font-size: 14px;
  font-weight: 600;
}

.plan-price {
  display: block;
  margin: 8px 0 2px;
  font-size: 30px;
  line-height: 1.15;
  font-weight: 700;
  color: var(--xb-primary);
}

.plan-price em {
  font-style: normal;
  font-size: 15px;
  margin-right: 2px;
}

.plan-period {
  display: block;
  color: var(--xb-text-muted);
  font-size: 12px;
}

.plan-quota {
  display: block;
  margin-top: 8px;
  padding-top: 8px;
  border-top: 1px dashed var(--xb-border);
  font-size: 11.5px;
  color: var(--xb-text-secondary);
}

.pay-note {
  margin: 12px 0 16px;
  font-size: 12px;
  color: var(--xb-text-muted);
  line-height: 1.55;
}

.pay-note a {
  color: var(--xb-primary);
}

.pay-sec-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 10px;
  margin: 16px 0 10px;
}

.pay-sec-head h4 {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
}

.pay-sec-meta {
  font-size: 12px;
  color: var(--xb-text-muted);
}

.pay-list {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 10px;
}

.pay-perk {
  display: flex;
  gap: 10px;
  align-items: flex-start;
  padding: 11px 12px;
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  background: var(--xb-surface-subtle, var(--xb-surface));
}

.pay-perk-ico {
  width: 32px;
  height: 32px;
  border-radius: 8px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  background: color-mix(in srgb, var(--xb-primary) 9%, transparent);
  color: var(--xb-primary);
}

.pay-perk-body {
  min-width: 0;
  flex: 1;
}

.pay-perk-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.pay-perk-top strong {
  font-size: 13px;
  font-weight: 600;
  color: var(--xb-text);
}

.pay-perk-tag {
  font-size: 11px;
  padding: 1px 6px;
  border-radius: 999px;
  background: var(--xb-surface-inset, rgba(128, 128, 128, 0.1));
  color: var(--xb-text-secondary);
  white-space: nowrap;
}

.pay-perk-body p {
  margin: 3px 0 0;
  font-size: 12px;
  line-height: 1.45;
  color: var(--xb-text-muted);
}

@media (max-width: 820px) {
  .center-body {
    grid-template-columns: 1fr;
  }
  .benefit-grid {
    grid-template-columns: repeat(2, 1fr);
  }
  .pay-split {
    grid-template-columns: 1fr;
    overflow-y: auto;
  }
  .pay-right {
    border-left: 0;
    border-top: 1px solid var(--xb-border);
  }
  .pay-plans,
  .pay-list {
    grid-template-columns: 1fr;
  }
}
</style>
