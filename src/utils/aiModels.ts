export const EXTRA_MODELS_KEY = 'xb-ai-extra-models'
export const EFFORT_KEY = 'xb-ai-effort'

export type AiEffort = 'default' | 'low' | 'medium' | 'high'

export interface AiModelOption {
  id: string
  displayName: string
  extra?: boolean
}

export const MODEL_PRESETS: Record<string, AiModelOption[]> = {
  deepseek: [
    { id: 'deepseek-chat', displayName: 'DeepSeek Chat' },
    { id: 'deepseek-reasoner', displayName: 'DeepSeek Reasoner' },
    { id: 'deepseek-flash', displayName: 'DeepSeek Flash' },
  ],
  openai: [
    { id: 'gpt-4o-mini', displayName: 'GPT-4o mini' },
    { id: 'gpt-4o', displayName: 'GPT-4o' },
    { id: 'o4-mini', displayName: 'o4-mini' },
  ],
  qwen: [
    { id: 'qwen-plus', displayName: 'Qwen Plus' },
    { id: 'qwen-turbo', displayName: 'Qwen Turbo' },
    { id: 'qwen-max', displayName: 'Qwen Max' },
  ],
  custom: [],
}

export const PROVIDER_LABELS: Record<string, string> = {
  deepseek: 'DeepSeek',
  openai: 'OpenAI',
  qwen: '通义千问',
  custom: '自定义',
}

export function displayNameForModel(id: string): string {
  const all = Object.values(MODEL_PRESETS).flat()
  const known = all.find((m) => m.id === id)
  if (known) return known.displayName
  if (/flash/i.test(id)) return id.replace(/deepseek[-_]?/i, 'DeepSeek ').replace(/v4\.?1/i, 'V4.1')
  if (/reasoner|r1/i.test(id)) return 'DeepSeek Reasoner'
  return id
}

export function loadExtraModels(): string[] {
  try {
    const raw = localStorage.getItem(EXTRA_MODELS_KEY)
    const parsed = raw ? (JSON.parse(raw) as string[]) : []
    return Array.isArray(parsed) ? parsed.filter((s) => typeof s === 'string' && s.trim()) : []
  } catch {
    return []
  }
}

export function saveExtraModels(ids: string[]) {
  localStorage.setItem(EXTRA_MODELS_KEY, JSON.stringify([...new Set(ids.map((s) => s.trim()).filter(Boolean))].slice(0, 40)))
}

export function loadEffort(): AiEffort {
  const v = localStorage.getItem(EFFORT_KEY)
  if (v === 'low' || v === 'medium' || v === 'high' || v === 'default') return v
  return 'default'
}

export function saveEffort(v: AiEffort) {
  localStorage.setItem(EFFORT_KEY, v)
}

export const EFFORT_LABELS: Record<AiEffort, string> = {
  default: 'Provider 默认',
  low: '低',
  medium: '中',
  high: '高',
}

export function mergeModelOptions(
  provider: string,
  currentId: string,
  discovered: string[],
  extra: string[],
): AiModelOption[] {
  const map = new Map<string, AiModelOption>()
  const add = (id: string, extraFlag = false) => {
    const key = id.trim()
    if (!key || map.has(key)) return
    map.set(key, { id: key, displayName: displayNameForModel(key), extra: extraFlag })
  }
  for (const m of MODEL_PRESETS[provider] ?? []) add(m.id)
  add(currentId)
  for (const id of extra) add(id, true)
  for (const id of discovered) add(id)
  return [...map.values()]
}
