const MAX_SECONDS = 3650 * 86400
const MAX_MINUTES_DIGITS = 9
const DURATION = /([0-9]{1,9}(?:[.,][0-9]{1,3})?)\s*([а-яa-zńę]+)/g
const UNIT_SECONDS = new Map<string, number>()
for (const [seconds, units] of [
  [86400, 'дней дня день дн д dni dzień days day d'],
  [3600, 'часов часа час ч godzin godziny godzinę godzina godz hours hour hrs hr h'],
  [60, 'минут минуты минуту минута мин м minut minuty minutę minuta minutes minute mins min m'],
  [1, 'секунд секунды секунду секунда сек с sekund sekundy sekundę sekunda sek seconds second secs sec s'],
] as const) {
  for (const unit of units.split(' ')) UNIT_SECONDS.set(unit, seconds)
}

function sumUnits(text: string) {
  let total = 0
  for (const [, amount, unit] of text.matchAll(DURATION)) {
    total += Number(amount.replace(',', '.')) * (UNIT_SECONDS.get(unit) ?? 0)
  }
  return Math.min(Math.round(total), MAX_SECONDS)
}

export function parseInterval(rawValue: string) {
  const value = rawValue.trim().toLowerCase().replaceAll('ё', 'е')
  if (value.length === 0) {
    return null
  }
  if (/^[0-9]+$/.test(value)) {
    const minutes = value.length <= MAX_MINUTES_DIGITS ? Number(value) : 0
    return minutes > 0 ? Math.min(minutes * 60, MAX_SECONDS) : null
  }
  const total = sumUnits(value)
  return total > 0 ? total : null
}
