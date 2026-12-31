import { choice, t } from '@/lib/i18n'
import type { LinkButton, Responder, TargetDraft, Target } from '@/types/model'
import { parseInterval } from './interval'

export const CARD_TARGET_LIMIT = 20
export const CAPTION_LIMIT = 1024
export const MESSAGE_LIMIT = 4096

export const BUTTON_STYLES = [
  choice('plain', 'default'),
  choice('primary', 'blue'),
  choice('success', 'green'),
  choice('danger', 'red'),
]

const ALLOWED_URL = /^(https?:\/\/|tg:\/\/)\S+$/i
const USERNAME = /^@?([a-z][a-z0-9_]{3,31})$/i
const CHAT_ID = /^-?[0-9]{5,16}$/

function accepted<T>(value: T) {
  return { ok: true as const, value }
}

function rejected(error: string) {
  return { ok: false as const, error }
}

export function validateLinkButton(draft: LinkButton) {
  const text = draft.text.trim()
  const url = draft.url.trim()
  if (!text) {
    return rejected(t('enterButtonText'))
  }
  if (!ALLOWED_URL.test(url)) {
    return rejected(t('invalidLink'))
  }
  const style = BUTTON_STYLES.some((candidate) => candidate.key === draft.style) ? draft.style : 'plain'
  return accepted({ text, url, style })
}

export function messageLimit(media: Responder['media']) {
  return media ? CAPTION_LIMIT : MESSAGE_LIMIT
}

export function validateResponder(draft: Responder) {
  const text = draft.text.trim()
  if (!text && !draft.media) {
    return rejected(t('emptyReply'))
  }
  if (Array.from(text).length > messageLimit(draft.media)) {
    return rejected(
      draft.media
        ? t('captionTooLong', { limit: CAPTION_LIMIT })
        : t('messageTooLong', { limit: MESSAGE_LIMIT }),
    )
  }
  return accepted({ text, media: draft.media, buttons: draft.buttons })
}

export function parseChatRef(rawValue: string) {
  const value = rawValue.trim()
  const username = USERNAME.exec(value)
  if (username) {
    return `@${username[1]}`
  }
  return CHAT_ID.test(value) ? value : null
}

function isDuplicateTarget(existing: Target[], chatRef: string, command: string) {
  const chat = chatRef.toLowerCase()
  return existing.some((target) => target.chatRef.toLowerCase() === chat && target.command === command)
}

export function validateCardTarget(draft: TargetDraft, existing: Target[]) {
  if (existing.length >= CARD_TARGET_LIMIT) {
    return rejected(t('cardTargetLimit', { limit: CARD_TARGET_LIMIT }))
  }
  const chatRef = parseChatRef(draft.chatRef)
  if (!chatRef) {
    return rejected(t('invalidChat'))
  }
  const command = draft.command.trim()
  if (!command || Array.from(command).length > 64) {
    return rejected(t('invalidCommand'))
  }
  const intervalSeconds = parseInterval(draft.interval)
  if (intervalSeconds === null || intervalSeconds < 60) {
    return rejected(t('invalidInterval'))
  }
  if (isDuplicateTarget(existing, chatRef, command)) {
    return rejected(t('duplicateTarget'))
  }
  return accepted({ chatRef, command, intervalSeconds })
}
