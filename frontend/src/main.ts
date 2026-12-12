import { createApp } from 'vue'
import { createPinia } from 'pinia'
import { createRouter, createWebHashHistory } from 'vue-router'
if (import.meta.env.MODE === "testing") await import("../../tests/bridge")
import App from './App.vue'
import { i18n } from './i18n'
import './style.css'

import Home from './views/Home.vue'
import Editor from './views/Editor.vue'
import Batch from './views/Batch.vue'
import Video from './views/Video.vue'
import Settings from './views/Settings.vue'

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/settings', component: Settings },
    { path: '/', component: Home },
    { path: '/editor', component: Editor },
    { path: '/batch', component: Batch },
    { path: '/video', component: Video },
  ],
})

const app = createApp(App)
app.use(createPinia())
app.use(i18n)
app.use(router)
app.mount('#app')
