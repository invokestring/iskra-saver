import { initTheme, setSystemTheme } from './theme'
import {
  init,
  initData,
  themeParams,
  viewport,
  miniApp,
  backButton,
  mainButton,
  closingBehavior,
  hapticFeedback,
  openTelegramLink,
  swipeBehavior,
} from '@tma.js/sdk'

let mounted = false
export function connect() {
  if (!mounted) {
    init()
    themeParams.mount()
    themeParams.bindCssVars()
    miniApp.mount()
    initData.restore()
    initTheme(themeParams.isDark(), (dark) => {
      const bg = dark ? '#0a0a0a' : '#f4f4f4'
      miniApp.setBgColor.ifAvailable(bg)
      miniApp.setHeaderColor.ifAvailable(bg)
      miniApp.setBottomBarColor.ifAvailable(bg)
    })
    themeParams.isDark.sub(() => setSystemTheme(themeParams.isDark()))
    backButton.mount.ifAvailable()
    mainButton.mount.ifAvailable()
    closingBehavior.mount.ifAvailable()
    swipeBehavior.mount.ifAvailable()
    swipeBehavior.disableVertical.ifAvailable()
    viewport.expand.ifAvailable()
    void viewport
      .mount({ timeout: 2500 })
      .then(() => {
        viewport.bindCssVars()
        viewport.expand.ifAvailable()
      })
      .catch(() => undefined)
    miniApp.ready()
    mounted = true
  }
}
export function bindActivity(change: (active: boolean) => void) {
  change(miniApp.isActive())
  return miniApp.isActive.sub(change)
}

export function haptic(kind: 'selection' | 'success' | 'warning' | 'error' = 'selection') {
  if (!mounted) return
  if (kind === 'selection') hapticFeedback.impactOccurred.ifAvailable('light')
  else hapticFeedback.notificationOccurred.ifAvailable(kind)
}
export function openLink(url: string) {
  if (mounted && url.startsWith('https://t.me/') && openTelegramLink.isAvailable()) openTelegramLink(url)
  else window.open(url, '_blank', 'noopener,noreferrer')
}
export function bindBack(back?: () => void) {
  if (!mounted || !back || !backButton.show.isAvailable()) return
  backButton.show()
  const off = backButton.onClick(back)
  return () => {
    off()
    backButton.hide()
  }
}
export function confirmClosing() {
  if (!mounted || !closingBehavior.enableConfirmation.isAvailable()) return
  closingBehavior.enableConfirmation()
  return () => closingBehavior.disableConfirmation()
}
export function nativeButton() {
  return mounted && mainButton.setParams.isAvailable()
}
export function bindMain(text: string, run: () => void, disabled: boolean) {
  if (!nativeButton()) return
  mainButton.setParams({
    text,
    isVisible: true,
    isEnabled: !disabled,
    bgColor: '#8134ed',
    textColor: '#ffffff',
  })
  const off = mainButton.onClick(run)
  return () => {
    off()
    mainButton.setParams({ isVisible: false })
  }
}

export function telegramLanguage() {
  return mounted ? initData.user()?.language_code : undefined
}
