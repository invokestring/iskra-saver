import { setLanguage } from '../lib/i18n.ts'
import assert from 'node:assert/strict'
import { test } from 'node:test'

import {
  activeModuleCount,
  enableBlocker,
  isModuleActive,
  MODULES,
  moduleTitle,
  nextCardAttempt,
  RIGHTS,
} from '../lib/modules.ts'
import { buildSeed } from './support/seed.ts'
import { findZone, moscowOffsetLabel, searchZones, ZONES } from '../lib/zones.ts'
import { NOW } from './support/app.js'

const connected = buildSeed({ now: NOW, scenario: 'connected', viewer: null })
const fresh = buildSeed({ now: NOW, scenario: 'fresh', viewer: null })

await setLanguage('ru')
test('nothing blocks modules on a fully set up account', () => {
  for (const key of ['responder', 'timer', 'onliner', 'stickers']) {
    assert.equal(enableBlocker(key, connected), null, key)
  }
})

test('a fresh account is told what to do first', () => {
  assert.equal(enableBlocker('responder', fresh).code, 'needs_setup')
  assert.equal(enableBlocker('timer', fresh).code, 'needs_setup')
  assert.equal(enableBlocker('onliner', fresh).code, 'needs_account')
  assert.equal(enableBlocker('stickers', fresh).code, 'needs_connection')
})

test('a missing right blocks only the module that needs it', () => {
  const rights = connected.connection.rights.filter((right) => right !== 'edit_name')
  const snapshot = { ...connected, connection: { ...connected.connection, rights } }
  assert.equal(enableBlocker('timer', snapshot).code, 'needs_right')
  assert.equal(enableBlocker('stickers', snapshot), null)
})

test('counts active modules, cards by enabled targets', () => {
  assert.equal(activeModuleCount(connected.modules), 4)
  assert.equal(activeModuleCount(fresh.modules), 0)
  assert.equal(isModuleActive('cards', connected.modules), true)
  assert.equal(isModuleActive('cards', fresh.modules), false)
})

test('finds the nearest card attempt among enabled targets', () => {
  const { targets } = connected.modules.cards
  assert.equal(nextCardAttempt(targets), Math.min(targets[0].nextAttemptAt, targets[1].nextAttemptAt))
  assert.equal(nextCardAttempt([]), null)
  assert.equal(nextCardAttempt(targets.filter((target) => !target.enabled)), null)
})

test('each permission points to an existing module', () => {
  const purposes = new Set(MODULES.map((module) => module.title))
  assert.ok(RIGHTS.every((right) => purposes.has(right.purpose)))
})

test('switching languages updates module and city labels without a reload', async () => {
  const city = findZone('Europe/Moscow')
  assert.equal(city.city, 'Москва')
  assert.equal(moduleTitle('timer'), 'Тайм-статус')
  try {
    await setLanguage('en')
    assert.equal(city.city, 'Moscow')
    assert.equal(moduleTitle('timer'), 'Name clock')
  } finally {
    await setLanguage('ru')
  }
})

test('labels zones relative to Moscow', () => {
  assert.equal(moscowOffsetLabel('Europe/Moscow', NOW), 'МСК')
  assert.equal(moscowOffsetLabel('Asia/Vladivostok', NOW), 'МСК+7')
  assert.equal(moscowOffsetLabel('Europe/Kaliningrad', NOW), 'МСК−1')
  assert.equal(moscowOffsetLabel('Europe/London', NOW), 'МСК−3')
})

test('every listed zone is known to the runtime', () => {
  for (const zone of ZONES) {
    assert.doesNotThrow(() => moscowOffsetLabel(zone.id, NOW), zone.id)
  }
  assert.equal(new Set(ZONES.map((zone) => zone.id)).size, ZONES.length)
})

test('searches zones by city and identifier', () => {
  assert.deepEqual(
    searchZones('влад').map((zone) => zone.id),
    ['Asia/Vladivostok'],
  )
  assert.deepEqual(
    searchZones('berlin').map((zone) => zone.city),
    ['Берлин'],
  )
  assert.equal(searchZones('  ').length, ZONES.length)
  assert.equal(searchZones('атлантида').length, 0)
  assert.equal(findZone('Mars/Olympus'), null)
})
