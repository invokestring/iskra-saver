import { setLanguage } from '../lib/i18n.ts'
import assert from 'node:assert/strict'
import { test } from 'node:test'

import {
  dayTotal,
  journalDays,
  entrySummary,
  filterEntries,
  groupByDay,
  mediaTitle,
  weekTotals,
} from '../lib/journal.ts'
import { buildSeed } from './support/seed.ts'
import { NOW } from './support/app.js'

const MOSCOW = 'Europe/Moscow'
const { journal, week } = buildSeed({ now: NOW, scenario: 'connected', viewer: null })

await setLanguage('ru')
test('filters by kind', () => {
  const edited = filterEntries(journal, { kind: 'edited', query: '' })
  assert.ok(edited.length > 0)
  assert.ok(edited.every((entry) => entry.kind === 'edited'))
  assert.equal(filterEntries(journal, { kind: 'all', query: '' }).length, journal.length)
})

test('searches chat names, usernames and both message versions', () => {
  const byName = filterEntries(journal, { kind: 'all', query: '  луми ' })
  assert.ok(byName.length > 0 && byName.every((entry) => entry.chat.name.includes('Луми')))
  assert.equal(filterEntries(journal, { kind: 'all', query: 'iskra_demo_ray' }).length, 2)
  assert.equal(filterEntries(journal, { kind: 'all', query: 'в шесть' }).length, 1)
  assert.equal(filterEntries(journal, { kind: 'all', query: 'сметану' }).length, 1)
  assert.equal(filterEntries(journal, { kind: 'deleted', query: 'сметану' }).length, 0)
})

test('search reflects translated summaries after changing the language', async () => {
  const entries = [{ kind: 'media', media: { type: 'sticker' }, chat: { name: 'A' } }]
  const filter = { kind: 'all', query: 'стикер' }
  assert.equal(filterEntries(entries, filter).length, 1)
  await setLanguage('en')
  try {
    assert.equal(filterEntries(entries, filter).length, 0)
    assert.equal(filterEntries(entries, { ...filter, query: 'sticker' }).length, 1)
  } finally {
    await setLanguage('ru')
  }
})

test('groups entries by day with readable titles', () => {
  const groups = groupByDay(journal, NOW, MOSCOW)
  assert.deepEqual(
    groups.map((group) => group.title),
    ['Сегодня', 'Вчера', '12 декабря'],
  )
  assert.equal(
    groups.reduce((total, group) => total + group.entries.length, 0),
    journal.length,
  )
})

test('summarizes every kind of entry', () => {
  const summaries = Object.fromEntries(journal.map((entry) => [entry.kind, entrySummary(entry)]))
  assert.equal(typeof summaries.deleted, 'string')
  assert.equal(typeof summaries.edited, 'string')
  assert.ok(journal.every((entry) => entrySummary(entry).length > 0))
})

test('describes media', () => {
  assert.equal(mediaTitle({ type: 'voice', duration: 14 }), 'Голосовое, 0:14')
  assert.equal(mediaTitle({ type: 'sticker' }), 'Стикер')
})

test('sums the week', () => {
  const totals = weekTotals(week)
  assert.deepEqual(totals, { deleted: 312, edited: 947, media: 25 })
  assert.equal(dayTotal(totals), 1284)
})

test('journal totals use calendar days and include empty days', () => {
  const today = Date.UTC(2026, 1, 1, 1)
  const day = Math.floor(today / 86_400_000)
  const { history, week } = journalDays(
    [
      [day, 0, 0, 1],
      [day - 9, 190, 0, 0],
      [day - 9, 20, 0, 5],
    ],
    today,
  )
  assert.equal(week.length, 7)
  assert.deepEqual(weekTotals(week), { media: 1, deleted: 0, edited: 0 })
  assert.equal(history.length, 3)
  assert.equal(history[0].edited, 210)
  assert.equal(history[0].media, 5)
  assert.equal(journalDays([], today).week.length, 7)
})
