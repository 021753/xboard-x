import { vaultGet, vaultRemove, vaultSet } from '@/api'

export const API_KEY_VAULT = 'xb-caoliao-api-key'

export async function loadCaoliaoApiKey(): Promise<string | null> {
  const key = (await vaultGet(API_KEY_VAULT))?.trim()
  return key || null
}

/** 文件类上传使用草料 V2 接口时的 Bearer 凭证 */
export async function loadCaoliaoBearer(): Promise<string | null> {
  return loadCaoliaoApiKey()
}

export async function saveCaoliaoApiKey(key: string) {
  await vaultSet(API_KEY_VAULT, key.trim())
}

export async function clearCaoliaoApiKey() {
  await vaultRemove(API_KEY_VAULT)
}