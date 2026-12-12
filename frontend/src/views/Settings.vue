<template>
  <main class="mx-auto max-w-2xl p-10">
    <h1 class="mb-8 text-2xl font-semibold">{{ t('shell.settings') }}</h1>
    <section class="divide-y rounded-2xl border bg-card px-5 text-sm">
      <label>{{ t('shell.theme') }}<select v-model="prefs.theme"><option v-for="mode in ['system','light','dark']" :key="mode" :value="mode">{{ t('shell.'+mode) }}</option></select></label>
      <label>{{ t('nav.language') }}<select :value="locale" @change="setLocale(($event.target as HTMLSelectElement).value === 'en' ? 'en' : 'zh-CN')"><option value="zh-CN">简体中文</option><option value="en">English</option></select></label>
      <label>{{ t('common.outputFormat') }}<select v-model="prefs.format"><option v-for="f in ['jpg','png','webp','avif']" :key="f" :value="f">{{ f.toUpperCase() }}</option></select></label>
      <label>{{ t('common.quality') }} · {{ prefs.quality }}%<input v-model.number="prefs.quality" type="range" min="1" max="100"></label>
      <label>{{ t('shell.workers') }}<select v-model.number="prefs.workers"><option v-for="i in 8" :key="i">{{ i }}</option></select></label>
      <div>{{ t('shell.output') }}<Button variant="outline" class="max-w-80 truncate" @click="choose">{{ prefs.directory || t('shell.ask') }}</Button><Button v-if="prefs.directory" variant="ghost" @click="prefs.directory = ''">{{ t('shell.reset') }}</Button></div>
      <div>{{ t('shell.cache') }}<Button variant="outline" @click="clear">{{ t('shell.clean') }}</Button></div>
    </section>
    <p role="status" class="mt-3 text-sm">{{ status }}</p>
    <p class="mt-8 text-sm text-muted-foreground">PicPress Media · 0.1.0 · Tauri + Rust</p>
  </main>
</template>
<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Button } from '@/components/ui/button'
import { setLocale } from '@/i18n'
import { prefs, invoke } from '@/utils/native'
const { t, locale } = useI18n()
const status = ref('')
async function choose() {
  try { prefs.directory = await invoke<string | null>('directory') ?? prefs.directory }
  catch { status.value = t('common.failed') }
}
async function clear() {
  try { status.value = t('shell.cleaned', {count: await invoke<number>('cleanup')}) }
  catch { status.value = t('common.failed') }
}
</script>
<style scoped>
label,section>div { display:flex; align-items:center; justify-content:space-between; padding-block:16px; gap:12px }
select { background:var(--muted); padding:5px 10px; border-radius:8px }
</style>
