<template>
  <div :class="{dark}" class="flex h-full bg-background text-foreground">
    <aside class="flex shrink-0 flex-col border-r bg-muted/45 p-2.5 transition-[width]" :class="folded ? 'w-16' : 'w-48'">
      <div class="flex h-12 items-center gap-2 px-2">
        <span class="size-7 shrink-0 rounded-lg bg-cover" :style="{ backgroundImage: 'url(' + logo + ')' }"></span>
        <strong v-if="!folded" class="text-sm">PicPress Media</strong>
      </div>
      <nav class="mt-6 grid gap-1">
        <RouterLink v-for="item in links" :key="item.path" :to="item.path" :title="t(item.name)"
          class="flex items-center gap-3 rounded-lg px-3 py-2.5 text-sm hover:bg-muted"
          :class="route.path === item.path || (item.path === '/' && route.path === '/editor') ? 'bg-blue-500/10 font-medium text-blue-600 dark:text-blue-400' : 'text-muted-foreground'">
          <component :is="item.icon" class="size-5 shrink-0"/><span v-if="!folded">{{ t(item.name) }}</span>
        </RouterLink>
      </nav>
      <button class="mt-auto flex justify-center rounded-lg p-3 hover:bg-muted" :title="t('shell.fold')" @click="compact = !compact"><PanelLeft class="size-5"/></button>
    </aside>
    <div class="flex min-w-0 flex-1 flex-col">
      <header class="flex h-10 shrink-0 items-center justify-end gap-2 border-b px-4">
        <Button variant="ghost" size="sm" data-testid="language-switch" :aria-label="locale === 'zh-CN' ? en.nav.switchTo : zh.nav.switchTo" @click="setLocale(locale === 'zh-CN' ? 'en' : 'zh-CN')">{{ locale === 'zh-CN' ? 'English' : '中文' }}</Button>
        <Button size="icon-sm" variant="ghost" @click="prefs.theme = dark ? 'light' : 'dark'" :title="dark ? t('nav.light') : t('nav.dark')"><Sun v-if="dark"/><Moon v-else/></Button>
      </header>
      <div class="min-h-0 flex-1 overflow-auto">
        <RouterView v-slot="{ Component }"><KeepAlive :include="['Batch','Editor']" :max="3"><component :is="Component" :key="route.path === '/editor' ? images.revision : route.path"/></KeepAlive></RouterView>
      </div>
      <footer class="flex h-[21px] shrink-0 items-center gap-4 border-t bg-muted/30 px-4 text-[11px] text-muted-foreground">
        <span>{{ t('videoPlus.localOnly') }}</span>
        <RouterLink v-if="tasks.batch" to="/batch">{{ t('nav.batch') }} · {{ tasks.batch }}</RouterLink>
        <RouterLink v-if="tasks.image" to="/editor">{{ t('common.processing') }}</RouterLink>
        <RouterLink v-if="video.busy" to="/video">{{ t('nav.video') }} · {{ Math.floor(video.activeJob?.progress || 0) }}%</RouterLink>
      </footer>
    </div>
  </div>
</template>
<script setup lang="ts">
import { computed, ref, watchEffect } from 'vue'
import { useMediaQuery } from '@vueuse/core'
import { useRoute } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { Image, Images, Film, Settings, PanelLeft, Sun, Moon } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { setLocale } from '@/i18n'
import { en, zh } from '@/i18n/messages'
import { useVideoStore } from '@/stores/videoStore'
import { useImageStore } from '@/stores/imageStore'
import { prefs, tasks } from '@/utils/native'
import logo from '@/assets/icon.png'
const route = useRoute()
const images = useImageStore()
const video = useVideoStore()
const { t, locale } = useI18n()
const compact = ref(false)
const narrow = useMediaQuery('(max-width: 1070px)')
const folded = computed(() => compact.value || narrow.value)
const systemDark = useMediaQuery('(prefers-color-scheme: dark)')
const dark = computed(() => prefs.theme === 'dark' || prefs.theme === 'system' && systemDark.value)
watchEffect(() => document.documentElement.classList.toggle('dark', dark.value))
const links = [
  { path:'/', name:'nav.image', icon:Image },
  { path:'/batch', name:'nav.batch', icon:Images },
  { path:'/video', name:'nav.video', icon:Film },
  { path:'/settings', name:'shell.settings', icon:Settings },
]
</script>
