import { t, type MessageKey } from '@/lib/i18n'
import type { Modules, Overview, Target, ToggleKey } from '@/types/model'

export const MODULES = [
  { key: 'responder', title: 'autoReply' },
  { key: 'timer', title: 'nameClock' },
  { key: 'onliner', title: 'alwaysOnline' },
  { key: 'cards', title: 'cards' },
  { key: 'stickers', title: 'stickerCleanup' },
] as const satisfies readonly { key: keyof Modules; title: MessageKey }[]

export function moduleTitle(key: string) {
  const item = MODULES.find((item) => item.key === key)
  return item ? t(item.title) : key
}

export const RIGHTS = [
  { key: 'reply', title: 'replyToMessages', purpose: 'autoReply' },
  { key: 'delete_sent', title: 'deleteOutgoingMessages', purpose: 'stickerCleanup' },
  { key: 'delete_received', title: 'deleteIncomingMessages', purpose: 'stickerCleanup' },
  { key: 'edit_name', title: 'changeYourName', purpose: 'nameClock' },
] as const

const requiredRight = {
  responder: ['reply', 'replyPermission'],
  timer: ['edit_name', 'namePermission'],
  stickers: ['delete_received', 'deletePermission'],
} as const

export function enableBlocker(key: ToggleKey, { account, connection, modules }: Overview) {
  if (key === 'onliner') {
    return account.authorized ? null : { code: 'needs_account', message: t('signInFirst') }
  }
  if (key === 'responder' && !modules.responder.configured) {
    return { code: 'needs_setup', message: t('replyRequired') }
  }
  if (key === 'timer' && !modules.timer.configured) {
    return { code: 'needs_setup', message: t('clockSetupRequired') }
  }
  if (!connection.connected) return { code: 'needs_connection', message: t('connectionRequired') }
  const [right, hint] = requiredRight[key]
  return connection.rights.includes(right) ? null : { code: 'needs_right', message: t(hint) }
}

export function isModuleActive(key: keyof Modules, modules: Modules) {
  return key === 'cards' ? modules.cards.targets.some((target) => target.enabled) : modules[key].enabled
}

export function activeModuleCount(modules: Modules) {
  return MODULES.filter((module) => isModuleActive(module.key, modules)).length
}

export function nextCardAttempt(targets: Target[]) {
  let first: number | null = null
  for (const { enabled, nextAttemptAt } of targets) {
    if (enabled && nextAttemptAt && (first === null || nextAttemptAt < first)) first = nextAttemptAt
  }
  return first
}
