import { defineStore } from 'pinia'
import { computed, ref, watch } from 'vue'
import { setTheme as setAppTheme } from '@tauri-apps/api/app'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { getSettings, saveSettings, type AppSettings } from '@/api'
import { applyAccentVars, resolveAccent } from '@/constants/accents'

function cachedTheme(): AppSettings['theme'] {
  try {
    const value = localStorage.getItem('xb-theme')
    if (value === 'dark' || value === 'light') return value
  } catch {
    /* ignore */
  }
  return 'light'
}

const defaultSettings: AppSettings = {
  theme: cachedTheme(),
  accent: 'ink',
  tray_enabled: true,
  minimize_to_tray: true,
  close_to_tray: true,
  launch_at_startup: false,
  home_view_mode: 'zen',
  menu_layout: 'top',
  ai_provider: 'deepseek',
  ai_api_key: '',
  ai_base_url: 'https://api.deepseek.com',
  ai_model: 'deepseek-chat',
  ai_confirm_query: false,
  ai_confirm_insert: true,
  ai_confirm_update: true,
  ai_confirm_delete: true,
  ai_auto_redis: false,
  show_table_comments: true,
}

export const useSettingsStore = defineStore('settings', () => {
  const settings = ref<AppSettings>({ ...defaultSettings })
  const loaded = ref(false)
  const systemDark = ref(window.matchMedia('(prefers-color-scheme: dark)').matches)

  const isDark = computed(() => {
    if (settings.value.theme === 'dark') return true
    if (settings.value.theme === 'light') return false
    return systemDark.value
  })

  const accentTokens = computed(() => resolveAccent(settings.value.accent || 'ink', isDark.value))

  function bindSystemTheme() {
    window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', (e) => {
      systemDark.value = e.matches
    })
  }

  let lastChrome = ''
  function syncWindowChrome(dark: boolean) {
    if (!isTauri()) return
    // 跟随系统时解除原生外观覆盖，保留系统主题变化通知。
    const theme = settings.value.theme === 'system' ? null : dark ? 'dark' : 'light'
    const key = String(theme) + ':' + dark
    if (lastChrome === key) return
    lastChrome = key
    const win = getCurrentWindow()
    // macOS 的标题栏继承应用外观，背景色设置失败也不能阻断主题同步。
    void Promise.allSettled([
      setAppTheme(theme),
      win.setTheme(theme),
      invoke('set_window_titlebar_theme', { dark }),
    ]).then(results => {
      if (lastChrome === key && results.some(r => r.status === 'rejected')) lastChrome = ''
    })
  }

  function applyTheme() {
    const dark = isDark.value
    const root = document.documentElement
    root.style.colorScheme = dark ? 'dark' : 'light'
    root.style.backgroundColor = dark ? '#0a0a0a' : '#ffffff'
    root.classList.toggle('dark', dark)
    if (document.body) {
      document.body.style.backgroundColor = dark ? '#0a0a0a' : '#ffffff'
      document.body.style.color = ''
    }
    applyAccentVars(accentTokens.value)
    try {
      localStorage.setItem('xb-theme', dark ? 'dark' : 'light')
    } catch {
      /* ignore */
    }
    void syncWindowChrome(dark)
  }

  watch([isDark, () => settings.value.theme], applyTheme)
  watch(accentTokens, () => applyAccentVars(accentTokens.value))
  applyTheme()

  async function init() {
    if (loaded.value) return
    try {
      const loadedSettings = await getSettings()
      settings.value = {
        ...defaultSettings,
        ...loadedSettings,
        home_view_mode: loadedSettings.home_view_mode || 'zen',
        accent: loadedSettings.accent || 'ink',
        menu_layout: loadedSettings.menu_layout || 'top',
        ai_provider: loadedSettings.ai_provider || 'deepseek',
        ai_api_key: loadedSettings.ai_api_key || '',
        ai_base_url: loadedSettings.ai_base_url || 'https://api.deepseek.com',
        ai_model: loadedSettings.ai_model || 'deepseek-chat',
      }
      if (localStorage.getItem('xb-top-menu-v2') !== '1') {
        settings.value.menu_layout = 'top'
        localStorage.setItem('xb-top-menu-v2', '1')
        void saveSettings(settings.value)
      }
    } catch (e) {
      console.error('加载设置失败，使用默认值:', e)
      settings.value = { ...defaultSettings }
    } finally {
      loaded.value = true
      applyTheme()
      bindSystemTheme()
    }
  }

  async function save(partial: Partial<AppSettings>) {
    const prev = { ...settings.value }
    const merged = { ...prev, ...partial }
    settings.value = merged
    applyTheme()
    try {
      const saved = await saveSettings(merged)
      if (
        settings.value.theme === merged.theme &&
        settings.value.accent === merged.accent
      ) {
        settings.value = { ...merged, ...saved }
      }
    } catch (e) {
      settings.value = prev
      applyTheme()
      throw e
    }
  }

  return {
    settings,
    loaded,
    isDark,
    accentTokens,
    init,
    save,
  }
})
