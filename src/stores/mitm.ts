import { defineStore } from 'pinia'
import { computed, markRaw, ref, shallowRef } from 'vue'
import {
  listenMitmFlow,
  listenMitmStatus,
  mitmInstallCa,
  mitmSetPaused,
  mitmSetSystemProxy,
  mitmStart,
  mitmStatus,
  mitmStop,
  type MitmFlow,
  type MitmStatus,
} from '@/api'

const MAX_FLOWS = 800

export const useMitmStore = defineStore('mitm', () => {
  const status = ref<MitmStatus>({
    running: false,
    paused: false,
    listen: '127.0.0.1',
    port: 9000,
    listen_all: true,
    lan_ip: '127.0.0.1',
    system_proxy: false,
    ca_path: '',
    ca_installed: false,
  })
  const flows = shallowRef<MitmFlow[]>([])
  const selectedId = ref<string | null>(null)
  const appIcons = ref<Record<string, string>>({})
  const listenAll = ref(true)
  const port = ref(9000)
  let unlistenFlow: (() => void) | null = null
  let unlistenStatus: (() => void) | null = null
  let hooked = false

  const selected = computed(() => flows.value.find((f) => f.id === selectedId.value) || null)

  function upsert(flow: MitmFlow) {
    const idx = flows.value.findIndex((f) => f.id === flow.id)
    if (!status.value.running && idx < 0) return
    const prev = idx >= 0 ? flows.value[idx] : undefined
    if (flow.app_name && flow.app_icon) appIcons.value[flow.app_name] = flow.app_icon
    if (!flow.app_icon) {
      flow.app_icon = prev?.app_icon || (flow.app_name ? appIcons.value[flow.app_name] : '') || ''
    }
    if (!flow.app_name) flow.app_name = prev?.app_name || ''
    const rawFlow = markRaw(flow)
    if (idx >= 0) {
      const next = flows.value.slice()
      next[idx] = rawFlow
      flows.value = next
    } else {
      const next = [rawFlow, ...flows.value]
      if (next.length > MAX_FLOWS) next.length = MAX_FLOWS
      flows.value = next
    }
  }

  let bindSeq = 0

  async function bind() {
    if (hooked) return
    hooked = true
    const seq = ++bindSeq
    try {
      status.value = await mitmStatus()
      port.value = status.value.port || 9000
      listenAll.value = status.value.listen_all
    } catch {
      /* backend not rebuilt */
    }
    if (seq !== bindSeq || !hooked) return
    const offFlow = await listenMitmFlow((flow) => upsert(flow))
    if (seq !== bindSeq || !hooked) {
      offFlow()
      return
    }
    unlistenFlow = offFlow
    const offStatus = await listenMitmStatus((next) => {
      status.value = next
    })
    if (seq !== bindSeq || !hooked) {
      offStatus()
      return
    }
    unlistenStatus = offStatus
  }

  async function refresh() {
    status.value = await mitmStatus()
    port.value = status.value.port || port.value
    listenAll.value = status.value.listen_all
  }

  async function start(systemProxy = true) {
    listenAll.value = true
    status.value = await mitmStart({
      port: port.value,
      listenAll: true,
      systemProxy,
    })
  }

  async function stop() {
    status.value = { ...status.value, running: false, paused: false, system_proxy: false }
    status.value = await mitmStop()
  }

  async function togglePaused() {
    status.value = await mitmSetPaused(!status.value.paused)
  }

  async function toggleSystemProxy() {
    status.value = await mitmSetSystemProxy(!status.value.system_proxy)
  }

  async function installCa() {
    status.value = await mitmInstallCa()
  }

  function clear() {
    flows.value = []
    selectedId.value = null
  }

  function remove(id: string) {
    flows.value = flows.value.filter((f) => f.id !== id)
    if (selectedId.value === id) selectedId.value = flows.value[0]?.id || null
  }

  function select(id: string) {
    selectedId.value = id
  }

  function iconOf(item: MitmFlow) {
    return item.app_icon || (item.app_name ? appIcons.value[item.app_name] : '') || ''
  }

  function dispose() {
    bindSeq += 1
    unlistenFlow?.()
    unlistenStatus?.()
    unlistenFlow = null
    unlistenStatus = null
    hooked = false
  }

  return {
    status,
    flows,
    selectedId,
    selected,
    appIcons,
    listenAll,
    port,
    bind,
    refresh,
    start,
    stop,
    togglePaused,
    toggleSystemProxy,
    installCa,
    clear,
    remove,
    select,
    iconOf,
    dispose,
  }
})
