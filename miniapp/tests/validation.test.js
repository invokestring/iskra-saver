import { setLanguage } from '../lib/i18n.ts'
import assert from 'node:assert/strict'
import { test } from 'node:test'

import {
  CARD_TARGET_LIMIT,
  messageLimit,
  parseChatRef,
  validateCardTarget,
  validateLinkButton,
  validateResponder,
} from '../lib/validation.ts'

const TARGET = { chatRef: '@iskra_demo_cards_bot', command: '/card', interval: '3ч' }

await setLanguage('ru')
test('accepts link buttons with allowed schemes', () => {
  for (const url of ['https://t.me/test_channel', 'http://example.com', 'tg://resolve?domain=test_channel']) {
    const result = validateLinkButton({ text: ' Канал ', url, style: 'primary' })
    assert.deepEqual(result, { ok: true, value: { text: 'Канал', url, style: 'primary' } })
  }
})

test('rejects unsafe or malformed link buttons', () => {
  for (const url of [
    'javascript:alert(1)',
    'data:text/html,x',
    'ftp://host',
    't.me/x',
    'https://',
    'https://a b',
  ]) {
    assert.equal(validateLinkButton({ text: 'x', url, style: 'plain' }).ok, false, url)
  }
  assert.equal(validateLinkButton({ text: '  ', url: 'https://t.me/x', style: 'plain' }).ok, false)
})

test('falls back to the plain style for unknown styles', () => {
  const result = validateLinkButton({ text: 'x', url: 'https://t.me/x', style: 'rainbow' })
  assert.equal(result.value.style, 'plain')
})

test('limits responder text by attachment', () => {
  assert.equal(messageLimit(null), 4096)
  assert.equal(messageLimit('photo'), 1024)
  assert.equal(validateResponder({ text: 'я'.repeat(1025), media: 'photo', buttons: [] }).ok, false)
  assert.equal(validateResponder({ text: 'я'.repeat(1025), media: null, buttons: [] }).ok, true)
  assert.equal(validateResponder({ text: 'я'.repeat(4097), media: null, buttons: [] }).ok, false)
})

test('requires responder text or an attachment', () => {
  assert.equal(validateResponder({ text: '   ', media: null, buttons: [] }).ok, false)
  assert.equal(validateResponder({ text: '', media: 'gif', buttons: [] }).ok, true)
})

test('normalizes chat references', () => {
  assert.equal(parseChatRef(' iskra_demo_cards_bot '), '@iskra_demo_cards_bot')
  assert.equal(parseChatRef('@Iskra_Demo_Cards'), '@Iskra_Demo_Cards')
  assert.equal(parseChatRef('-1001234567890'), '-1001234567890')
  for (const value of ['', '@ab', '1bot', 'has space', '@тест_бот', '12']) {
    assert.equal(parseChatRef(value), null, value)
  }
})

test('validates a new card target', () => {
  assert.deepEqual(validateCardTarget(TARGET, []), {
    ok: true,
    value: { chatRef: '@iskra_demo_cards_bot', command: '/card', intervalSeconds: 10_800 },
  })
  assert.equal(validateCardTarget({ ...TARGET, chatRef: '???' }, []).ok, false)
  assert.equal(validateCardTarget({ ...TARGET, command: '  ' }, []).ok, false)
  assert.equal(validateCardTarget({ ...TARGET, interval: 'скоро' }, []).ok, false)
})

test('rejects duplicate card targets regardless of username case', () => {
  const existing = [{ chatRef: '@Iskra_Demo_Cards_Bot', command: '/card' }]
  assert.equal(validateCardTarget(TARGET, existing).ok, false)
  assert.equal(validateCardTarget({ ...TARGET, command: '/getcard' }, existing).ok, true)
})

test('enforces the card target limit', () => {
  const existing = Array.from({ length: CARD_TARGET_LIMIT }, (_, index) => ({
    chatRef: `@bot_${index}x`,
    command: '/card',
  }))
  assert.equal(validateCardTarget(TARGET, existing).ok, false)
})

test('rejects intervals shorter than a minute and oversized commands', () => {
  assert.equal(validateCardTarget({ ...TARGET, interval: '15s' }, []).ok, false)
  assert.equal(validateCardTarget({ ...TARGET, command: 'X'.repeat(65) }, []).ok, false)
})
