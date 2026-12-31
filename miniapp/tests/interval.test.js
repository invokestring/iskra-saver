import assert from 'node:assert/strict'
import { test } from 'node:test'

import { parseInterval } from '../lib/interval.ts'

test('reads bare numbers as minutes', () => {
  assert.equal(parseInterval('180'), 10_800)
  assert.equal(parseInterval(' 5 '), 300)
})

test('reads Russian and English units', () => {
  assert.equal(parseInterval('3ч'), 10_800)
  assert.equal(parseInterval('1ч 30м'), 5400)
  assert.equal(parseInterval('2 часа 15 минут'), 8100)
  assert.equal(parseInterval('1.5h'), 5400)
  assert.equal(parseInterval('1,5 ч'), 5400)
  assert.equal(parseInterval('90 сек'), 90)
  assert.equal(parseInterval('2д'), 172_800)
})

test('rejects empty, zero and meaningless values', () => {
  for (const value of ['', '   ', '0', 'скоро', '5 попугаев', '0ч']) {
    assert.equal(parseInterval(value), null, `"${value}" must be rejected`)
  }
})

test('caps absurdly long intervals', () => {
  const tenYears = 3650 * 86_400
  assert.equal(parseInterval('999999999'), tenYears)
  assert.equal(parseInterval('99999 дней'), tenYears)
  assert.equal(parseInterval('9999999999'), null)
})

test('reads Polish units including diacritics', () => {
  assert.equal(parseInterval('1 dzień 2 godziny 15 minut'), 94500)
  assert.equal(parseInterval('1 godzinę 30 min'), 5400)
})
