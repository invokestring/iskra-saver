import { initTheme, setSystemTheme } from './theme'
import { isTMA } from '@tma.js/bridge'

let native: typeof import('./native') | undefined

export async function connect(signal: AbortSignal) {
  const viewport = window.visualViewport
  if (viewport) {
    const style = document.documentElement.style
    const resize = () => {
      if (viewport.scale === 1)
        style.setProperty('--visible-height', viewport.height + viewport.offsetTop + 'px')
      else style.removeProperty('--visible-height')
    }
    resize()
    viewport.addEventListener('resize', resize, { signal })
    viewport.addEventListener('scroll', resize, { signal })
    signal.addEventListener('abort', () => style.removeProperty('--visible-height'), { once: true })
  }
  if (!isTMA()) {
    const theme = window.matchMedia('(prefers-color-scheme: dark)')
    initTheme(theme.matches)
    theme.addEventListener('change', (event) => setSystemTheme(event.matches), { signal })
    return
  }
  native = await import('./native')
  if (!signal.aborted) return native.connect()
}

export function telegramLanguage() {
  return native?.telegramLanguage()
}

export function haptic(kind: 'selection' | 'success' | 'warning' | 'error' = 'selection') {
  native?.haptic(kind)
}

export function openLink(url: string) {
  haptic()
  if (native) native.openLink(url)
  else window.open(url, '_blank', 'noopener,noreferrer')
}

export function bindActivity(change: (active: boolean) => void) {
  return native?.bindActivity(change)
}

export function bindBack(back?: () => void) {
  return native?.bindBack(back)
}

export function confirmClosing() {
  return native?.confirmClosing()
}

export function nativeButton() {
  return native?.nativeButton() ?? false
}

export function bindMain(text: string, run: () => void, disabled: boolean) {
  return native?.bindMain(text, run, disabled)
}
