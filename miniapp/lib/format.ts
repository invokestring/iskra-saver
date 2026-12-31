import { t, locale } from '@/lib/i18n'

const SECOND = 1000
const MINUTE = 60 * SECOND
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR

export function formatCount(value: number) {
  return value.toLocaleString(locale())
}

export function plural(count: number, [one, few, many]: string[]) {
  const category = new Intl.PluralRules(locale()).select(count)
  return category === 'one' ? one : category === 'few' ? few : many
}

export function counted(count: number, forms: string[]) {
  return `${formatCount(count)} ${plural(count, forms)}`
}

const formats = new Map<string, Intl.DateTimeFormat>()
function formatter(options: Intl.DateTimeFormatOptions, timeZone?: string, language: string = locale()) {
  const key = language + ':' + timeZone + ':' + JSON.stringify(options)
  const cached = formats.get(key)
  if (cached) return cached
  const format = new Intl.DateTimeFormat(language, { ...options, timeZone })
  if (formats.size >= 64) formats.clear()
  formats.set(key, format)
  return format
}

export function clockTime(timestamp: number, timeZone?: string): string {
  if (timeZone?.startsWith('offset:')) return clockTime(timestamp + Number(timeZone.slice(7)) * 60000, 'UTC')
  return formatter({ hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }, timeZone).format(timestamp)
}

export function dayKey(timestamp: number, timeZone?: string) {
  return formatter({}, timeZone, 'en-CA').format(timestamp)
}

export function longDate(timestamp: number, timeZone?: string) {
  return formatter({ day: 'numeric', month: 'long' }, timeZone).format(timestamp)
}

export function weekdayShort(timestamp: number, timeZone?: string) {
  return formatter({ weekday: 'short' }, timeZone).format(timestamp)
}

export function weekdayLong(timestamp: number, timeZone?: string) {
  return formatter({ weekday: 'long' }, timeZone).format(timestamp)
}

export function dayTitle(timestamp: number, now: number, timeZone?: string) {
  const key = dayKey(timestamp, timeZone)
  if (key === dayKey(now, timeZone)) {
    return t('today')
  }
  if (key === dayKey(now - DAY, timeZone)) {
    return t('yesterday')
  }
  return longDate(timestamp, timeZone)
}

function twoDigits(value: number) {
  return String(value).padStart(2, '0')
}

export function countdown(until: number, now: number) {
  const remaining = until - now
  if (remaining <= 0) {
    return t('now')
  }
  const totalSeconds = Math.ceil(remaining / SECOND)
  const hours = Math.floor(totalSeconds / 3600)
  const minutes = Math.floor((totalSeconds % 3600) / 60)
  return `${twoDigits(hours)}:${twoDigits(minutes)}:${twoDigits(totalSeconds % 60)}`
}

export function elapsed(since: number, now: number) {
  const passed = Math.max(0, now - since)
  const days = Math.floor(passed / DAY)
  const hours = Math.floor((passed % DAY) / HOUR)
  const minutes = Math.floor((passed % HOUR) / MINUTE)
  if (days > 0) {
    return hours > 0 ? t('daysHours', { days, hours }) : t('days', { days })
  }
  if (hours > 0) {
    return minutes > 0 ? t('hoursMinutes', { hours, minutes }) : t('hours', { hours })
  }
  if (minutes > 0) {
    return t('minutes', { minutes })
  }
  return t('lessThanAMinute')
}

export function describeInterval(totalSeconds: number) {
  const hours = Math.floor(totalSeconds / 3600)
  const minutes = Math.floor((totalSeconds % 3600) / 60)
  const parts = []
  if (hours > 0) {
    parts.push(t('hours', { hours }))
  }
  if (minutes > 0 || hours === 0) {
    parts.push(t('minutes', { minutes }))
  }
  return parts.join(' ')
}

export function mediaDuration(totalSeconds: number) {
  return `${Math.floor(totalSeconds / 60)}:${twoDigits(totalSeconds % 60)}`
}

export function initials(name: string) {
  const words = name.trim().split(/\s+/).filter(Boolean)
  const letters = words.slice(0, 2).map((word) => Array.from(word)[0].toUpperCase())
  return letters.join('') || '?'
}

export function hueOf(text: string) {
  let hash = 0
  for (const character of text) {
    hash = (hash * 31 + (character.codePointAt(0) ?? 0)) % 360
  }
  return hash
}
