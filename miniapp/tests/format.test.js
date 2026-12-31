import { setLanguage } from '../lib/i18n.ts'
import assert from 'node:assert/strict'
import { test } from 'node:test'

import {
  clockTime,
  countdown,
  counted,
  dayTitle,
  describeInterval,
  elapsed,
  formatCount,
  hueOf,
  initials,
  mediaDuration,
  plural,
} from '../lib/format.ts'

const MOSCOW = 'Europe/Moscow'
const NOON = Date.UTC(2026, 11, 14, 9, 0, 0)
const HOUR = 3_600_000
const DAY = 24 * HOUR
const BOT_FORMS = ['бот', 'бота', 'ботов']

await setLanguage('ru')
test('picks Russian plural forms', () => {
  const forms = [1, 2, 5, 11, 12, 21, 22, 25, 101, 111].map((count) => plural(count, BOT_FORMS))
  assert.deepEqual(forms, ['бот', 'бота', 'ботов', 'ботов', 'ботов', 'бот', 'бота', 'ботов', 'бот', 'ботов'])
})

test('groups thousands in counts', () => {
  assert.equal(formatCount(1284).replace(/\s/g, ' '), '1 284')
  assert.equal(counted(3, BOT_FORMS), '3 бота')
})

test('formats the clock in the requested zone', () => {
  assert.equal(clockTime(NOON, MOSCOW), '12:00')
  assert.equal(clockTime(NOON, 'Asia/Vladivostok'), '19:00')
})

test('names today, yesterday and older days', () => {
  assert.equal(dayTitle(NOON - HOUR, NOON, MOSCOW), 'Сегодня')
  assert.equal(dayTitle(NOON - DAY, NOON, MOSCOW), 'Вчера')
  assert.equal(dayTitle(NOON - 5 * DAY, NOON, MOSCOW), '9 декабря')
})

test('counts down to an attempt and stops at zero', () => {
  assert.equal(countdown(NOON + HOUR + 12 * 60_000 + 44_000, NOON), '01:12:44')
  assert.equal(countdown(NOON + 500, NOON), '00:00:01')
  assert.equal(countdown(NOON, NOON), 'сейчас')
  assert.equal(countdown(NOON - 1000, NOON), 'сейчас')
})

test('describes elapsed time without empty parts', () => {
  assert.equal(elapsed(NOON - (6 * DAY + 4 * HOUR), NOON), '6 дн 4 ч')
  assert.equal(elapsed(NOON - 12 * DAY, NOON), '12 дн')
  assert.equal(elapsed(NOON - (2 * HOUR + 5 * 60_000), NOON), '2 ч 5 мин')
  assert.equal(elapsed(NOON - 3 * HOUR, NOON), '3 ч')
  assert.equal(elapsed(NOON - 7 * 60_000, NOON), '7 мин')
  assert.equal(elapsed(NOON - 20_000, NOON), 'меньше минуты')
  assert.equal(elapsed(NOON + 5000, NOON), 'меньше минуты')
})

test('describes fallback intervals', () => {
  assert.equal(describeInterval(3 * 3600), '3 ч')
  assert.equal(describeInterval(5400), '1 ч 30 мин')
  assert.equal(describeInterval(45 * 60), '45 мин')
})

test('formats media duration', () => {
  assert.equal(mediaDuration(14), '0:14')
  assert.equal(mediaDuration(125), '2:05')
})

test('builds initials from up to two words', () => {
  assert.equal(initials('Луми Искринка'), 'ЛИ')
  assert.equal(initials('пикс'), 'П')
  assert.equal(initials('Лавка комет Орбита'), 'ЛК')
  assert.equal(initials('   '), '?')
})

test('derives a stable hue', () => {
  assert.equal(hueOf('Пикс'), hueOf('Пикс'))
  assert.ok(hueOf('Луми') >= 0 && hueOf('Луми') < 360)
})
