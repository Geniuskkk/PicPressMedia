import { invoke, stage, tasks, release } from './native'
export interface ImageSettings {
  outputWidth?: number
  outputHeight?: number
  format: string
  quality: number
  maxSizeKB: number
}
export interface ImageResult { id: string; path: string; size: number }
export async function processImage({file,...settings}: ImageSettings & {file: File}) {
  const id = await stage(file)
  tasks.image = id
  try {
    return await invoke<ImageResult>('encode_image', { id, settings })
  } catch (e) { await release(id); throw e }
  finally { tasks.image = '' }
}
