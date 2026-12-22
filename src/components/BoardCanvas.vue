<script setup lang="ts">
import { createElement } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { Excalidraw } from '@excalidraw/excalidraw'
import '@excalidraw/excalidraw/index.css'
import { onMounted, onUnmounted, ref, watch } from 'vue'
import { httpRequest } from '@/api'
import { useSettingsStore } from '@/stores/settings'

type PickerOptions = {
  multiple?: boolean
  types?: { accept?: Record<string, string[]> }[]
}

function requestFile(url: string) {
  return httpRequest({ method: 'GET', url, timeoutMs: 20000 }).then((res) => {
    if (res.status >= 400) throw new Error(res.body || `素材库请求失败 (${res.status})`)
    return new Response(res.body, {
      status: res.status,
      headers: { 'content-type': res.content_type || 'application/json' },
    })
  })
}

function installLibraryFetch() {
  const runtime = window as Window & { __XB_LIBRARY_FETCH__?: boolean; __TAURI_INTERNALS__?: unknown }
  if (runtime.__XB_LIBRARY_FETCH__ || !runtime.__TAURI_INTERNALS__) return
  runtime.__XB_LIBRARY_FETCH__ = true
  const nativeFetch = window.fetch.bind(window)
  window.fetch = async (input, init) => {
    const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url
    const library = /excalidraw\.com|githubusercontent\.com\/excalidraw/.test(url)
    if (!library) return nativeFetch(input, init)
    try {
      return await nativeFetch(input, init)
    } catch {
      return requestFile(url)
    }
  }
}

function installFilePicker() {
  const runtime = window as Window & { __XB_FILE_PICKER__?: boolean; showOpenFilePicker?: (options?: PickerOptions) => Promise<{ getFile: () => Promise<File> }[]> }
  if (runtime.__XB_FILE_PICKER__) return
  runtime.__XB_FILE_PICKER__ = true
  const native = runtime.showOpenFilePicker?.bind(window)
  runtime.showOpenFilePicker = async (options) => {
    if (native) {
      try {
        return await native(options)
      } catch (error) {
        if (error instanceof DOMException && error.name === 'AbortError') throw error
      }
    }
    return new Promise((resolve, reject) => {
      const input = document.createElement('input')
      input.type = 'file'
      input.multiple = Boolean(options?.multiple)
      const accept = new Set<string>()
      for (const type of options?.types || []) {
        for (const [mime, extensions] of Object.entries(type.accept || {})) {
          if (mime && mime !== '*/*') accept.add(mime)
          for (const extension of extensions || []) accept.add(extension.startsWith('.') ? extension : `.${extension}`)
        }
      }
      if (accept.size) input.accept = [...accept].join(',')
      input.style.display = 'none'
      document.body.appendChild(input)
      const finish = (files: File[]) => {
        input.remove()
        if (!files.length) {
          const error = new DOMException('已取消', 'AbortError')
          reject(error)
          return
        }
        resolve(files.map((file) => ({ getFile: async () => file })))
      }
      input.addEventListener('change', () => finish([...(input.files || [])]), { once: true })
      input.addEventListener('cancel', () => finish([]), { once: true })
      input.click()
    })
  }
}

const props = defineProps<{ modelValue: string }>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()
const host = ref<HTMLDivElement | null>(null)

let root: Root | null = null
let hostEl: HTMLDivElement | null = null
let stopThemeWatch: (() => void) | null = null
let timer = 0
let skip = 1
let libraryItems: unknown[] = []
let elements: unknown[] = []
let files: Record<string, unknown> = {}

function scene(raw: string) {
  try {
    const data = JSON.parse(raw) as { elements?: unknown[]; files?: Record<string, unknown>; libraryItems?: unknown[] }
    if (Array.isArray(data.elements) || Array.isArray(data.libraryItems)) {
      return {
        elements: data.elements || [],
        files: data.files || {},
        libraryItems: data.libraryItems || [],
      }
    }
  } catch {
    /* 旧画板 */
  }
  return { elements: [], files: {}, libraryItems: [] }
}

function publish() {
  const next = JSON.stringify({ elements, files, libraryItems })
  if (next !== props.modelValue) emit('update:modelValue', next)
}

function queuePublish() {
  window.clearTimeout(timer)
  timer = window.setTimeout(() => {
    timer = 0
    publish()
  }, 400)
}

function openLibrarySite(event: MouseEvent) {
  const link = (event.target as HTMLElement | null)?.closest?.('a.library-menu-browse-button') as HTMLAnchorElement | null
  if (!link) return
  event.preventDefault()
  event.stopPropagation()
  void import('@tauri-apps/plugin-shell')
    .then(({ open }) => open(link.href))
    .catch(() => window.open(link.href, '_blank', 'noopener'))
}

onMounted(() => {
  if (!host.value) return
  hostEl = host.value
  installFilePicker()
  installLibraryFetch()
  hostEl.addEventListener('click', openLibrarySite, true)
  const initial = scene(props.modelValue)
  elements = initial.elements
  files = initial.files
  libraryItems = initial.libraryItems
  const settings = useSettingsStore()
  root = createRoot(host.value)
  const renderBoard = (dark: boolean) => {
    root?.render(createElement(Excalidraw, {
      langCode: 'zh-CN',
      theme: dark ? 'dark' : 'light',
      libraryReturnUrl: `${window.location.origin}${window.location.pathname}`,
      initialData: {
        elements,
        files,
        libraryItems,
        appState: { viewBackgroundColor: dark ? '#121212' : '#ffffff' },
      },
      onLibraryChange: (items: unknown[]) => {
        libraryItems = items
        if (skip > 0) return
        queuePublish()
      },
      onChange: (nextElements: readonly unknown[], _appState: unknown, nextFiles: Record<string, unknown>) => {
        if (skip > 0) {
          skip -= 1
          return
        }
        elements = nextElements as unknown[]
        files = nextFiles || {}
        queuePublish()
      },
    }))
  }
  renderBoard(settings.isDark)
  stopThemeWatch = watch(() => settings.isDark, (dark) => renderBoard(dark))
})

onUnmounted(() => {
  stopThemeWatch?.()
  stopThemeWatch = null
  hostEl?.removeEventListener('click', openLibrarySite, true)
  hostEl = null
  if (timer) {
    window.clearTimeout(timer)
    timer = 0
    publish()
  }
  root?.unmount()
  root = null
})
</script>

<template>
  <div ref="host" class="board-host" />
</template>

<style scoped>
.board-host {
  flex: 1;
  min-height: 520px;
  min-width: 0;
  height: 100%;
}
</style>
