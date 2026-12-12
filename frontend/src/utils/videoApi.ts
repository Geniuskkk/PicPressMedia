import type { VideoInput, VideoJob, VideoParams } from '../../../shared/video'
import { asset, invoke, stage, release, cancel } from './native'
export type { VideoInput, VideoInfo, VideoJob, VideoParams, VideoResult } from '../../../shared/video'
export { MAX_VIDEO_BYTES } from '../../../shared/video'
export function videoErrorCode(error: unknown) {
  return typeof error === 'string' && /^[a-zA-Z]+$/.test(error) ? error : 'processingFailed'
}
export async function registerVideo(file: File | null, signal: AbortSignal) {
  const id = file ? await stage(file, signal) : null
  try {
    return await invoke<VideoInput | null>('register_video', { id, name: file?.name })
  } catch (err) { if (id) await release(id); throw err }
}
export const startVideoJob = (inputId: string, params: VideoParams) => invoke<VideoJob>('start_video', { inputId, params })
export const readVideoJob = (id: string) => invoke<VideoJob>('read_job', { id })
export const cancelVideoJob = cancel
export const releaseVideoJob = release
export const releaseVideoInput = release
export const videoMediaURL = asset
export function formatVideoSize(bytes: number) {
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(2)} GB`
  if (bytes >= 1e6) return `${(bytes / 1e6).toFixed(2)} MB`
  if (bytes >= 1000) return `${(bytes / 1000).toFixed(1)} KB`
  return `${bytes} B`
}
export function formatDuration(seconds: number) {
  const rounded = Math.max(0, Math.floor(seconds))
  return `${Math.floor(rounded / 3600) ? `${Math.floor(rounded / 3600)}:` : ''}${String(Math.floor(rounded / 60) % 60).padStart(2, '0')}:${String(rounded % 60).padStart(2, '0')}`
}
