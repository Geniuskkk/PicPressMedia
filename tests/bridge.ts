// Playwright-only transport. Intercepted requests exercise the legacy pixel and ZIP fixtures.
import JSZip from 'jszip'
const files = new Map<string, Blob>()
async function request(path: string, body?: unknown) {
  const resp = await fetch('/api/video/' + path, body ? {method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(body)} : {})
  if (!resp.ok) throw (await resp.json()).error
  return resp.status === 204 ? undefined : resp.json()
}
async function dispatch(cmd: string, args: any, options?: { headers: Record<string,string> }): Promise<any> {
  switch(cmd) {
    case 'begin_upload': return crypto.randomUUID()
    case 'append_upload': {
      const id = options!.headers['x-upload']
      files.set(id,new Blob([files.get(id) ?? new Blob(),args]))
      return
    }
    case 'encode_batch': {
      const results: Record<string,unknown> = {}
      for (const id of args.ids) results[id] = await dispatch('encode_image',{id}).catch(() => null)
      return results
    }
    case 'encode_image': {
      const form = new FormData()
      form.append('file',files.get(args.id)!)
      const resp = await fetch('/api/process',{method:'POST',body:form})
      if (!resp.ok) throw Error()
      const blob = await resp.blob()
      files.set(args.id,blob)
      return {id:args.id,path:URL.createObjectURL(blob),size:blob.size}
    }
    case 'export_zip': {
      const zip = new JSZip()
      for (const item of args.entries) zip.file(item.name,files.get(item.id)!)
      const a = document.createElement('a')
      a.download=args.name
      a.href=URL.createObjectURL(await zip.generateAsync({type:'blob'}))
      a.click()
      return
    }
    case 'release': files.delete(args.id); return
    case 'register_video': return request('inputs',{})
    case 'start_video': return request('jobs',args)
    case 'read_job': return request('jobs/'+args.id)
    case 'cancel': return request('jobs/'+args.id+'/cancel',{})
    default: throw Error(cmd)
  }
}
window.__TAURI__ = {core:{invoke: dispatch, convertFileSrc: path => path}}
