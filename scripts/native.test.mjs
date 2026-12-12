import test from 'node:test'
import assert from 'node:assert/strict'
import { exportPaths } from '../frontend/src/utils/batchFiles.ts'

const calls = []
globalThis.window = {__TAURI__:{core:{invoke: async (command,args,options) => {
  calls.push([command,args,options])
  if (command === 'begin_upload') return 'fixture'
}}}}
const { stage } = await import('../frontend/src/utils/native.ts')
test('IPC sends bounded binary chunks with the same upload ID', async () => {
  const chunk = 4 * 1024 * 1024
  const id = await stage(new Blob([new Uint8Array(chunk * 2 + 3)]))
  assert.equal(id,'fixture')
  assert.deepEqual(calls.slice(1).map(c=>c[1].byteLength),[chunk,chunk,3])
  for (const [name,,opt] of calls.slice(1)) {
    assert.equal(name,'append_upload')
    assert.equal(opt.headers['x-upload'],id)
  }
})
test('interrupted upload releases temporary data',async () => {
  const signal = AbortSignal.abort()
  await assert.rejects(stage(new Blob(['abc']),signal),{name:'AbortError'})
  assert.deepEqual(calls.at(-1).slice(0,2),['release',{id:'fixture'}])
})
test('ZIP layouts handle collisions and unsafe paths', () => {
  const items = ['a/photo.png','b/photo.png','../photo.png'].map(relativePath=>({relativePath,file:new File([],'photo.png'),outputFormat:'jpg'}))
  assert.deepEqual(exportPaths(items,'flat'),['photo_picpress.jpg','photo_picpress_2.jpg','photo_picpress_3.jpg'])
  assert.deepEqual(exportPaths(items,'folders'),['a/photo_picpress.jpg','b/photo_picpress.jpg','_/photo_picpress.jpg'])
})
