import { createRouter, createWebHashHistory, createWebHistory, RouteRecordRaw } from 'vue-router'
import { trackDesktopVisit } from '@/api'
import { useCloudStore } from '@/stores/cloud'
import MainLayout from '@/layouts/MainLayout.vue'
import HomeView from '@/views/HomeView.vue'

const loadDatabase = () => import('@/views/DatabaseView.vue')
const loadRedis = () => import('@/views/RedisView.vue')
const loadFtp = () => import('@/views/FtpView.vue')
const loadApi = () => import('@/views/ApiView.vue')
const loadSoftware = () => import('@/views/SoftwareView.vue')
const loadTunnel = () => import('@/views/TunnelView.vue')
const loadNotes = () => import('@/views/NotesView.vue')
const loadTools = () => import('@/views/ToolboxView.vue')
const loadSettings = () => import('@/views/SettingsView.vue')

const NAV_LOADERS: Record<string, () => Promise<unknown>> = {
  home: () => Promise.resolve(),
  database: loadDatabase,
  redis: loadRedis,
  ftp: loadFtp,
  api: loadApi,
  software: loadSoftware,
  tunnel: loadTunnel,
  notes: loadNotes,
  tools: loadTools,
  settings: loadSettings,
}

export function prefetchNav(key?: string) {
  if (key) {
    void NAV_LOADERS[key]?.()
    return
  }
  Object.values(NAV_LOADERS).forEach((load) => {
    void load()
  })
}

const routes: RouteRecordRaw[] = [
  {
    path: '/',
    component: MainLayout,
    children: [
      {
        path: '',
        name: 'home',
        component: HomeView,
      },
      {
        path: 'database',
        name: 'database',
        component: loadDatabase,
      },
      {
        path: 'redis',
        name: 'redis',
        component: loadRedis,
      },
      {
        path: 'software',
        name: 'software',
        component: loadSoftware,
      },
      {
        path: 'ftp',
        name: 'ftp',
        component: loadFtp,
      },
      {
        path: 'api',
        name: 'api',
        component: loadApi,
      },
      {
        path: 'tunnel',
        name: 'tunnel',
        component: loadTunnel,
      },
      {
        path: 'notes',
        name: 'notes',
        component: loadNotes,
      },
      {
        path: 'tools',
        name: 'tools',
        component: loadTools,
      },
      {
        path: 'api/history',
        name: 'api-history',
        redirect: { name: 'api', query: { pane: 'capture' } },
      },
      {
        path: 'settings',
        name: 'settings',
        component: loadSettings,
      },
    ],
  },
]

const router = createRouter({
  history: import.meta.env.PROD ? createWebHashHistory() : createWebHistory(),
  routes,
})

const PAGE_NAMES: Record<string, string> = {
  home: '首页',
  database: '开发',
  redis: 'Redis',
  ftp: '运维',
  api: '测试',
  software: '软件服务',
  tunnel: '内网穿透',
  notes: '云笔记',
  tools: '工具箱',
  'api-history': '请求历史',
  settings: '设置',
}

const LAST_DAU_DAY_KEY = 'xb-last-dau-day'

function localDayKey() {
  const now = new Date()
  const y = now.getFullYear()
  const m = String(now.getMonth() + 1).padStart(2, '0')
  const d = String(now.getDate()).padStart(2, '0')
  return `${y}-${m}-${d}`
}

function currentUsername() {
  try {
    return useCloudStore().user?.username || ''
  } catch {
    return ''
  }
}

function markDauReported(day: string) {
  try {
    localStorage.setItem(LAST_DAU_DAY_KEY, day)
  } catch {
    /* ignore */
  }
}

async function reportVisitWithRetry(payload: {
  path: string
  page: string
  referrer: string
}) {
  const day = localDayKey()
  const ok = await trackDesktopVisit({ ...payload, username: currentUsername() })
  if (ok) {
    markDauReported(day)
    return
  }
  window.setTimeout(async () => {
    const retried = await trackDesktopVisit({ ...payload, username: currentUsername() })
    if (retried) markDauReported(day)
  }, 5000)
}

let heartbeatPending = false

function checkDailyHeartbeat() {
  if (heartbeatPending) return
  if (typeof document !== 'undefined' && document.visibilityState === 'hidden') return
  const today = localDayKey()
  try {
    if (localStorage.getItem(LAST_DAU_DAY_KEY) === today) return
  } catch {
    return
  }
  const curName = String(router.currentRoute.value.name || 'home')
  const page = PAGE_NAMES[curName] || '首页'
  heartbeatPending = true
  void trackDesktopVisit({
    path: curName === 'home' ? '/' : `/${curName}`,
    page,
    referrer: '日活心跳',
    username: currentUsername(),
  })
    .then((ok) => {
      if (ok) markDauReported(today)
    })
    .finally(() => {
      heartbeatPending = false
    })
}

router.afterEach((to, from) => {
  const name = String(to.name || '')
  const page = PAGE_NAMES[name]
  if (!page) return
  const payload = {
    path: name === 'home' ? '/' : `/${name}`,
    page,
    referrer: from.name ? PAGE_NAMES[String(from.name)] || String(from.path) : '直接打开',
  }
  window.setTimeout(() => {
    void reportVisitWithRetry(payload)
  }, 300)
})

if (typeof window !== 'undefined') {
  window.addEventListener('focus', checkDailyHeartbeat)
  document.addEventListener('visibilitychange', checkDailyHeartbeat)
  window.setInterval(checkDailyHeartbeat, 10 * 60 * 1000)
}

export default router
