import { ref, watch } from 'vue'
export const english = ref(localStorage.getItem('xb-site-language') === 'en')
export function t(zh: string, en: string) {
  return english.value ? en : zh
}
watch(english, enabled => {
  document.documentElement.lang = enabled ? 'en' : 'zh-CN'
  localStorage.setItem('xb-site-language', enabled ? 'en' : 'zh')
}, { immediate: true })

