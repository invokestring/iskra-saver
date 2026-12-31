import { defineConfig } from '@playwright/test'

const required = ['ISKRA_TEST_URL', 'ISKRA_TEST_INIT', 'ISKRA_TEST_NEW', 'ISKRA_TEST_ADMIN', 'ISKRA_TEST_STORAGE']
const missing = required.filter((name) => !process.env[name])
if (missing.length) {
  throw new Error(`Configure the external test environment: ${missing.join(', ')}. See miniapp/README.md.`)
}

export default defineConfig({
  testDir: './tests',
  testMatch: '**/*.spec.ts',
  workers: 1,
  use: {
    baseURL: process.env.ISKRA_TEST_URL,
    viewport: { width: 390, height: 844 },
    reducedMotion: 'reduce',
    actionTimeout: 5000,
  },
})
