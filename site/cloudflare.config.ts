import { defineConfig, defineWorker } from 'cf/config'

export default defineConfig({
  worker: defineWorker({
    name: 'kuizer-site',
    compatibilityDate: '2026-12-13',
    domains: ['kuizer.app'],
    assets: {
      htmlHandling: 'drop-trailing-slash',
      notFoundHandling: '404-page',
    },
  }),
})
