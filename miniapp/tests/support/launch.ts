import { expect, type Page } from '@playwright/test'

export async function launch(page: Page, init = process.env.ISKRA_TEST_INIT!) {
  await page.addInitScript(() => {
    Object.assign(window, {
      TelegramWebviewProxy: {
        postEvent(event: string, value: string) {
          if (event === 'web_app_open_tg_link') {
            sessionStorage.setItem('telegramLink', JSON.parse(value).path_full)
          }
        },
      },
    })
  })
  const params = new URLSearchParams({
    tgWebAppPlatform: 'android',
    tgWebAppVersion: '8.0',
    tgWebAppThemeParams: JSON.stringify({ bg_color: '#101010', text_color: '#ffffff' }),
    tgWebAppData: init,
  })
  await page.goto('/#' + params)
  await expect(page.locator('.profile')).toContainText('Тест + &')
  await expect(page.locator('.dock button')).toHaveCount(init === process.env.ISKRA_TEST_ADMIN ? 5 : 4)
}
