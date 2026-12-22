import { onActivated, onDeactivated, ref } from 'vue'

/** KeepAlive 会缓存整页实例；切走时卸掉结果区/编辑器/终端，避免内存和切页抖动。 */
export function usePageAlive() {
  const paneAlive = ref(true)
  onActivated(() => {
    paneAlive.value = true
  })
  onDeactivated(() => {
    paneAlive.value = false
  })
  return paneAlive
}
