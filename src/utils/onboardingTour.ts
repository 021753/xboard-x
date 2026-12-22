import { driver, type DriveStep, type Driver } from 'driver.js'
import 'driver.js/dist/driver.css'
import '@/styles/tour.css'

const ONBOARDING_DONE_KEY = 'xb-onboarding-done-v1'

let activeDriver: Driver | null = null
let silentStopping = false
let tourHost: {
  ensureHome: () => Promise<void>
  notifyInfo: (msg: string) => void
  notifySuccess: (msg: string) => void
} | null = null

export function hasCompletedOnboarding(): boolean {
  try {
    return localStorage.getItem(ONBOARDING_DONE_KEY) === '1'
  } catch {
    return false
  }
}

export function markOnboardingDone(): void {
  try {
    localStorage.setItem(ONBOARDING_DONE_KEY, '1')
  } catch {
    /* ignore */
  }
}

export function resetOnboarding(): void {
  try {
    localStorage.removeItem(ONBOARDING_DONE_KEY)
  } catch {
    /* ignore */
  }
}

export function registerOnboardingHost(host: NonNullable<typeof tourHost>): () => void {
  tourHost = host
  return () => {
    if (tourHost === host) tourHost = null
    stopOnboardingTour()
  }
}

export function stopOnboardingTour(): void {
  if (activeDriver) {
    silentStopping = true
    try {
      activeDriver.destroy()
    } catch {
      /* ignore */
    } finally {
      silentStopping = false
      activeDriver = null
    }
  }
}

function isElementVisible(el: Element | null): el is HTMLElement {
  if (!(el instanceof HTMLElement)) return false
  const rect = el.getBoundingClientRect()
  if (rect.width <= 0 || rect.height <= 0) return false
  const style = window.getComputedStyle(el)
  return style.visibility !== 'hidden' && style.display !== 'none'
}

function queryVisible(selector: string): HTMLElement | undefined {
  const nodes = document.querySelectorAll(selector)
  for (const node of nodes) {
    if (isElementVisible(node)) return node
  }
  return undefined
}

function findSettingsTrigger(): HTMLElement | undefined {
  const direct = queryVisible('[data-tour="settings-nav"]')
  if (direct) return direct
  // 顶部导航栏中的「设置」菜单项
  const topItems = document.querySelectorAll('.top-menu .n-menu-item')
  for (const node of topItems) {
    if (node.textContent?.trim() === '设置' && isElementVisible(node)) {
      return node
    }
  }
  return undefined
}

function waitForElement(selector: string, timeoutMs = 2000): Promise<HTMLElement | undefined> {
  return new Promise((resolve) => {
    const existing = queryVisible(selector)
    if (existing) {
      resolve(existing)
      return
    }
    const deadline = Date.now() + timeoutMs
    const timer = window.setInterval(() => {
      const found = queryVisible(selector)
      if (found || Date.now() >= deadline) {
        window.clearInterval(timer)
        resolve(found)
      }
    }, 60)
  })
}

function buildSteps(): DriveStep[] {
  const steps: DriveStep[] = [
    {
      popover: {
        title: '欢迎使用 Xboard 👋',
        description:
          '花 30 秒带你快速上手：如何新建数据库与服务器连接、切换工作区、用 AI 辅助排查问题。随时可以点击右上角 <b>×</b> 或按 <b>ESC</b> 跳过。',
        align: 'center',
      },
    },
  ]

  const newConnBtn = queryVisible('[data-tour="new-connection"]')
  if (newConnBtn) {
    steps.push({
      element: newConnBtn,
      popover: {
        title: '第一步：新建你的第一个连接',
        description:
          '点击 <b>+ 新建</b>，选择数据库（MySQL / PostgreSQL / SQLite / Redis / MongoDB 等）或 SSH 服务器，填入主机、端口与账号密码即可测试并保存。',
        side: 'right',
        align: 'start',
      },
    })
  }

  const connList = queryVisible('[data-tour="connection-list"]')
  if (connList) {
    steps.push({
      element: connList,
      popover: {
        title: '第二步：管理与进入工作台',
        description:
          '所有保存的连接都在这里：<b>单击</b>选中可在右侧配合 AI 查库或排错，<b>双击</b>直接进入对应的数据库或服务器工作台，右键支持编辑、复制与删除。',
        side: 'right',
        align: 'center',
      },
    })
  }

  const mainNav = queryVisible('[data-tour="main-nav"]')
  if (mainNav) {
    steps.push({
      element: mainNav,
      popover: {
        title: '第三步：一站式切换工作区',
        description:
          '<b>开发</b> 管理多数据库与 Redis；<b>运维</b> 含 SSH 终端、文件并发上传、Docker、网站部署与网页监控；<b>测试</b> 支持接口调试与抓包；<b>软件服务</b> 可一键安装本地环境。',
        side: 'bottom',
        align: 'center',
      },
    })
  }

  const homeAi = queryVisible('[data-tour="home-ai"]') || queryVisible('[data-tour="ai-toggle"]')
  if (homeAi) {
    steps.push({
      element: homeAi,
      popover: {
        title: '第四步：不会写 SQL 或命令？直接问 AI',
        description:
          '选中连接后直接用大白话提问，AI 会结合当前库表或主机上下文帮你生成 SQL、排查 Linux 报错。在任意页面也可点右上角 <b>AI 助手</b> 随时唤出。',
        side: 'left',
        align: 'center',
      },
    })
  }

  const accountDock = queryVisible('[data-tour="account-dock"]')
  if (accountDock) {
    steps.push({
      element: accountDock,
      popover: {
        title: '第五步：登录账号，多端加密同步',
        description:
          '登录后可将你的连接配置通过独立口令在本地加密并同步至云端，更换电脑也能一键恢复，无需重复配置。',
        side: 'bottom',
        align: 'end',
      },
    })
  }

  const settingsTrigger = findSettingsTrigger()
  steps.push({
    ...(settingsTrigger ? { element: settingsTrigger } : {}),
    popover: {
      title: '第六步：个性化设置与随时重看引导',
      description:
        '在 <b>设置</b> 中可以配置 AI 模型与 API Key、切换亮/暗主题及导航布局。以后想重温引导，随时进入 <b>设置 → 常规与托盘 → 新手引导</b> 即可再次打开！',
      ...(settingsTrigger ? { side: 'bottom' as const } : {}),
      align: 'center',
    },
  })

  return steps
}

export async function startOnboardingTour(options: { force?: boolean } = {}): Promise<boolean> {
  if (!options.force && hasCompletedOnboarding()) {
    return false
  }
  stopOnboardingTour()

  if (tourHost) {
    await tourHost.ensureHome()
  }
  // 等待首页核心按钮渲染完成，避免路由切换瞬时找不到元素
  await waitForElement('[data-tour="new-connection"]', 2000)

  const steps = buildSteps()
  if (!steps.length) return false

  let finishedNormally = false
  let handledDestroy = false

  const finishCleanup = () => {
    if (handledDestroy) return
    handledDestroy = true
    activeDriver = null
    if (silentStopping) return
    markOnboardingDone()
    if (finishedNormally) {
      tourHost?.notifySuccess('新手引导已完成，点击「+ 新建」开始创建你的第一个连接吧！')
    } else {
      tourHost?.notifyInfo('已关闭新手引导，后续可随时在「设置 → 常规与托盘 → 新手引导」中重新打开')
    }
  }

  const driverObj = driver({
    showProgress: true,
    allowClose: true,
    smoothScroll: true,
    animate: true,
    stagePadding: 6,
    stageRadius: 10,
    overlayOpacity: 0.56,
    popoverClass: 'xb-tour-popover',
    progressText: '{{current}} / {{total}}',
    nextBtnText: '下一步',
    prevBtnText: '上一步',
    doneBtnText: '开始使用',
    steps,
    onCloseClick: () => {
      finishedNormally = false
      driverObj.destroy()
    },
    onNextClick: () => {
      if (!driverObj.hasNextStep()) {
        finishedNormally = true
        driverObj.destroy()
        return
      }
      driverObj.moveNext()
    },
    onDestroyed: () => {
      finishCleanup()
    },
  })

  activeDriver = driverObj
  driverObj.drive()
  return true
}
