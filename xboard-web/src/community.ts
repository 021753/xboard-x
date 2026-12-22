import { ref } from 'vue'
import { api } from './admin/api'

export interface Group {
  name: string
  nameEn: string
  type: 'qq' | 'wechat'
  number: string
  link: string
  qr: string
  enabled: boolean
}
export interface Community {
  github: string
  gitee: string
  groups: Group[]
}
export const repos = ref({ github: '', gitee: '' })
export async function loadRepos() {
  repos.value = await api<Pick<Community, 'github' | 'gitee'>>('/api/community?view=repos', { auth: false })
}

