import { preference, remember } from './i18n'

type Scheme = 'light' | 'dark'
type Mode = Scheme | 'system'
const listeners = new Set<() => void>()
let mode: Mode = 'system'
let system: Scheme = 'light'
let syncChrome: ((dark: boolean) => void) | undefined

export function themeSnapshot() {
  return mode
}
export function effectiveTheme() {
  return mode === 'system' ? system : mode
}
export function watchTheme(listener: () => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}
function apply() {
  const value = effectiveTheme()
  document.documentElement.dataset.theme = value
  const dark = value === 'dark'
  document
    .querySelectorAll('meta[name="theme-color"]')
    .forEach((meta) => meta.setAttribute('content', dark ? '#0a0a0a' : '#f4f4f4'))
  syncChrome?.(dark)
  listeners.forEach((listener) => listener())
}
export function setSystemTheme(dark: boolean) {
  system = dark ? 'dark' : 'light'
  if (mode === 'system') apply()
}
export function initTheme(dark: boolean, sync?: (dark: boolean) => void) {
  syncChrome = sync
  const saved = preference('theme')
  mode = saved === 'light' || saved === 'dark' ? saved : 'system'
  system = dark ? 'dark' : 'light'
  apply()
}
export function chooseTheme(value: string) {
  if (value !== 'dark' && value !== 'light' && value !== 'system') return
  const update = () => {
    mode = value
    remember('theme', value)
    apply()
  }
  if (!matchMedia('(prefers-reduced-motion: reduce)').matches && document.startViewTransition) {
    document.startViewTransition(update)
  } else update()
}
