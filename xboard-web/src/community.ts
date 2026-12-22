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


interface GithubStats {
  people?: { login: string; avatar_url: string; contributions: number }[]
  merged?: number
  commits?: number
  stars?: number
}
export const githubStars = ref<number>()
let request: Promise<GithubStats> | undefined
export function loadGithubStats() {
  return request ??= api<GithubStats>('/api/contributors/stats', {auth:false})
    .then(data => {
      if (typeof data.stars === 'number') githubStars.value = data.stars
      return data
    })
    .finally(() => { request = undefined })
}
