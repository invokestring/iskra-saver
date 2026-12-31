import { test, expect, type Page } from '@playwright/test'
import { launch } from './support/launch'
import ru from '../lib/messages/ru.json' with { type: 'json' }
import en from '../lib/messages/en.json' with { type: 'json' }
import pl from '../lib/messages/pl.json' with { type: 'json' }

const sizes = [
  [320, 568],
  [375, 667],
  [390, 844],
  [430, 932],
  [746, 350],
  [768, 1024],
  [1024, 768],
]

async function inspect(page: Page, name: string) {
  await page.evaluate(() => document.fonts.ready)
  const modal = (await page.getByRole('dialog').count()) > 0
  for (const [width, height] of sizes) {
    await page.setViewportSize({ width, height })
    const errors = await page.evaluate(async (modal) => {
      await new Promise(requestAnimationFrame)
      const problems = new Set<string>()
      const root = modal ? document.querySelector('[role=dialog]')! : document.querySelector('.screen')!
      const rect = (el: Element) => el.getBoundingClientRect()
      const describe = (el: Element) => el.classList[0] || el.tagName
      const frame = rect(root)
      if (frame.left < -0.5 || frame.right > innerWidth + 0.5) problems.add('frame width')
      if (modal && (frame.top < -0.5 || frame.bottom > innerHeight + 0.5)) problems.add('frame height')
      const body = root.querySelector('.sheet-body')
      if (body) {
        const header = rect(root.querySelector('.sheet-head')!)
        const area = rect(body)
        if (header.bottom > area.top + 0.5 || area.height < 60) problems.add('sheet body height')
        if (Math.abs(header.left - area.left) > 0.5 || Math.abs(header.right - area.right) > 0.5)
          problems.add('sheet edges')
        const inset = parseFloat(getComputedStyle(body).paddingLeft)
        for (const element of body.querySelectorAll(
          ':scope > .btn, :scope > .field, :scope > .choices, :scope > .form, :scope > .bubble',
        )) {
          const item = rect(element)
          if (
            Math.abs(item.left - area.left - inset) > 0.5 ||
            Math.abs(area.right - item.right - inset) > 0.5
          )
            problems.add('sheet inset ' + describe(element))
        }
      }
      const controls = Array.from(root.querySelectorAll('button, input, textarea')).filter(
        (el) => !el.closest('[inert]') && rect(el).width,
      )
      for (const [i, el] of controls.entries()) {
        const a = rect(el)
        if (a.left < frame.left - 0.5 || a.right > frame.right + 0.5) problems.add('outside ' + describe(el))
        if (el.tagName === 'BUTTON' && el.scrollWidth > el.clientWidth + 1)
          problems.add('overflow ' + describe(el) + ' ' + el.textContent?.slice(0, 18))
        for (const sibling of controls.slice(i + 1)) {
          const b = rect(sibling)
          if (
            Math.min(a.right, b.right) - Math.max(a.left, b.left) > 0.5 &&
            Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 0.5
          )
            problems.add('overlap ' + describe(el) + ' ' + describe(sibling))
        }
      }
      for (const el of root.querySelectorAll(
        '.sheet-body,.tour-card,.choices,.stack,.form,.module-body,.panel,.activity,.topics,.bubble,.row,.admin-page,.plot,.branch',
      )) {
        if (el.scrollWidth > el.clientWidth + 1)
          problems.add('width ' + describe(el) + ' ' + (el.scrollWidth - el.clientWidth))
      }
      for (const group of root.querySelectorAll('.choices, .chart, .filters')) {
        const buttons = Array.from(group.querySelectorAll('button'))
        for (const button of buttons) {
          if (Math.abs(rect(button).width - rect(buttons[0]).width) > 0.5)
            problems.add('unequal widths ' + describe(group))
          if (group.matches('.choices') && rect(button.querySelector('span:last-child')!).height > 24)
            problems.add('wrapped ' + button.textContent)
        }
      }
      if (!modal) {
        const heading = document.querySelector('h1')!
        if (heading.scrollWidth > heading.clientWidth + 1) problems.add('title clipped')
        if (
          rect(document.querySelector('.app-header')!).bottom >
          rect(document.querySelector('main')!).top + 0.5
        )
          problems.add('header overlaps content')
        const last = controls.at(-1)
        const dock = rect(document.querySelector('.dock')!)
        const region = document.querySelector('main')!
        const toast = document.querySelector('.toast')
        if (toast && rect(toast).top < rect(region).bottom) problems.add('toast overlaps content')
        if (Math.abs(rect(toast ?? region).bottom + 12 - dock.top) > 0.5) problems.add('dock gap')
        if (
          last &&
          rect(last).bottom - (region.scrollHeight - region.clientHeight - region.scrollTop) >
            rect(region).bottom + 1
        )
          problems.add('last under dock')
      }
      return [...problems]
    }, modal)
    expect.soft(errors, name + ' ' + width).toEqual([])
    if (width === 320 && process.env.ISKRA_SCREENSHOTS)
      await page.screenshot({ path: '../target/ui-local/' + name + '.png' })
  }
  await page.setViewportSize({ width: 390, height: 844 })
}
async function closeSheet(page: Page) {
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
}

for (const [locale, labels] of Object.entries({ ru, en, pl })) {
  test.describe(locale, () => {
    test.beforeEach(async ({ page }) => {
      await page.addInitScript((lang) => localStorage.setItem('iskra.language', lang), locale)
    })
    test('navigation and sheets', async ({ page }) => {
      test.setTimeout(90000)
      await page.route('**/api', async (route) => {
        if (route.request().postDataJSON().action !== 'overview') return route.continue()
        const response = await route.fetch()
        const data = await response.json()
        const chat = { name: 'N'.repeat(60), username: 'a'.repeat(32) }
        data.viewer.lastName = chat.name
        data.viewer.username = chat.username
        data.connection.botUsername = 'b'.repeat(29) + 'bot'
        const at = data.journal[0].at - 60000
        data.journal.push(
          { chat, at, id: -1, kind: 'edited', before: 'A'.repeat(140), after: 'B'.repeat(140) },
          { chat, at, id: -2, kind: 'media', media: { type: 'photo', caption: 'C'.repeat(130) } },
        )
        await route.fulfill({ response, json: data })
      })
      await launch(page)
      const btn = (name: string) => page.getByRole('button', { name, exact: true })
      const check = (section: string) => inspect(page, locale + '-' + section)
      const sheet = async (section: string) => {
        await expect(page.getByRole('dialog')).toBeVisible()
        await check(section)
        await closeSheet(page)
      }
      await check('home')
      await btn(labels.commands).click()
      await expect(page.getByRole('dialog')).toBeVisible()
      await check('commands')
      await page.locator('.sheet-body .row-body').first().click()
      await expect(page.getByRole('dialog').getByRole('status')).toBeVisible()
      await closeSheet(page)
      await page.locator('.connection').click()
      await check('bot')
      await page.getByText(labels.howToConnect, { exact: true }).click()
      await expect(page.getByRole('dialog')).toBeVisible()
      await check('guide')
      await page.locator('.sheet .choices button').first().click()
      await check('premium')
      await closeSheet(page)
      await page.locator('.header-actions button').click()
      await page.locator('.profile').click()
      await check('profile')
      await page.getByText(labels.moduleAccount, { exact: true }).click()
      await sheet('account')
      await btn(labels.settings).click()
      await check('settings')
      await page.getByText(labels.guides, { exact: true }).click()
      await page.locator('.topic button').first().click()
      await check('help')
      await page.getByText(labels.tour, { exact: true }).click()
      await expect(page.locator('.tour')).toBeVisible()
      for (let i = 0; i < 3; i++) {
        await check('tour' + i)
        await page.locator('.tour .primary').click()
      }
      await expect(page.getByRole('dialog')).toHaveCount(0)
      await btn(labels.home).click()
      await page.locator('button.weekly').click()
      await page.locator('.chart-day').last().click()
      await check('statistics')
      for (const period of [2, 3]) {
        await page.locator('.plot .choices button').nth(period).click()
        await check('period' + period)
      }
      await page.locator('.stats-back').click()
      await btn(labels.journal).click()
      await expect(page.locator('.filters button')).toHaveCount(4)
      await check('journal')
      await page.getByRole('searchbox').fill('zzzzzzzzzz')
      await expect(page.locator('.empty')).toBeVisible()
      await check('empty')
      await page.getByRole('searchbox').fill('')
      for (const [i, kind] of ['deleted', 'edit', 'media'].entries()) {
        const item = page.locator('.day-group .item').nth(i)
        const verifyProfile = async (container: typeof item) => {
          if (i === 0) {
            await expect(container.locator('.name')).toBeVisible()
            await expect(container.locator('button.author-photo, button.name')).toHaveCount(0)
            return
          }
          for (const selector of ['.author-photo', '.name']) {
            await page.evaluate(() => sessionStorage.removeItem('telegramLink'))
            await container.locator(selector).click()
            const link = await page.evaluate(() => sessionStorage.getItem('telegramLink'))
            expect(link).toBe('/' + 'a'.repeat(32) + '?profile')
          }
        }
        await verifyProfile(item)
        await expect(page.getByRole('dialog')).toHaveCount(0)
        await item.locator('.excerpt').click()
        await verifyProfile(page.getByRole('dialog'))
        await sheet(kind)
      }
      await btn(labels.modules).click()
      for (const [i, key] of ['responder', 'timer', 'onliner', 'cards', 'stickers'].entries()) {
        await page.locator('.module-head > button:first-child').nth(i).click()
        await expect(page.locator('.module-body')).toHaveCount(1)
        await check(key)
        if (key === 'responder') {
          await page.locator('.module-body textarea').fill('x'.repeat(500))
          await btn(labels.addButton).click()
          await btn(labels.addButton).click()
          await expect(page.getByRole('alert').filter({ hasText: /.+/ })).toBeVisible()
          await check('button')
        }
        if (key === 'timer') {
          await page.getByText(labels.timeZone, { exact: true }).click()
          await page.getByRole('searchbox').fill('Moscow')
          await check('cities')
        }
        if (key === 'cards') {
          await page.locator('.module-body .row-body').first().click()
          await check('target')
          await btn(labels.backToBots).click()
          await btn(labels.addBot).click()
          await check('add-card')
        }
      }
    })
    test('module setup dialogs', async ({ page }) => {
      await page.route('**/api', async (route) => {
        if (route.request().postDataJSON().action !== 'overview') return route.continue()
        const response = await route.fetch()
        const data = await response.json()
        data.modules.responder.configured = false
        data.modules.responder.text = ''
        await route.fulfill({ response, json: data })
      })
      await launch(page, process.env.ISKRA_TEST_NEW!)
      await inspect(page, locale + '-welcome')
      await page.getByRole('button', { name: labels.modules, exact: true }).click()
      for (const key of ['timer', 'responder'] as const) {
        await page
          .getByRole('switch', { name: key === 'timer' ? labels.nameClock : labels.autoReply })
          .click()
        await expect(page.getByRole('dialog')).toBeVisible()
        await inspect(page, locale + '-setup-' + key)
        await closeSheet(page)
      }
    })

    test('admin layout', async ({ page }) => {
      await launch(page, process.env.ISKRA_TEST_ADMIN!)
      await page.getByRole('button', { name: labels.admin, exact: true }).click()
      await expect(page.locator('.admin-page')).toBeVisible()
      await inspect(page, locale + '-admin')
      for (const title of ['bans', 'findAUser', 'stopBot'] as const) {
        await page.getByText(labels[title], { exact: true }).click()
        await expect(page.getByRole('dialog')).toBeVisible()
        await inspect(page, locale + '-' + title)
        if (title === 'bans') {
          await page.getByRole('dialog').locator('input').last().focus()
          await page.evaluate(() => {
            const style = document.documentElement.style
            style.setProperty('--tg-viewport-height', '300px')
            style.setProperty('--tg-viewport-safe-area-inset-top', '20px')
            style.setProperty('--tg-viewport-safe-area-inset-bottom', '16px')
          })
          const body = page.locator('.sheet-body')
          for (const target of [body.locator('input').last(), body.locator('button').last()]) {
            await target.scrollIntoViewIfNeeded()
            const bounds = await target.evaluate((el) => {
              const visible = el.closest('.sheet-body')!.getBoundingClientRect()
              const box = el.getBoundingClientRect()
              return {
                top: box.top >= visible.top - 0.5,
                bottom: box.bottom <= visible.bottom + 0.5,
                visible: visible.top >= 20 && visible.bottom <= 284,
              }
            })
            expect(bounds).toEqual({ top: true, bottom: true, visible: true })
          }
          await page.evaluate(() => {
            const style = document.documentElement.style
            style.removeProperty('--tg-viewport-height')
            style.removeProperty('--tg-viewport-safe-area-inset-top')
            style.removeProperty('--tg-viewport-safe-area-inset-bottom')
          })
        }
        await closeSheet(page)
      }
    })
  })
}
