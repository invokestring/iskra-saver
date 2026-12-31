import assert from 'node:assert/strict'
import { test } from 'node:test'

import { buildName, displayName, renderTimerText, stripTimerMarks } from '../lib/timer-name.ts'

test('renders every clock format', () => {
  assert.equal(renderTimerText('square', '17:49'), '[17:49]')
  assert.equal(renderTimerText('round', '17:49'), '(17:49)')
  assert.equal(renderTimerText('plain', '17:49'), '17:49')
  assert.equal(renderTimerText('unknown', '17:49'), '[17:49]')
})

test('strips marks from both ends', () => {
  assert.equal(stripTimerMarks('[12:00] pix (13:45) 14:00'), 'pix')
  assert.equal(stripTimerMarks('plain'), 'plain')
})

test('keeps the last name separate', () => {
  assert.deepEqual(buildName('Lumi', 'Starbyte [11:11]', '[12:00]', 'end'), {
    firstName: 'Lumi',
    lastName: 'Starbyte [12:00]',
  })
  assert.deepEqual(buildName('Lumi', 'Starbyte', '[12:00]', 'middle'), {
    firstName: 'Lumi [12:00]',
    lastName: 'Starbyte',
  })
  assert.deepEqual(buildName('Lumi', 'Starbyte', '[12:00]', 'start'), {
    firstName: '[12:00] Lumi',
    lastName: 'Starbyte',
  })
})

test('places the clock around a single name', () => {
  assert.deepEqual(buildName('pix', null, '[17:49]', 'end'), { firstName: 'pix [17:49]', lastName: null })
  assert.deepEqual(buildName('pix', '', '[17:49]', 'middle'), { firstName: 'pix [17:49]', lastName: null })
  assert.deepEqual(buildName('pix', null, '17:49', 'start'), { firstName: '17:49 pix', lastName: null })
})

test('splits names longer than the Telegram limit', () => {
  const longName = 'а'.repeat(40) + ' ' + 'б'.repeat(40)
  const parts = buildName(longName, null, '[12:00]', 'end')
  assert.ok(Array.from(parts.firstName).length <= 64)
  assert.ok(Array.from(parts.lastName).length <= 64)
  assert.ok(displayName(parts).endsWith('[12:00]'))
})

test('joins parts for display', () => {
  assert.equal(displayName({ firstName: 'Нова [13:38]', lastName: 'Лучик' }), 'Нова [13:38] Лучик')
  assert.equal(displayName({ firstName: 'Нова', lastName: null }), 'Нова')
})

test('twelve hour clocks distinguish midnight and noon', async () => {
  const { renderTimerText, stripTimerMarks } = await import('../lib/timer-name.ts')
  assert.equal(renderTimerText('square12', '00:05'), '[12:05 AM]')
  assert.equal(renderTimerText('plain12', '12:00'), '12:00 PM')
  assert.equal(stripTimerMarks('(03:45 PM) Pix [04:45 AM]'), 'Pix')
})
