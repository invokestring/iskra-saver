import { t, type MessageKey } from '@/lib/i18n'

const MOSCOW = 'Europe/Moscow'

function zone(id: string, name: MessageKey) {
  return {
    id,
    get city() {
      return t(name)
    },
  }
}

export const ZONES = [
  zone('Europe/Kaliningrad', 'kaliningrad'),
  zone(MOSCOW, 'moscow'),
  zone('Europe/Minsk', 'minsk'),
  zone('Europe/Kyiv', 'kyiv'),
  zone('Europe/Samara', 'samara'),
  zone('Asia/Tbilisi', 'tbilisi'),
  zone('Asia/Yerevan', 'yerevan'),
  zone('Asia/Baku', 'baku'),
  zone('Asia/Yekaterinburg', 'yekaterinburg'),
  zone('Asia/Tashkent', 'tashkent'),
  zone('Asia/Almaty', 'almaty'),
  zone('Asia/Omsk', 'omsk'),
  zone('Asia/Novosibirsk', 'novosibirsk'),
  zone('Asia/Krasnoyarsk', 'krasnoyarsk'),
  zone('Asia/Irkutsk', 'irkutsk'),
  zone('Asia/Yakutsk', 'yakutsk'),
  zone('Asia/Vladivostok', 'vladivostok'),
  zone('Asia/Magadan', 'magadan'),
  zone('Asia/Kamchatka', 'petropavlovskKamchatsky'),
  zone('Europe/Berlin', 'berlin'),
  zone('Europe/London', 'london'),
  zone('Asia/Dubai', 'dubai'),
  zone('Asia/Bangkok', 'bangkok'),
  zone('America/New_York', 'newYork'),
]

function minutesFromUtc(zoneId: string, at: number) {
  const parts = new Intl.DateTimeFormat('en-US', {
    timeZone: zoneId,
    timeZoneName: 'longOffset',
  }).formatToParts(at)
  const offset = parts.find((part) => part.type === 'timeZoneName')?.value ?? ''
  const match = /GMT([+-])(\d{2}):(\d{2})/.exec(offset)
  if (!match) {
    return 0
  }
  const [, sign, hours, minutes] = match
  return (sign === '-' ? -1 : 1) * (Number(hours) * 60 + Number(minutes))
}

export function moscowOffsetLabel(zoneId: string, at: number) {
  const difference = (minutesFromUtc(zoneId, at) - minutesFromUtc(MOSCOW, at)) / 60
  if (difference === 0) {
    return t('msk')
  }
  const amount = String(Math.abs(difference)).replace('.', ',')
  return t(difference > 0 ? 'mskPlus' : 'mskMinus', { offset: amount })
}

export function findZone(zoneId: string) {
  return ZONES.find((zone) => zone.id === zoneId) ?? null
}

export function searchZones(query: string) {
  const needle = query.trim().toLowerCase()
  if (needle.length === 0) {
    return ZONES
  }
  return ZONES.filter(
    (zone) => zone.city.toLowerCase().includes(needle) || zone.id.toLowerCase().includes(needle),
  )
}
