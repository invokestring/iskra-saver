import assert from 'node:assert/strict'
import { test } from 'node:test'

import { diffWords } from '../lib/diff.ts'

function rebuild(segments, skippedKind) {
  return segments
    .filter((segment) => segment.kind !== skippedKind)
    .map((segment) => segment.text)
    .join('')
}

test('marks a replaced word', () => {
  assert.deepEqual(diffWords('буду в шесть у метро', 'буду в семь у метро, опаздываю'), [
    { kind: 'same', text: 'буду в ' },
    { kind: 'removed', text: 'шесть' },
    { kind: 'added', text: 'семь' },
    { kind: 'same', text: ' у метро' },
    { kind: 'added', text: ', опаздываю' },
  ])
})

test('joins neighbouring replacements into one', () => {
  const segments = diffWords('Цена за пару 7 500', 'Цена за пару 8 900')
  assert.deepEqual(segments, [
    { kind: 'same', text: 'Цена за пару ' },
    { kind: 'removed', text: '7 500' },
    { kind: 'added', text: '8 900' },
  ])
})

test('returns one unchanged segment for equal texts', () => {
  assert.deepEqual(diffWords('привет', 'привет'), [{ kind: 'same', text: 'привет' }])
})

test('handles empty sides', () => {
  assert.deepEqual(diffWords('', 'новое'), [{ kind: 'added', text: 'новое' }])
  assert.deepEqual(diffWords('старое', ''), [{ kind: 'removed', text: 'старое' }])
  assert.deepEqual(diffWords('', ''), [])
})

test('both versions can be rebuilt from the segments', () => {
  const pairs = [
    ['Купи хлеб и молоко', 'Купи хлеб, молоко и сметану'],
    ['созвон в 11', 'созвон в 12, в 11 у меня встреча'],
    ['a b c d', 'd c b a'],
    ['один  два\nтри', 'один два три!'],
  ]
  for (const [before, after] of pairs) {
    const segments = diffWords(before, after)
    assert.equal(rebuild(segments, 'added'), before)
    assert.equal(rebuild(segments, 'removed'), after)
  }
})

test('falls back to a whole replacement for huge texts', () => {
  const before = Array.from({ length: 700 }, (_, index) => `слово${index}`).join(' ')
  const segments = diffWords(before, 'коротко')
  assert.deepEqual(segments, [
    { kind: 'removed', text: before },
    { kind: 'added', text: 'коротко' },
  ])
})
