import { createApp } from 'vue'
import App from './App.vue'
import { router } from './router'
import { i18n } from './i18n'
import { vReveal } from './composables/useReveal'
import './styles/tokens.css'
import './styles/main.css'

const app = createApp(App)
app.directive('reveal', vReveal)
app.use(router)
app.use(i18n)
app.mount('#app')
