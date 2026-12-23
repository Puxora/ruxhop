import { createRouter, createWebHistory } from 'vue-router'
import HomePage from '@/pages/HomePage.vue'
import DownloadPage from '@/pages/DownloadPage.vue'
import DocsPage from '@/pages/DocsPage.vue'
import ChangelogPage from '@/pages/ChangelogPage.vue'
import PoolPage from '@/pages/PoolPage.vue'
import NotFoundPage from '@/pages/NotFoundPage.vue'

export const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', name: 'home', component: HomePage },
    { path: '/download', name: 'download', component: DownloadPage },
    { path: '/docs', redirect: '/docs/getting-started' },
    { path: '/docs/:slug', name: 'docs', component: DocsPage },
    { path: '/pool', name: 'pool', component: PoolPage },
    { path: '/changelog', name: 'changelog', component: ChangelogPage },
    { path: '/:pathMatch(.*)*', name: 'not-found', component: NotFoundPage },
  ],
  scrollBehavior(to, _from, savedPosition) {
    if (savedPosition) return savedPosition
    if (to.hash) return { el: to.hash, behavior: 'smooth' }
    return { top: 0 }
  },
})
