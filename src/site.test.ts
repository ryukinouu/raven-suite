// The website (website/) and the hub are one product: these keep them saying the same things.

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { FONTS, THEMES } from './lib/appearance.ts'
import { PRO } from './lib/pro.ts'

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8').replaceAll('\r\n', '\n')
const page = read('../website/index.html')
const catalog = JSON.parse(read('../catalog/apps.json'))

test("the website's theme is the hub's (npm run site:theme)", () => {
  assert.equal(read('../website/theme.css'), read('./theme.css'))
})

test('the website and the hub name the same price for Pro', () => {
  assert.ok(page.includes(`data-price>${PRO.price}<`), `the Pro plan's price is ${PRO.price}`)
})

test('Pro is open in both places or in neither', () => {
  const checkout = /^const CHECKOUT_URL = '(.*)'$/m.exec(read('../website/site.js'))
  assert.ok(checkout, 'site.js sets CHECKOUT_URL')
  assert.equal(checkout[1] !== '', PRO.available)
})

test('the website presents every app and Pro feature of the catalog', () => {
  for (const app of catalog.apps) {
    assert.ok(page.includes(`<h3>${app.name}</h3>`), app.name)
    assert.ok(page.includes(`--accent: ${app.accent}`), `${app.name}'s colour`)
    assert.ok(page.includes(`#i-${app.glyph}`), `${app.name}'s glyph`)
    for (const feature of app.pro) assert.ok(page.includes(`<strong>${feature.label}</strong>`), feature.label)
  }
})

test("the website presents the hub's own Pro feature and names its number of themes and fonts", () => {
  assert.ok(page.includes('<strong>Themes and fonts</strong>'))
  const more = THEMES.filter((t) => !t.free).length
  assert.ok(page.includes(`with ${more} more themes and ${FONTS.length - 1} fonts`))
})

test('the website calls an app "coming soon" exactly when the catalog does', () => {
  for (const app of catalog.apps) {
    const card = page.lastIndexOf('<article', page.indexOf(`<h3>${app.name}</h3>`))
    const opening = page.slice(card, page.indexOf('>', card))
    assert.equal(opening.includes('soon'), app.status === 'coming-soon', app.name)
  }
})

test('only Calibrate and Control are marked as early releases', () => {
  const early = catalog.apps.filter((app: { name: string }) => {
    const card = page.slice(page.lastIndexOf('<article', page.indexOf(`<h3>${app.name}</h3>`)))
    return card.slice(0, card.indexOf('</article>')).includes('early-pill')
  })
  assert.deepEqual(
    early.map((app: { id: string }) => app.id),
    ['control', 'calibrate'],
  )
})

test('each app card names the systems the catalog has a program for', () => {
  const names: Record<string, string> = { windows: 'Windows', macos: 'macOS', linux: 'Linux' }
  for (const app of catalog.apps) {
    const card = page.slice(page.lastIndexOf('<article', page.indexOf(`<h3>${app.name}</h3>`)))
    const line = /<span class="systems" data-systems="([a-z ]+)">· ([^<]+)<\/span>/.exec(card)
    assert.ok(line, `${app.name}'s card names its systems`)
    // Windows is the catalog's `asset`; the others are in `release.assets`, as old hubs ignore.
    const systems = ['windows', ...['macos', 'linux'].filter((os) => app.release.assets?.[os])]
    assert.equal(line[1], systems.join(' '), app.name)
    const words = systems.map((os) => names[os])
    assert.equal(line[2], words.length > 1 ? `${words.slice(0, -1).join(', ')} and ${words.at(-1)}` : words[0], app.name)
  }
})

test('the hub is offered for Windows, macOS and Linux, from the latest release', () => {
  const release = 'https://github.com/ryukinouu/raven-suite/releases/latest/download/'
  for (const file of ['RavenSuite-Setup.exe', 'RavenSuite-macos.dmg', 'RavenSuite-linux-x86_64.AppImage']) {
    assert.ok(page.includes(`href="${release}${file}"`), file)
  }
  const script = read('../website/site.js')
  assert.ok(script.includes(`'${release}'`) && script.includes("'RavenSuite-macos.dmg'"))
  assert.ok(script.includes("'RavenSuite-linux-x86_64.AppImage'"))
  // Tried on a real Mac and Linux PC; the page still asks for reports.
  assert.match(page, /Reports are welcome/)
  assert.match(page, /Open Anyway/)
  // The release's file names are the ones CI gives them.
  const ci = read('../.github/workflows/ci.yml')
  for (const file of ['RavenSuite-Setup.exe', 'RavenSuite-macos.dmg', 'RavenSuite-linux-x86_64.AppImage']) {
    assert.ok(ci.includes(file), `CI publishes ${file}`)
  }
})
