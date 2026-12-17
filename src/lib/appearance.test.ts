import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { DEFAULT_LOOK, FONTS, FREE_THEMES, THEMES, canChoose, font, fontOpen, look, theme, themeOpen } from './appearance.ts'
import { noPro } from './fixtures.ts'
import type { ProView } from './types.ts'

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8')
const themesCss = read('../themes.css')
const fontsCss = read('../fonts.css')
const ownCss = read('../theme.css')
const core = read('../../src-tauri/src/settings.rs')

const active: ProView = { ...noPro, status: 'active' }

/** The custom properties a rule sets, by name. */
function properties(rule: string): Map<string, string> {
  const found = new Map<string, string>()
  for (const [, name, value] of rule.matchAll(/(--[a-z0-9-]+):\s*([^;]+);/g)) found.set(name, value.trim())
  return found
}

/** The rule `selector { … }` of a stylesheet. */
function rule(css: string, selector: string): string {
  const start = css.indexOf(`${selector} {`)
  assert.notEqual(start, -1, `${selector} has a rule`)
  return css.slice(start, css.indexOf('\n}', start))
}

const themeRule = (id: string) => rule(themesCss, `[data-theme='${id}']`)

/** A list of the core's, `pub const NAME: [&str; n] = ["a", "b"];`. */
function coreList(name: string): string[] {
  const list = core.match(new RegExp(`pub const ${name}: \\[&str; \\d+\\] = \\[([^\\]]+)\\]`))
  assert.ok(list, `settings.rs has ${name}`)
  return [...list[1].matchAll(/"([^"]+)"/g)].map((m) => m[1])
}

// ---- contrast (WCAG 2) ------------------------------------------------------------------------

function luminance(hex: string): number {
  const full = hex.length === 4 ? [...hex.slice(1)].map((c) => c + c).join('') : hex.slice(1)
  assert.match(full, /^[0-9a-f]{6}$/i, `${hex} is a colour`)
  const [r, g, b] = [0, 2, 4].map((at) => {
    const part = parseInt(full.slice(at, at + 2), 16) / 255
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function contrast(a: string, b: string): number {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (light + 0.05) / (dark + 0.05)
}

// ---- the lists ----------------------------------------------------------------------------------

test('the window and the core know the same themes and fonts', () => {
  assert.deepEqual(THEMES.map((t) => t.id), coreList('THEMES'))
  assert.deepEqual(FONTS.map((f) => f.id), coreList('FONTS'))
  assert.deepEqual(FREE_THEMES, coreList('FREE_THEMES'))
})

test("the themes are the reader's nine, and everyone starts with Dark and the system's font", () => {
  assert.deepEqual(
    THEMES.map((t) => t.name),
    ['Dark', 'Light', 'Pink', 'Sepia', 'Forest', 'Dusk', 'Night', 'High contrast', 'Monochrome'],
  )
  assert.deepEqual(
    FONTS.map((f) => f.name),
    ['Default', 'Serif', 'Sans', 'Classic', 'Slab', 'Rounded', 'Dyslexic'],
  )
  assert.deepEqual(DEFAULT_LOOK, { theme: THEMES[0].id, font: FONTS[0].id })
  assert.deepEqual(DEFAULT_LOOK, { theme: 'dark', font: 'default' })
})

test('a theme or font the window does not know is the first', () => {
  assert.equal(theme('pink').name, 'Pink')
  assert.equal(theme('neon').id, 'dark')
  assert.equal(font('slab').name, 'Slab')
  assert.equal(font('comic').id, 'default')
})

// ---- Pro ----------------------------------------------------------------------------------------

test('Dark, Light and High contrast are everyone\'s', () => {
  assert.deepEqual(FREE_THEMES, ['dark', 'light', 'contrast'])
  for (const { id, free } of THEMES) {
    assert.equal(themeOpen(id, noPro), free, id)
    assert.equal(themeOpen(id, active), true, id)
    assert.equal(look({ theme: id, font: 'default' }, noPro).theme, free ? id : 'dark', id)
  }
  // The fonts come with Pro, all but the system's own.
  for (const { id } of FONTS) {
    assert.equal(fontOpen(id, noPro), id === 'default', id)
    assert.equal(fontOpen(id, active), true, id)
  }
  // A free theme is worn without Pro, and Pro's font with it is not.
  assert.deepEqual(look({ theme: 'contrast', font: 'slab' }, noPro), { theme: 'contrast', font: 'default' })
  assert.deepEqual(look({ theme: 'light', font: 'slab' }, active), { theme: 'light', font: 'slab' })
})

test('the rest of the look is worn while Pro is on, and kept for when it is again', () => {
  const chosen = { theme: 'pink', font: 'rounded' }
  assert.equal(canChoose(active), true)
  assert.deepEqual(look(chosen, active), chosen)
  for (const status of ['none', 'expired', 'other-device', 'clock', 'unreadable'] as const) {
    const pro: ProView = { ...active, status }
    assert.equal(canChoose(pro), false, status)
    assert.deepEqual(look(chosen, pro), DEFAULT_LOOK, status)
  }
  // The choice is not changed by wearing the default.
  assert.deepEqual(chosen, { theme: 'pink', font: 'rounded' })
  assert.deepEqual(look({ theme: 'neon', font: 'comic' }, active), DEFAULT_LOOK)
})

// ---- themes.css ---------------------------------------------------------------------------------

test('every theme gives every colour of the look', () => {
  const dark = [...properties(themeRule('dark')).keys()]
  assert.ok(dark.length >= 25, 'the dark theme names the colours')
  for (const { id } of THEMES) {
    const given = properties(themeRule(id))
    for (const name of dark) assert.ok(given.has(name), `${id} gives ${name}`)
  }
  // And no theme has a rule that the list does not have.
  const ruled = [...themesCss.matchAll(/^\[data-theme='([a-z]+)'\] \{/gm)].map((m) => m[1])
  assert.deepEqual(ruled, THEMES.map((t) => t.id))
})

test("the Dark theme is Raven Suite's own look", () => {
  const own = properties(rule(ownCss, ':root'))
  const dark = properties(themeRule('dark'))
  for (const [name, value] of dark) assert.equal(value, own.get(name), name)
  assert.match(themeRule('dark'), /color-scheme: dark;/)
  assert.match(rule(ownCss, ':root'), /color-scheme: dark;/)
})

test('a theme says whether it is paper or ink the way the list does', () => {
  for (const { id, tone } of THEMES) {
    assert.match(themeRule(id), new RegExp(`color-scheme: ${tone};`), id)
    // What is laid over a surface: ink on paper, light on ink.
    const [r, g, b] = properties(themeRule(id)).get('--tint')!.split(' ').map(Number)
    const bright = (r + g + b) / 3 > 127
    assert.equal(bright, tone === 'dark', `${id}'s tint`)
  }
})

test('text can be read in every theme', () => {
  for (const { id } of THEMES) {
    const c = properties(themeRule(id))
    const on = (text: string, surface: string) => contrast(c.get(text)!, c.get(surface)!)
    for (const surface of ['--ink-0', '--ink-1', '--ink-2', '--ink-3']) {
      assert.ok(on('--text', surface) >= 7, `${id}: text on ${surface} is ${on('--text', surface).toFixed(2)}`)
      assert.ok(on('--text-2', surface) >= 4.5, `${id}: text-2 on ${surface} is ${on('--text-2', surface).toFixed(2)}`)
      assert.ok(on('--text-3', surface) >= 4.5, `${id}: text-3 on ${surface} is ${on('--text-3', surface).toFixed(2)}`)
    }
    // Words in the brand's colour (links, what is chosen) and on a button filled with it.
    assert.ok(on('--violet-light', '--ink-2') >= 4.5, `${id}: violet-light is ${on('--violet-light', '--ink-2').toFixed(2)}`)
    for (const fill of ['--sheen-1', '--sheen-2', '--sheen-3', '--violet']) {
      assert.ok(on('--on-fill', fill) >= 4.5, `${id}: on-fill on ${fill} is ${on('--on-fill', fill).toFixed(2)}`)
    }
  }
})

// ---- fonts.css ----------------------------------------------------------------------------------

test("the Default font is the system's, as in Raven Suite's own look", () => {
  const own = properties(rule(ownCss, ':root'))
  const standard = properties(rule(fontsCss, "[data-font='default']"))
  assert.equal(standard.get('--font'), own.get('--font'))
  assert.equal(standard.get('--font-display'), own.get('--font-display'))
})

test('every font has its rule, its files and its licence', () => {
  const families = new Map<string, string[]>()
  for (const [, face] of fontsCss.matchAll(/@font-face \{([^}]+)\}/g)) {
    const family = face.match(/font-family: '([^']+)'/)![1]
    const file = face.match(/url\('\.\/assets\/fonts\/([^']+)'\)/)![1]
    assert.match(face, /font-display: block;/, family)
    families.set(family, [...(families.get(family) ?? []), file])
  }
  for (const { id } of FONTS.slice(1)) {
    const family = properties(rule(fontsCss, `[data-font='${id}']`)).get('--font')!.match(/^'([^']+)'/)
    assert.ok(family, `${id} names a family`)
    assert.ok(families.has(family[1]), `${family[1]} has a file`)
    // A system font stands in for letters the file does not have.
    assert.match(properties(rule(fontsCss, `[data-font='${id}']`)).get('--font')!, /'Segoe UI', system-ui/)
  }
  assert.equal(families.size, FONTS.length - 1, 'no family without a font to choose')

  const folder = new URL('../assets/fonts/', import.meta.url)
  const used = [...families.values()].flat().sort()
  for (const file of used) assert.ok(existsSync(new URL(file, folder)), file)
  assert.deepEqual(readdirSync(folder).filter((f) => f.endsWith('.woff2')).sort(), used, 'no file without a rule')
  // Each of the six families came under the SIL Open Font License, which travels with it.
  const licences = readdirSync(new URL('licenses/', folder))
  assert.equal(licences.length, families.size)
  for (const licence of licences) {
    assert.match(readFileSync(new URL(`licenses/${licence}`, folder), 'utf8'), /SIL OPEN FONT LICENSE Version 1\.1/i, licence)
  }
})
