import { reactive, watch } from 'vue'

declare global {
  interface Window {
    __TAURI__?: { core: {
      invoke<T>(command: string, args?: unknown, options?: { headers: Record<string,string> }): Promise<T>
      convertFileSrc(path: string): string
    } }
  }
}
export const desktop = !!window.__TAURI__
export function invoke<T>(command: string, args?: unknown) {
  if (!window.__TAURI__) return Promise.reject(new Error('Open the desktop app'))
  return window.__TAURI__.core.invoke<T>(command, args)
}
export const asset = (path: string) => path ? window.__TAURI__?.core.convertFileSrc(path) ?? '' : ''
const defaults = { theme: 'system', quality: 85, format: 'jpg', workers: 2, directory: '' }
export const prefs = reactive({ ...defaults })
try {
  const value = JSON.parse(localStorage.getItem('preferences') ?? '{}')
  if (['system','dark','light'].includes(value.theme)) prefs.theme = value.theme
  if (['jpg','png','webp','avif'].includes(value.format)) prefs.format = value.format
  if (typeof value.directory === 'string') prefs.directory = value.directory
  if (Number.isInteger(value.workers) && value.workers >= 1 && value.workers <= 8) prefs.workers = value.workers
  if (Number.isInteger(value.quality) && value.quality >= 1 && value.quality <= 100) prefs.quality = value.quality
} catch { /* use defaults */ }
watch(prefs, () => { try { localStorage.setItem('preferences', JSON.stringify(prefs)) } catch { /* session only */ } })

export async function stage(file: Blob, signal?: AbortSignal) {
  const id = await invoke<string>('begin_upload')
  try {
    const chunk = 4 * 1024 * 1024
    for (let i = 0; i < file.size; i += chunk) {
      signal?.throwIfAborted()
      const bytes = await file.slice(i, i + chunk).arrayBuffer()
      await window.__TAURI__!.core.invoke('append_upload', bytes, { headers: { 'x-upload': id } })
    }
    signal?.throwIfAborted()
    return id
  } catch (e) { await release(id); throw e }
}
export const release = (id: string) => invoke<void>('release', { id })
export const cancel = (id: string) => invoke<void>('cancel', { id })
export const save = (id: string, name: string) => invoke<boolean>('save', { id, name, directory: prefs.directory })
export const tasks = reactive({ batch: '', image: '' })
