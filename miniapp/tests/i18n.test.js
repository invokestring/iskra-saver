import assert from 'node:assert/strict'
import { test } from 'node:test'
import { locale, setLanguage, t, quantity } from '../lib/i18n.ts'
import en from '../lib/messages/en.json' with { type: 'json' }
import pl from '../lib/messages/pl.json' with { type: 'json' }
import ru from '../lib/messages/ru.json' with { type: 'json' }

test('catalogs match including interpolation variables', () => {
  const keys = (d) => Object.keys(d).sort()
  assert.deepEqual(keys(en), keys(ru))
  assert.deepEqual(keys(en), keys(pl))
  const fields = (value) => value.match(/{{\w+}}/g)?.sort()
  for (const key of keys(en)) {
    assert.ok(en[key] && ru[key] && pl[key], key)
    assert.deepEqual(fields(en[key]), fields(pl[key]), key)
    assert.deepEqual(fields(en[key]), fields(ru[key]), key)
  }
})

test('localized quantities and Telegram language tags', async () => {
  await setLanguage('ru-RU')
  assert.equal(t('journal'), 'Журнал')
  assert.equal(quantity('recordCount', 22), '22 записи')
  assert.equal(quantity('recordCount', 11), '11 записей')
  await setLanguage('fr')
  assert.equal(locale(), 'en')
  assert.equal(quantity('recordCount', 21), '21 records')
  assert.equal(quantity('recordCount', 1), '1 record')
})
test('ICU plural categories for Polish and Russian', async () => {
  await setLanguage('pl_PL')
  assert.deepEqual(
    [1, 2, 12, 21, 22, 1.5].map((n) => quantity('recordCount', n)),
    ['1 wpis', '2 wpisy', '12 wpisów', '21 wpisów', '22 wpisy', '1,5 wpisu'],
  )
  await setLanguage('ru')
  assert.equal(quantity('recordCount', 21), '21 запись')
})
