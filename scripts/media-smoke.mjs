import { execFileSync } from 'node:child_process'
import { mkdtempSync, rmSync, copyFileSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import assert from 'node:assert/strict'

const media = resolve(process.argv[2] || 'src-tauri/media')
const temp = mkdtempSync(join(tmpdir(), 'picpress-test-'))
function run(tool, ...args) {
  const bin = tool === 'vips' && process.platform === 'linux' ? '/usr/bin/vips'
    : join(media,tool + (process.platform === 'win32' ? '.exe' : ''))
  const env = {...process.env}
  if (tool === 'vips' && process.platform !== 'linux') {
    env.VIPSHOME = media
    env.LIBHEIF_PLUGIN_PATH = join(media,'lib/libheif')
  }
  return execFileSync(bin,args,{encoding:'utf8',env,timeout:60000})
}
try {
  const input = join(temp,'upload')
  copyFileSync('build/icons/128x128.png',input)
  for (const ext of ['jpg','png','webp','avif']) {
    const output = join(temp,'照片.'+ext)
    const options = ext === 'png' ? 'compression=9,strip' : 'Q=85,strip'
    run('vips','thumbnail',input,output+'['+options+']','80','--height=48','--size=force')
    const png = join(temp,ext+'-check.png')
    run('vips','autorot',output,png)
    const bytes = readFileSync(png)
    assert.deepEqual([bytes.readUInt32BE(16),bytes.readUInt32BE(20)],[80,48])
    console.log(ext,'80x48 OK')
  }
  const source = join(temp,'source.mp4')
  run('ffmpeg','-v','error','-f','lavfi','-i','testsrc2=s=320x240:r=30','-f','lavfi','-i','sine=frequency=440','-t','1','-c:v','libx264','-c:a','aac',source)
  for (const [format,encoder,audio,codec,sound] of [['mp4','libx264','aac','h264','aac'],['webm','libvpx-vp9','libopus','vp9','opus']]) {
    const path = join(temp,'result.'+format)
    const progress = run('ffmpeg','-v','error','-nostdin','-protocol_whitelist','file,pipe','-i',source,
      '-map','0:0','-map','0:1','-c:v',encoder,'-c:a',audio,'-b:a','96k','-b:v','200k',
      '-vf','scale=160:120,setsar=1,fps=24','-fps_mode','cfr','-pix_fmt','yuv420p','-progress','pipe:1','-nostats',path)
    assert.match(progress,/progress=end/)
    const {streams} = JSON.parse(run('ffprobe','-v','error','-protocol_whitelist','file,pipe','-show_streams','-show_format','-of','json',path))
    assert.deepEqual(streams.map(s=>s.codec_name),[codec,sound])
    assert.deepEqual([streams[0].width,streams[0].height],[160,120])
    console.log(format,codec,sound,'OK')
  }
} finally { rmSync(temp,{recursive:true,force:true}) }
