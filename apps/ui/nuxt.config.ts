import tailwindcss from '@tailwindcss/vite'
export default defineNuxtConfig({
  compatibilityDate: '2026-12-23', ssr: false, devtools: { enabled: false },
  css: ['~/assets/main.css'], vite: { plugins: [tailwindcss()] },
  app: { head: { title: 'extenda-ble', meta: [{ name: 'viewport', content: 'width=device-width, initial-scale=1' }] } }
})
