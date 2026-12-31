import type { Day } from '@/types/model'
import { dayTotal, weekTotals } from './journal'

export type Period = 'week' | 'month' | 'allTime'
export function statistics(history: Day[], week: Day[], period: Period, day: number | null) {
  const archive = [...history, ...week]
  const selected = day !== null && week[day]
  const days = selected
    ? [selected]
    : period === 'week'
      ? week
      : period === 'month'
        ? archive.slice(-30)
        : archive
  const totals = weekTotals(days)
  const total = dayTotal(totals)
  const previous = archive.slice(-week.length * 2, -week.length)
  const before = selected ? archive[history.length + Number(day) - 1] : null
  const compareWeek = !selected && period === 'week'
  const baseline = compareWeek
    ? previous.length === week.length
      ? dayTotal(weekTotals(previous))
      : 0
    : before
      ? dayTotal(before)
      : 0
  const trend = baseline ? (total - baseline) / baseline : null
  const group = period === 'week' ? 1 : Math.max(1, Math.ceil(days.length / 6))
  const chartDays = period === 'week' ? week : days
  const bars = Array.from({ length: Math.ceil(chartDays.length / group) }, (_, i) => {
    const slice = chartDays.slice(i * group, (i + 1) * group)
    return { start: slice[0].at, end: slice[slice.length - 1].at, count: dayTotal(weekTotals(slice)) }
  })
  return { total, totals, trend, bars, mean: Math.round(total / (days.length || 1)) }
}
