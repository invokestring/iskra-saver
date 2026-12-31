import en from './messages/en.json'

const catalogs = {
  en: async () => en,
  ru: async () => (await import('./messages/ru.json', { with: { type: 'json' } })).default,
  pl: async () => (await import('./messages/pl.json', { with: { type: 'json' } })).default,
}
let messages = en
let changeId = 0
type Locale = keyof typeof catalogs
export type MessageKey = keyof typeof en
type PluralKey = 'recordCount'
const listeners = new Set<() => void>()
let language: Locale = 'en'
let plurals: Intl.PluralRules | undefined
let numbers: Intl.NumberFormat | undefined

export function t(key: MessageKey, values?: Record<string, string | number>) {
  const text = messages[key]
  return values
    ? text.replace(/{{(\w+)}}/g, (match: string, name: string) => String(values[name] ?? match))
    : text
}

export function choice(key: string, label: MessageKey) {
  return {
    key,
    get label() {
      return t(label)
    },
  }
}

export function locale() {
  return language
}

export function preference(key: string) {
  try {
    return localStorage.getItem('iskra.' + key)
  } catch {
    return null
  }
}

export function remember(key: string, value: string) {
  try {
    localStorage.setItem('iskra.' + key, value)
  } catch {
    return
  }
}

export async function setLanguage(code?: string) {
  const id = ++changeId
  const short = code?.toLowerCase().split(/[-_]/)[0]
  const next = short === 'ru' || short === 'pl' ? short : 'en'
  if (next !== language) {
    const catalog = await catalogs[next]()
    if (id !== changeId) return
    messages = catalog
    language = next
    plurals = undefined
    numbers = undefined
    listeners.forEach((listener) => listener())
  }
  if (typeof document !== 'undefined') {
    document.documentElement.lang = language
    document.title = t('iskraSaver')
    document.querySelector('meta[name="description"]')?.setAttribute('content', t('appDescription'))
  }
}

export function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

export function quantity(key: PluralKey, count: number) {
  plurals ??= new Intl.PluralRules(language)
  numbers ??= new Intl.NumberFormat(language)
  const form = plurals.select(count)
  const suffix = form === 'one' || form === 'few' || form === 'many' ? form : 'other'
  return t(`${key}_${suffix}`, { count: numbers.format(count) })
}
