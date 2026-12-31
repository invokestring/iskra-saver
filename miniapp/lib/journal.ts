import { t, locale } from '@/lib/i18n'
import type { Media, Day, Totals, Entry } from '@/types/model'
import { dayKey, dayTitle, mediaDuration } from './format'

export const ENTRY_KINDS = {
  deleted: 'deleted',
  edited: 'edited',
  media: 'deletedMedia',
} as const

const MEDIA_TYPES = {
  photo: 'photo',
  video: 'videoFile',
  audio: 'audioFile',
  document: 'documentFile',
  voice: 'voiceMessage',
  round: 'videoNote',
  sticker: 'stickerMedia',
  gif: 'gif',
} as const

export function mediaTitle(media: Media) {
  const title = t(MEDIA_TYPES[media.type])
  return media.duration ? `${title}, ${mediaDuration(media.duration)}` : title
}

export function entryTitle(entry: Entry) {
  return entry.chat.name ?? t(ENTRY_KINDS[entry.kind])
}

export function entrySummary(entry: Entry) {
  if (entry.kind === 'edited') {
    return entry.after
  }
  if (entry.kind === 'media') {
    return [mediaTitle(entry.media), entry.media.caption].filter(Boolean).join('. ')
  }
  return entry.text
}

const searchText = new WeakMap<Entry, { language: string; text: string }>()

function searchableText(entry: Entry) {
  const language = locale()
  const cached = searchText.get(entry)
  if (cached?.language === language) return cached.text
  const text = [
    entryTitle(entry),
    entry.chat.username,
    entrySummary(entry),
    entry.kind === 'edited' ? entry.before : '',
  ]
    .filter(Boolean)
    .join('\n')
    .toLowerCase()
  searchText.set(entry, { language, text })
  return text
}

export function filterEntries(entries: Entry[], { kind, query }: { kind: string; query: string }) {
  const needle = query.trim().toLowerCase()
  return entries.filter(
    (entry) =>
      (kind === 'all' || entry.kind === kind) &&
      (needle.length === 0 || searchableText(entry).includes(needle)),
  )
}

export function groupByDay(entries: Entry[], now: number, timeZone?: string) {
  const groups: { key: string; title: string; entries: Entry[] }[] = []
  for (const entry of entries) {
    const key = dayKey(entry.at, timeZone)
    const group = groups.at(-1)
    if (group?.key === key) {
      group.entries.push(entry)
    } else {
      groups.push({ key, title: dayTitle(entry.at, now, timeZone), entries: [entry] })
    }
  }
  return groups
}

export function weekTotals(week: Day[]) {
  return week.reduce(
    (totals, day) => ({
      deleted: totals.deleted + day.deleted,
      edited: totals.edited + day.edited,
      media: totals.media + day.media,
    }),
    { deleted: 0, edited: 0, media: 0 },
  )
}

export function dayTotal(day: Totals) {
  return day.deleted + day.edited + day.media
}

export type DailyCounts = [day: number, edited: number, deleted: number, media: number]

export function journalDays(counts: DailyCounts[], now: number) {
  const msPerDay = 86_400_000
  const today = Math.floor(now / msPerDay)
  const first = counts.reduce((first, [day]) => Math.min(first, day), today - 6)
  const days: Day[] = []
  for (let day = first; day <= today; day++) {
    const date = new Date(day * msPerDay)
    const at = new Date(date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate()).getTime()
    days.push({ at, edited: 0, deleted: 0, media: 0 })
  }
  for (const [day, edited, deleted, media] of counts) {
    const row = days[day - first]
    if (!row) continue
    row.edited += edited
    row.deleted += deleted
    row.media += media
  }
  return { history: days.slice(0, -7), week: days.slice(-7) }
}
