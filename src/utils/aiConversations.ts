import type { AiDomain } from '@/utils/aiSkills'

type ConversationScope = AiDomain | `drawer:${string}`

const LEGACY_STORAGE_KEY = 'xb-ai-conversations'
const LEGACY_ACTIVE_KEY = 'xb-ai-conversation-id'

function storageKey(domain: ConversationScope) {
  return `xb-ai-conversations:${domain}`
}

function activeKey(domain: ConversationScope) {
  return `xb-ai-conversation-id:${domain}`
}

export type AiChatRole = 'user' | 'assistant'

export interface AiQueryTable {
  columns: string[]
  rows: Record<string, unknown>[]
  filename?: string
  total?: number
}

export interface AiChatItem {
  id: number
  role: AiChatRole
  content: string
  table?: AiQueryTable
  pending?: boolean
  exportMd?: string
}

export interface AiConversation {
  id: string
  title: string
  skillId: string
  templateId: string
  updatedAt: number
  messages: AiChatItem[]
}

function uid() {
  return `c-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`
}

export function emptyConversation(skillId = 'auto'): AiConversation {
  return {
    id: uid(),
    title: '新对话',
    skillId,
    templateId: '',
    updatedAt: Date.now(),
    messages: [],
  }
}

function parseList(raw: string | null): AiConversation[] {
  if (!raw) return []
  try {
    const parsed = JSON.parse(raw) as AiConversation[]
    return Array.isArray(parsed) ? parsed : []
  } catch {
    return []
  }
}

export function loadConversations(domain: ConversationScope): AiConversation[] {
  const scoped = parseList(localStorage.getItem(storageKey(domain)))
  if (scoped.length) return scoped
  if (domain !== 'ssh') return []
  return parseList(localStorage.getItem(LEGACY_STORAGE_KEY))
}

export function saveConversations(list: AiConversation[], domain: ConversationScope) {
  localStorage.setItem(storageKey(domain), JSON.stringify(list.slice(0, 40)))
}

export function loadActiveConversationId(domain: ConversationScope): string | null {
  return localStorage.getItem(activeKey(domain)) || (domain === 'ssh' ? localStorage.getItem(LEGACY_ACTIVE_KEY) : null)
}

export function saveActiveConversationId(id: string, domain: ConversationScope) {
  localStorage.setItem(activeKey(domain), id)
}

export function titleFromMessages(messages: AiChatItem[]): string {
  const first = messages.find((m) => m.role === 'user')?.content.trim()
  if (!first) return '新对话'
  return first.replace(/\s+/g, ' ').slice(0, 24)
}
