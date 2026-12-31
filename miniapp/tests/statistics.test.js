import assert from 'node:assert/strict'
import { test } from 'node:test'
import { buildSeed } from './support/seed.ts'
import { statistics } from '../lib/statistics.ts'
import { dayTotal } from '../lib/journal.ts'

test('chart buckets, type breakdown and archive totals reconcile', () => {
  const { week, history, services } = buildSeed({ now: Date.now() })
  for (const period of ['week', 'month', 'allTime']) {
    const { bars, total, totals } = statistics(history, week, period, null)
    assert.equal(total, dayTotal(totals))
    assert.equal(
      total,
      bars.reduce((sum, bar) => sum + bar.count, 0),
    )
    assert.equal(
      total,
      period === 'week'
        ? 1284
        : period === 'month'
          ? [...history, ...week].slice(-30).reduce((sum, d) => sum + dayTotal(d), 0)
          : services.savedTotal,
    )
  }
  assert.equal(statistics(history, week, 'week', 0).total, 138)
  assert.equal(statistics(history, week, 'week', 6).trend, (141 - 248) / 248)
  assert.equal(statistics([], week, 'week', 0).trend, null)
})
