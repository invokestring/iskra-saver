import type { EventBody, Chat, Viewer } from '@/types/model'
import { RIGHTS } from '../../lib/modules'

const MINUTE = 60_000
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR

const CHATS = {
  lumi: { name: 'Луми Искринка', username: 'iskra_demo_lumi' },
  pix: { name: 'Пикс', username: 'iskra_demo_pix' },
  lead: { name: 'Рэй Туман', username: 'iskra_demo_ray' },
  home: { name: 'Лунный кот', username: null },
  seller: { name: 'Лавка комет', username: 'iskra_demo_shop' },
  ivi: { name: 'Иви Звездопад', username: 'iskra_demo_ivi' },
}

function journalEntries(now: number) {
  const entries: (EventBody & { chat: Chat; ago: number })[] = [
    {
      kind: 'edited',
      chat: CHATS.pix,
      ago: 9 * MINUTE,
      before: 'буду в шесть у метро',
      after: 'буду в семь у метро, опаздываю',
    },
    { kind: 'deleted', chat: CHATS.lumi, ago: 34 * MINUTE, text: 'забей, я уже сама разобралась' },
    { kind: 'media', chat: CHATS.lumi, ago: 36 * MINUTE, media: { type: 'voice', duration: 14 } },
    {
      kind: 'edited',
      chat: CHATS.seller,
      ago: 2 * HOUR,
      before: 'Цена за пару 7 500, доставка бесплатно',
      after: 'Цена за пару 8 900, доставка за ваш счёт',
    },
    {
      kind: 'deleted',
      chat: CHATS.lead,
      ago: 5 * HOUR,
      text: 'релиз переносим на пятницу, никому пока не говори',
    },
    {
      kind: 'media',
      chat: CHATS.pix,
      ago: 7 * HOUR,
      media: { type: 'photo', caption: 'только никому не показывай' },
    },
    {
      kind: 'edited',
      chat: CHATS.home,
      ago: DAY + 2 * HOUR,
      before: 'Купи хлеб и молоко',
      after: 'Купи хлеб, молоко и сметану',
    },
    {
      kind: 'deleted',
      chat: CHATS.seller,
      ago: DAY + 3 * HOUR,
      text: 'Гарантию даём год, чек пришлю вечером',
    },
    { kind: 'media', chat: CHATS.ivi, ago: DAY + 6 * HOUR, media: { type: 'round', duration: 8 } },
    {
      kind: 'edited',
      chat: CHATS.lead,
      ago: DAY + 9 * HOUR,
      before: 'созвон в 11',
      after: 'созвон в 12, в 11 у меня встреча',
    },
    { kind: 'deleted', chat: CHATS.ivi, ago: 2 * DAY + 4 * HOUR, text: 'ты завтра точно придёшь?' },
    { kind: 'media', chat: CHATS.lumi, ago: 2 * DAY + 5 * HOUR, media: { type: 'sticker' } },
  ]
  return entries.map(({ ago, ...entry }, index) => ({ id: index + 1, at: now - ago, ...entry }))
}

function calendarDay(now: number, ago: number) {
  const day = new Date(now)
  day.setDate(day.getDate() - ago)
  return day.getTime()
}

function archiveHistory(now: number) {
  const weekly = [3074, 3918, 4542, 4120, 1404]
  const weights = [14, 17, 12, 15, 18, 13, 11]
  return weekly.flatMap((sum, index) => {
    let rest = sum
    return weights.map((weight, i) => {
      const count = i === 6 ? rest : Math.round((sum * weight) / 100)
      rest -= count
      const media = Math.round(count * 0.04)
      const deleted = Math.round(count * (0.18 + i * 0.012))
      return { at: calendarDay(now, 41 - index * 7 - i), edited: count - deleted - media, deleted, media }
    })
  })
}

function weekActivity(now: number) {
  const days = [
    { deleted: 31, edited: 104, media: 3 },
    { deleted: 52, edited: 147, media: 6 },
    { deleted: 27, edited: 96, media: 1 },
    { deleted: 64, edited: 171, media: 5 },
    { deleted: 45, edited: 139, media: 4 },
    { deleted: 58, edited: 188, media: 2 },
    { deleted: 35, edited: 102, media: 4 },
  ]
  return days.map((day, index) => ({ at: calendarDay(now, days.length - 1 - index), ...day }))
}

function emptyWeek(now: number) {
  return weekActivity(now).map(({ at }) => ({ at, deleted: 0, edited: 0, media: 0 }))
}

function connectedSeed(now: number) {
  return {
    viewer: {
      id: '42',
      firstName: 'Нова',
      lastName: 'Лучик',
      username: 'iskra_demo_nova',
      photoUrl: '/brand/avatar-light.png',
      premium: true,
      isAdmin: true,
    },
    connection: {
      connected: true,
      since: now - 41 * DAY,
      rights: RIGHTS.map((right) => right.key),
      botUsername: 'test_bot',
    },
    account: { authorized: true, username: 'iskra_demo_nova', phoneMasked: null },
    modules: {
      responder: {
        enabled: true,
        configured: true,
        text: 'Привет! Сейчас не в сети, отвечу, как только доберусь до телефона.',
        media: null,
        buttons: [{ text: 'Мой канал', url: 'https://t.me/test_channel', style: 'primary' }],
      },
      timer: { enabled: true, configured: true, zoneId: 'Europe/Moscow', format: 'square', position: 'end' },
      onliner: { enabled: true, since: now - (6 * DAY + 4 * HOUR) },
      cards: {
        targets: [
          {
            id: 1,
            chatRef: '@iskra_demo_cards_bot',
            title: 'Карты созвездий',
            command: '/card',
            intervalSeconds: 3 * 3600,
            enabled: true,
            nextAttemptAt: now + HOUR + 12 * MINUTE + 44_000,
            lastResult: 'Вы нашли карточку «Полночный рейд». Следующая попытка через 3 ч.',
          },
          {
            id: 2,
            chatRef: '@iskra_demo_moon_bot',
            title: 'Лунные карты',
            command: 'комару',
            intervalSeconds: 4 * 3600,
            enabled: true,
            nextAttemptAt: now + 2 * HOUR + 40 * MINUTE,
            lastResult: 'Подождите 2ч 40м',
          },
          {
            id: 3,
            chatRef: '@iskra_demo_orbit_bot',
            title: null,
            command: 'доду',
            intervalSeconds: 90 * 60,
            enabled: false,
            nextAttemptAt: null,
            lastResult: null,
          },
        ],
      },
      stickers: { enabled: false, skipOwn: true, removed: 1204 },
    },
    services: { savedTotal: 18342 },
    history: archiveHistory(now),
    week: weekActivity(now),
    journal: journalEntries(now),
    saveJournal: false,
    journalUnreadable: false,
    admin: null,
  }
}

function freshSeed(now: number) {
  const seed = connectedSeed(now)
  return {
    ...seed,
    viewer: { ...seed.viewer, premium: false, isAdmin: false },
    connection: { connected: false, since: null, rights: [], botUsername: seed.connection.botUsername },
    account: { authorized: false, username: null, phoneMasked: null },
    modules: {
      responder: { enabled: false, configured: false, text: '', media: null, buttons: [] },
      timer: { enabled: false, configured: false, zoneId: null, format: 'square', position: 'end' },
      onliner: { enabled: false, since: null },
      cards: { targets: [] },
      stickers: { enabled: false, skipOwn: true, removed: 0 },
    },
    services: { savedTotal: 0 },
    history: [],
    week: emptyWeek(now),
    journal: [],
    admin: null,
  }
}

const SCENARIOS: Record<string, typeof connectedSeed | typeof freshSeed> = {
  connected: connectedSeed,
  fresh: freshSeed,
}

function definedFields(fields: Partial<Viewer> | null | undefined) {
  return Object.fromEntries(
    Object.entries(fields ?? {}).filter(([, value]) => value !== undefined && value !== null),
  )
}

export function buildSeed({
  now,
  scenario,
  viewer,
}: {
  now: number
  scenario?: string
  viewer?: Partial<Viewer> | null
}) {
  const build = scenario === 'fresh' ? SCENARIOS.fresh : SCENARIOS.connected
  const seed = build(now)
  return {
    ...seed,
    viewer: {
      ...seed.viewer,
      ...(viewer?.firstName !== undefined
        ? { lastName: null, username: null, photoUrl: null, premium: false }
        : {}),
      ...definedFields(viewer),
    },
  }
}
