import { test, expect, type Page } from '@playwright/test'
import AxeBuilder from '@axe-core/playwright'

import { launch } from './support/launch'

test('direct access cannot load data or change roles', async ({ page, request }) => {
  await page.goto('/?scenario=connected&admin=true')
  await expect(page.locator('h1')).toContainText('Telegram')
  await expect(page.locator('.dock')).toHaveCount(0)
  expect((await request.post('/api', { data: { action: 'overview' } })).status()).toBe(401)
  for (const path of ['/src/config.rs', '/data/logs', '/Cargo.toml', '/api/users', '/.env', '/preview']) {
    expect((await request.get(path)).status()).toBe(404)
  }
})

test('only versioned assets are cached and precompressed variants are equivalent', async ({ request }) => {
  const html = await request.get('/')
  expect(html.headers()['cache-control']).toBe('no-cache')
  const src = (await html.text()).match(/src="(\/_next\/static\/chunks\/[^"]+\.js)"/)?.[1]
  expect(src).toBeTruthy()
  const plain = await request.get(src!, { headers: { 'Accept-Encoding': 'identity' } })
  expect(plain.headers()['cache-control']).toContain('immutable')
  expect(plain.headers()['content-encoding']).toBeUndefined()
  for (const encoding of ['gzip', 'br']) {
    const compressed = await request.get(src!, { headers: { 'Accept-Encoding': encoding } })
    expect(compressed.headers()['content-encoding']).toBe(encoding)
    expect(compressed.headers()['vary']).toContain('Accept-Encoding')
    expect((await compressed.body()).equals(await plain.body())).toBe(true)
  }
  const missing = await request.get('/_next/static/chunks/missing.js')
  expect(missing.status()).toBe(404)
  expect(missing.headers()['cache-control']).toBeUndefined()
})

test('profile uses a private photo without refetching on navigation', async ({ page }) => {
  let requests = 0
  page.on('request', (request) => {
    if (request.url().endsWith('/api') && request.postDataJSON()?.action === 'profilePhoto') requests++
  })
  const response = page.waitForResponse(
    (r) => r.url().endsWith('/api') && r.request().postDataJSON().action === 'profilePhoto',
  )
  await launch(page)
  const avatar = await response
  expect(avatar.status()).toBe(200)
  expect(avatar.headers()['cache-control']).toBe('private, no-store')
  expect((await avatar.json()).photoUrl).toMatch(/^data:image\/jpeg;base64,/)
  const header = page.locator('.profile .portrait img')
  await expect(header).toHaveJSProperty('naturalWidth', 8)
  await expect(header).toHaveAttribute('width', '36')
  await page.locator('.profile').click()
  const profile = page.locator('.preferences .portrait img')
  await expect(profile).toHaveJSProperty('naturalWidth', 8)
  await expect(profile).toHaveAttribute('width', '64')
  expect(requests).toBe(1)
})

test('journal, statistics and responsive layout', async ({ page }) => {
  await launch(page)
  await expect(page.locator('button.weekly')).toContainText('1')
  for (const width of [320, 390, 768, 1440]) {
    await page.setViewportSize({ width, height: 844 })
    await expect
      .poll(() => page.evaluate(() => document.documentElement.scrollWidth))
      .toBeLessThanOrEqual(width)
  }
  await page.setViewportSize({ width: 390, height: 844 })
  await page.screenshot({ path: '../target/miniapp-home.png' })
  const result = await new AxeBuilder({ page }).withTags(['wcag2a']).analyze()
  expect(result.violations.map((v) => v.id)).toEqual([])
  await page.locator('button.weekly').click()
  await expect(page.locator('.chart-day')).toHaveCount(7)
  await page.locator('.stats-back').click()
  await page.getByRole('button', { name: 'Журнал', exact: true }).click()
  await page.getByRole('searchbox').fill('private')
  const item = page.locator('.day-group .item')
  await expect(item).toContainText('private journal')
  await expect(item.locator('.author-photo')).toBeVisible()
  await expect(item.locator('button.author-photo, button.name')).toHaveCount(0)
  await item.locator('.excerpt').click()
  await expect(page.getByRole('dialog')).toContainText('private journal')
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await page.getByRole('searchbox').fill('missing')
  await expect(page.locator('.day-group .item')).toHaveCount(0)
})

test('responder and sticker preferences persist after reload', async ({ page }) => {
  await launch(page)
  await page.getByRole('button', { name: 'Модули' }).click()
  await page.getByRole('button', { name: 'Автоответчик', exact: true }).click()
  const message = page.getByRole('textbox', { name: 'Сообщение' })
  await expect(message).toHaveValue('private')
  await message.fill('Saved from Chromium')
  await page.getByRole('button', { name: 'Сохранить', exact: true }).click()
  await expect(page.getByText('Автоответ сохранён')).toBeVisible()
  await page.reload()
  await expect(message).toHaveValue('Saved from Chromium')
  await page.getByRole('button', { name: 'Тайм-статус', exact: true }).click()
  await expect(page.getByRole('button', { name: '(05:30 PM)', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  )
  await page.screenshot({ path: '../target/miniapp-modules.png' })
  await page.getByRole('button', { name: 'Чистка стикеров', exact: true }).click()
  const skip = page.getByRole('switch', { name: 'Не трогать мои стикеры' })
  await skip.click()
  await expect(skip).toHaveAttribute('aria-busy', 'false')
  await page.reload()
  await expect(skip).toBeChecked()
})

test('rights, supported switches and timer format survive a new launch', async ({ page }) => {
  await launch(page)
  await page.locator('.connection').click()
  await expect(page.getByText('Права бота')).toBeVisible()
  await page.getByRole('button', { name: 'Модули' }).click()
  const responder = page.getByRole('switch', { name: 'Автоответчик' })
  await responder.click()
  await expect(responder).toHaveAttribute('aria-busy', 'false')
  await expect(responder).toBeChecked()
  await page.getByRole('button', { name: 'Тайм-статус', exact: true }).click()
  const plain = page.getByRole('button', { name: '12:00', exact: true })
  await plain.click()
  await page.getByRole('button', { name: 'Сохранить', exact: true }).click()
  await expect(page.getByText('Тайм-статус сохранён')).toBeVisible()
  await page.reload()
  await expect(plain).toHaveAttribute('aria-pressed', 'true')
  await expect(responder).toBeChecked()
})

test('account sheet has no credential fields, locale persists', async ({ page }) => {
  await launch(page)
  await page.locator('.profile').click()
  await page.getByText('Аккаунт для модулей').click()
  await expect(page.getByRole('dialog').getByText('Вход выполнен')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Открыть чат' })).toBeVisible()
  await expect(page.locator('input')).toHaveCount(0)
  await page.getByRole('button', { name: 'Открыть чат' }).click()
  await expect
    .poll(() => page.evaluate(() => sessionStorage.getItem('telegramLink')))
    .toBe('/test_bot?start=account')
  await page.reload()
  await page.getByRole('button', { name: 'Настройки' }).click()
  await page.getByRole('button', { name: 'English' }).click()
  await expect(page.getByRole('heading', { name: 'Language' })).toBeVisible()
  await page.reload()
  await expect(page.getByRole('heading', { name: 'Language' })).toBeVisible()
})

function viewerId(init: string) {
  return String(JSON.parse(new URLSearchParams(init).get('user')!).id)
}

test('new viewer has no sample activity and gets commands from the bot', async ({ page }) => {
  await launch(page, process.env.ISKRA_TEST_NEW!)
  await expect(page.getByText('Подключите бота')).toBeVisible()
  await expect(page.locator('.recent, .tour, .weekly')).toHaveCount(0)
  await page.getByRole('button', { name: 'Команды' }).click()
  for (const command of ['$mute', '$zaebu', '$stopzaebu']) {
    await expect(page.getByText(command, { exact: true })).toBeVisible()
  }
})

async function checkFormLayout(page: Page) {
  const form = page.getByRole('dialog').locator('form')
  await expect(form.locator('button[type="submit"]')).toBeVisible()
  for (const width of [320, 390, 746]) {
    await page.setViewportSize({ width, height: 480 })
    const bounds = await form.evaluate((node) => {
      const field = node.querySelector('input')!.getBoundingClientRect()
      const button = node.querySelector('button[type="submit"]')!.getBoundingClientRect()
      return {
        gap: button.top - field.bottom,
        left: button.left - field.left,
        right: button.right - field.right,
      }
    })
    expect(bounds).toEqual({ gap: 12, left: 0, right: 0 })
  }
}

test('admin can find a real user and open the broadcast handler', async ({ page }) => {
  await launch(page, process.env.ISKRA_TEST_ADMIN!)
  await page.getByRole('button', { name: 'Админ', exact: true }).click()
  await page.getByRole('button', { name: /Рассылка/ }).click()
  await expect
    .poll(() => page.evaluate(() => sessionStorage.getItem('telegramLink')))
    .toBe('/test_bot?start=broadcast')
  await page.getByText('Поиск пользователя').click()
  const input = page.getByRole('textbox')
  await checkFormLayout(page)
  const id = viewerId(process.env.ISKRA_TEST_INIT!)
  await input.fill(id)
  await input.press('Enter')
  await expect(page.getByText('ID ' + id)).toBeVisible()
})

test('periodic and resume updates sync settings and preserve a local draft', async ({ page, request }) => {
  await page.clock.install()
  const init = process.env.ISKRA_TEST_NEW!
  await launch(page, init)
  await page.getByRole('button', { name: 'Модули' }).click()
  await page.getByRole('button', { name: 'Автоответчик', exact: true }).click()
  const message = page.getByRole('textbox', { name: 'Сообщение' })
  async function changeFromAnotherSession(text: string, trigger: 'resume' | 'interval' = 'resume') {
    const saved = await request.post('/api', {
      headers: { Authorization: 'tma ' + init },
      data: { action: 'saveResponder', text, buttons: [] },
    })
    expect(saved.status()).toBe(200)
    const overview = page.waitForResponse(
      (r) => r.url().endsWith('/api') && r.request().postDataJSON().action === 'overview',
    )
    if (trigger === 'interval') await page.clock.fastForward(30_000)
    else await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))
    expect((await overview).status()).toBe(200)
  }
  await expect(message).toHaveValue('')
  await changeFromAnotherSession('periodic update', 'interval')
  await expect(message).toHaveValue('periodic update')
  await changeFromAnotherSession('from chat')
  await expect(message).toHaveValue('from chat')
  await message.fill('draft')
  await changeFromAnotherSession('updated in chat')
  await expect(message).toHaveValue('draft')
  await page.getByRole('button', { name: 'Сохранить', exact: true }).click()
  await expect(page.getByText('Автоответ сохранён')).toBeVisible()
  await changeFromAnotherSession('after save')
  await expect(message).toHaveValue('after save')
})

test('revoking access removes the running application on resume', async ({ page, request }) => {
  const init = process.env.ISKRA_TEST_NEW!
  await launch(page, init)
  async function manage(kind: 'ban' | 'unban') {
    const target = viewerId(init)
    const operation = kind === 'ban' ? { kind, target, termDays: 1, reason: 'test' } : { kind, target }
    const result = await request.post('/api', {
      headers: { Authorization: 'tma ' + process.env.ISKRA_TEST_ADMIN! },
      data: { action: 'admin', operation },
    })
    expect(result.status()).toBe(200)
  }
  await manage('ban')
  try {
    await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))
    await expect(page.locator('h1')).toContainText(/доступ закрыт/i)
    await expect(page.locator('.profile, .dock')).toHaveCount(0)
  } finally {
    await manage('unban')
  }
})

test('journal storage is opt-in and counters outlive the 150 entry window', async ({ page }) => {
  await launch(page, process.env.ISKRA_TEST_STORAGE!)
  await expect(page.locator('button.weekly .stat-value > [aria-hidden=true]')).toHaveText('151')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('Настройки').click()
  await button('Сохранять журнал').click()
  await expect(button('Отключить сохранение')).toBeVisible()
  await page.reload()
  await button('Отключить сохранение').click()
  await button('Отмена').click()
  await button('Отключить сохранение').click()
  await button('Отключить сохранение').click()
  await expect(button('Сохранять журнал')).toBeVisible()
  await button('Главная').click()
  await expect(page.locator('button.weekly .stat-value > [aria-hidden=true]')).toHaveText('151')
  await button('Настройки').click()
  await button('Удалить журнал и статистику').click()
  await button('Удалить журнал и статистику').click()
  await expect(button('Сохранять журнал')).toBeVisible()
  await button('Главная').click()
  await page.reload()
  await expect(page.locator('.dock')).toBeVisible()
  await expect(page.locator('button.weekly')).toHaveCount(0)
})
