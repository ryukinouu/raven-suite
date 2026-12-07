// Quick launch: finds apps and their actions as you type. "demo" finds Project's demo mode,
// "ao3" finds Read, "project log" finds Project's "Start with a log file".

import type { ActionView, AppView } from './types.ts'

export interface Hit {
  app: AppView
  /** Set when the hit is one of the app's actions rather than the app itself. */
  action?: ActionView
  score: number
}

const normalize = (s: string) =>
  s.toLowerCase().normalize('NFKD').replace(/[̀-ͯ]/g, '')

/** How well one typed word matches a piece of text: whole text, start of a word, or anywhere. */
function wordScore(token: string, text: string, startWeight: number, anyWeight: number): number {
  const t = normalize(text)
  if (t === token) return startWeight + 20
  if (t.split(/[^a-z0-9]+/).some((w) => w.startsWith(token))) return startWeight
  if (t.includes(token)) return anyWeight
  return 0
}

function appScore(token: string, app: AppView): number {
  return Math.max(
    wordScore(token, app.name, 100, 60),
    wordScore(token, app.product, 80, 50),
    ...app.keywords.map((k) => wordScore(token, k, 50, 30)),
    wordScore(token, app.tagline, 15, 8),
  )
}

const sum = (xs: number[]) => xs.reduce((a, b) => a + b, 0)

export function search(apps: AppView[], query: string): Hit[] {
  const tokens = normalize(query).split(/\s+/).filter(Boolean)
  if (tokens.length === 0) return []
  const hits: Hit[] = []
  for (const app of apps) {
    const appScores = tokens.map((t) => appScore(t, app))
    if (appScores.every((s) => s > 0)) hits.push({ app, score: sum(appScores) })

    for (const action of app.actions) {
      // At least one word must be about the action itself; the others may name the app.
      const labelScores = tokens.map((t) => wordScore(t, action.label, 70, 40))
      if (!labelScores.some((s) => s > 0)) continue
      const scores = tokens.map((_, i) => Math.max(labelScores[i], Math.min(appScores[i], 50)))
      if (scores.every((s) => s > 0)) hits.push({ app, action, score: sum(scores) - 5 })
    }
  }
  // Stable: equal scores keep catalog order.
  return hits.sort((a, b) => b.score - a.score)
}
