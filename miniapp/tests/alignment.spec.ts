import { test, expect, type Page } from '@playwright/test'
import { launch } from './support/launch'

const widths = [320, 375, 390, 430, 768, 1440]

async function checkAlignment(page: Page, section: string) {
  const issues = await page.evaluate((section) => {
    const offsets: string[] = []
    const box = (el: Element) => el.getBoundingClientRect()
    const frame = box(document.querySelector('.app-header')!)
    function aligned(label: string, a: number, b: number) {
      if (Math.abs(a - b) > 0.5) offsets.push(label + ' ' + (a - b) + 'px')
    }
    const panels = document.querySelectorAll(
      '.screen > .wrap, .module-tree, .weekly, .preferences > .panel, .search, .day-group ul, .home-grid',
    )
    for (const el of panels) {
      const r = box(el)
      aligned(el.className + ' left', r.left, frame.left)
      aligned(el.className + ' right', r.right, frame.right)
    }
    const dock = box(document.querySelector('.dock')!)
    aligned('dock center', (dock.left + dock.right) / 2, (frame.left + frame.right) / 2)
    const row = (selector: string) => {
      const rows = Array.from(document.querySelectorAll(selector))
      const columns = new Map<string, number>()
      for (const el of rows) {
        const r = box(el)
        const center = r.top + r.height / 2
        for (const child of el.querySelectorAll(
          '.tile, .chevron, .switch, .tile + span, :scope > svg, :scope > span',
        )) {
          const c = box(child)
          if (!c.width) continue
          const key = child.matches('svg:last-child') ? 'arrow' : child.classList[0] || child.tagName
          const x = c.left + (child.classList.contains('chevron') ? c.width / 2 : 0)
          if (!columns.has(key)) columns.set(key, x)
          aligned(key + ' x', x, columns.get(key)!)
          aligned(key + ' y', c.top + c.height / 2, center)
        }
      }
    }
    row('.module-head')
    row('.shortcut')
    for (const group of document.querySelectorAll('.filters, .choices, .dock')) {
      const items = Array.from(group.querySelectorAll('button'), box)
      for (const item of items) aligned(group.className + ' width', item.width, items[0].width)
    }
    if (section === 'timer') {
      for (const button of document.querySelectorAll('.branch .choices button')) {
        aligned('timer button height', box(button).height, 44)
        if (button.scrollWidth > button.clientWidth) offsets.push('timer label overflow')
      }
      if (innerWidth === 390 && box(document.querySelector('.module-tree')!).bottom > dock.top - 12)
        offsets.push('timer clearance ' + (dock.top - box(document.querySelector('.module-tree')!).bottom))
      const label = box(document.querySelector('.module-head .tile + span')!)
      const toggle = box(document.querySelector('.module-head .switch')!)
      for (const field of document.querySelectorAll(
        '.branch > .choices, .branch > .btn, .branch > .bubble',
      )) {
        aligned('editor left', box(field).left, label.left)
        aligned('editor right', box(field).right, toggle.right)
      }
    }
    if (document.documentElement.scrollWidth > innerWidth) offsets.push('overflow')
    return offsets
  }, section)
  expect.soft(issues, section + ' at ' + page.viewportSize()!.width).toEqual([])
}

async function guides(page: Page, section: string) {
  await page.evaluate(() => {
    const overlay = document.createElement('div')
    overlay.id = 'test-lines'
    overlay.style.cssText = 'position:fixed;inset:0;pointer-events:none;z-index:1000'
    document.body.append(overlay)
    const origin = overlay.getBoundingClientRect()
    function line(position: number, vertical: boolean, color: string) {
      const mark = document.createElement('div')
      const at = Math.round(position - (vertical ? origin.left : origin.top)) + 'px'
      mark.style.cssText =
        'position:absolute;background:' +
        color +
        ';' +
        (vertical ? 'left:' + at + ';top:0;bottom:0;width:1px' : 'top:' + at + ';left:0;right:0;height:1px')
      overlay.append(mark)
    }
    const rect = (selector: string) => document.querySelector(selector)?.getBoundingClientRect()
    const header = rect('.app-header')!
    line(header.left, true, '#00edff')
    line(header.right, true, '#00edff')
    for (const sel of [
      '.module-head .tile',
      '.module-head .chevron',
      '.module-head .switch',
      '.shortcut > svg:first-child',
      '.shortcut > svg:last-child',
    ]) {
      const r = rect(sel)
      if (r?.width) line(r.left + r.width / 2, true, '#47f7cd99')
    }
    const text = rect('.module-head .tile + span, .shortcut span')
    if (text) line(text.left, true, '#ffb545cc')
    for (const el of document.querySelectorAll('.module-head, .shortcut, .header-actions, .dock')) {
      const r = el.getBoundingClientRect()
      line(r.top + r.height / 2, false, '#ff75ca99')
    }
  })
  await page.screenshot({ path: '../target/alignment-' + section + '.png' })
  await page.locator('#test-lines').evaluate((node) => node.remove())
}

test('alignment and pixel stability after opening and closing a module', async ({ page }) => {
  await launch(page)
  await page.evaluate(() => document.fonts.ready)
  for (const [section, name, selector] of [
    ['home', '', '.quick'],
    ['journal', 'Журнал', '.filters'],
    ['settings', 'Настройки', '.preferences'],
    ['modules', 'Модули', '.module-tree'],
  ]) {
    if (name) await page.getByRole('button', { name, exact: true }).click()
    await expect(page.locator(selector)).toBeVisible()
    for (const width of widths) {
      await page.setViewportSize({ width, height: 844 })
      await checkAlignment(page, section)
      if (width === 390 && (section === 'home' || section === 'modules')) await guides(page, section)
    }
  }
  const timer = page.getByRole('button', { name: 'Тайм-статус', exact: true })
  for (const width of widths) {
    await page.setViewportSize({ width, height: 844 })
    await page.mouse.move(0, 0)
    const before = await page.screenshot({ path: '../target/modules-before-' + width + '.png' })
    await timer.click()
    await expect(page.locator('.branch .choices').first()).toBeVisible()
    await checkAlignment(page, 'timer')
    if (width === 390) {
      await page.mouse.move(0, 0)
      await guides(page, 'timer')
    }
    await timer.click()
    await expect(page.locator('.module-body')).toHaveCount(0)
    await page.mouse.move(0, 0)
    const after = await page.screenshot({ path: '../target/modules-after-' + width + '.png' })
    const difference = await page.evaluate(
      async (images) => {
        const pixels = await Promise.all(
          images.map(async (source) => {
            const bytes = Uint8Array.from(atob(source), (char) => char.charCodeAt(0))
            const image = await createImageBitmap(new Blob([bytes], { type: 'image/png' }))
            const ctx = new OffscreenCanvas(image.width, image.height).getContext('2d')!
            ctx.drawImage(image, 0, 0)
            image.close()
            return new Uint32Array(ctx.getImageData(0, 0, ctx.canvas.width, ctx.canvas.height).data.buffer)
          }),
        )
        let changed = 0
        for (let i = 0; i < pixels[0].length; i++) {
          if (pixels[0][i] !== pixels[1][i]) changed++
        }
        return changed
      },
      [before.toString('base64'), after.toString('base64')],
    )
    expect.soft(difference, 'changed pixels at ' + width).toBe(0)
  }
})

test.describe('motion', () => {
  test.use({ reducedMotion: 'no-preference', viewport: { width: 390, height: 680 } })

  test('accordion moves in one direction while header and navigation stay fixed', async ({ page }) => {
    await launch(page)
    await page.getByRole('button', { name: 'Модули', exact: true }).click()
    const timer = page.getByRole('button', { name: 'Тайм-статус', exact: true })
    await expect(timer).toBeVisible()
    const result = await timer.evaluate(async (button) => {
      const rect = (selector: string) => document.querySelector(selector)!.getBoundingClientRect()
      const origin = () => [rect('.dock').y, rect('.app-header').y, rect('.module-tree').x]
      const initial = origin()
      const heights: number[] = []
      let shift = 0
      const collect = () => {
        shift = Math.max(shift, ...origin().map((position, i) => Math.abs(position - initial[i])))
        heights.push(rect('.module-tree').height)
      }
      collect()
      if (!(button instanceof HTMLButtonElement)) throw new Error('Expected the module button')
      button.click()
      const nextFrame = () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() => {
            collect()
            resolve()
          }),
        )
      const deadline = performance.now() + 2000
      while (performance.now() < deadline) {
        await nextFrame()
        if (heights.at(-1)! > heights[0] && heights.slice(-4).every((n) => n === heights.at(-1))) break
      }
      const content = document.querySelector('main')!
      content.scrollTo(0, content.scrollHeight)
      await nextFrame()
      const scrolled = content.scrollTop
      content.scrollTo(0, 0)
      await nextFrame()
      return { heights, shift, scrolled }
    })
    expect(result.shift).toBe(0)
    expect(result.scrolled).toBeGreaterThan(0)
    expect(new Set(result.heights).size).toBeGreaterThan(2)
    for (const [i, height] of result.heights.entries()) {
      if (i) expect(height).toBeGreaterThanOrEqual(result.heights[i - 1] - 0.5)
    }
  })
})
