import { test } from 'node:test'
import assert from 'node:assert/strict'
import { keyName, record, shortcutLabel, type KeyPress } from './shortcut.ts'

const press = (code: string, mods: Partial<KeyPress> = {}): KeyPress => ({
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  code,
  ...mods,
})

test('records combinations in the order Ctrl, Alt, Shift, Win', () => {
  assert.deepEqual(record(press('Space', { ctrlKey: true, altKey: true })), {
    kind: 'shortcut',
    shortcut: 'Ctrl+Alt+Space',
  })
  assert.deepEqual(record(press('KeyR', { metaKey: true, shiftKey: true })), {
    kind: 'shortcut',
    shortcut: 'Shift+Super+R',
  })
  assert.deepEqual(record(press('F5', { altKey: true })), { kind: 'shortcut', shortcut: 'Alt+F5' })
})

test('waits while only modifiers are held', () => {
  for (const code of ['ControlLeft', 'AltRight', 'ShiftLeft', 'MetaLeft']) {
    assert.deepEqual(record(press(code, { ctrlKey: true })), { kind: 'waiting' })
  }
})

test('refuses keys without Ctrl, Alt or Win, and keys Windows cannot use', () => {
  assert.equal(record(press('KeyK')).kind, 'refused')
  assert.equal(record(press('KeyK', { shiftKey: true })).kind, 'refused')
  assert.equal(record(press('CapsLock', { ctrlKey: true })).kind, 'refused')
  assert.equal(record(press('Escape', { ctrlKey: true })).kind, 'refused')
})

test('names keys the way the core reads them', () => {
  assert.equal(keyName('KeyA'), 'A')
  assert.equal(keyName('Digit7'), '7')
  assert.equal(keyName('Numpad7'), 'Numpad7')
  assert.equal(keyName('F12'), 'F12')
  assert.equal(keyName('F25'), null)
  assert.equal(keyName('Backquote'), 'Backquote')
  assert.equal(keyName('IntlBackslash'), null)
})

test('shows the Windows key as Win', () => {
  assert.equal(shortcutLabel('Ctrl+Alt+Space'), 'Ctrl+Alt+Space')
  assert.equal(shortcutLabel('Shift+Super+R'), 'Shift+Win+R')
})

test('names the keys as macOS and Linux do', () => {
  assert.equal(shortcutLabel('Alt+Shift+Super+R', 'macos'), 'Option+Shift+Cmd+R')
  assert.equal(shortcutLabel('Ctrl+Alt+Space', 'macos'), 'Ctrl+Option+Space')
  assert.equal(shortcutLabel('Shift+Super+R', 'linux'), 'Shift+Super+R')
  // Command is the Meta key, recorded as Super, as the core's parser has it.
  assert.deepEqual(record(press('KeyR', { metaKey: true }), 'macos'), { kind: 'shortcut', shortcut: 'Super+R' })
  const refused = (platform: 'windows' | 'macos' | 'linux') => {
    const result = record(press('KeyK'), platform)
    return result.kind === 'refused' ? result.reason : ''
  }
  assert.match(refused('windows'), /Windows key/)
  assert.match(refused('macos'), /Control, Option or Command/)
  assert.match(refused('linux'), /Super key/)
})
