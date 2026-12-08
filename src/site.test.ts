// The website (website/) and the hub are one product: these keep them saying the same things.

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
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

test('the website calls an app "coming soon" exactly when the catalog does', () => {
  for (const app of catalog.apps) {
    const card = page.lastIndexOf('<article', page.indexOf(`<h3>${app.name}</h3>`))
    const opening = page.slice(card, page.indexOf('>', card))
    assert.equal(opening.includes('soon'), app.status === 'coming-soon', app.name)
  }
})
