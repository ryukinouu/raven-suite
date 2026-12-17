// Apps in the shape the core sends, for the tests. Mirrors catalog/apps.json.

import type { AppView, ProView } from './types.ts'

export function appView(over: Partial<AppView> & Pick<AppView, 'id' | 'name'>): AppView {
  return {
    product: over.name,
    tagline: '',
    keywords: [],
    status: 'available',
    accent: '#38bdf8',
    glyph: null,
    repoUrl: `https://github.com/me/${over.id}`,
    actions: [],
    pro: [],
    proBuild: false,
    uses: [],
    usesLabels: [],
    installState: 'not-installed',
    installed: null,
    latest: null,
    releaseError: null,
    releaseStale: false,
    updateAvailable: false,
    running: false,
    busy: false,
    needsHub: null,
    notYetOn: null,
    ...over,
  }
}

export const project = appView({
  id: 'project',
  name: 'Project',
  product: 'PSP-Projector',
  tagline: "Your PSP's screen and sound in a window on your PC, over the USB cable.",
  keywords: ['projector', 'stream', 'screen', 'capture', 'record', 'discord', 'share', 'usb'],
  actions: [
    { id: 'demo', label: 'Start with a test picture (demo mode)', kind: 'start', needsNotRunning: true },
    { id: 'log', label: 'Start with a log file', kind: 'start', needsNotRunning: true },
    { id: 'screenshots', label: 'Open screenshots folder', kind: 'open', needsNotRunning: false },
  ],
})

export const read = appView({
  id: 'read',
  name: 'Read',
  product: 'PSP-Journal',
  tagline: 'Read ebooks, manga, manhwa, manhua, webtoons and AO3 fanfiction offline on your PSP.',
  keywords: ['journal', 'ao3', 'archive of our own', 'fanfic', 'stories', 'reader', 'books', 'manga'],
  actions: [{ id: 'data', label: 'Open settings folder', kind: 'open', needsNotRunning: false }],
})

export const connect = appView({
  id: 'connect',
  name: 'Connect',
  product: 'PSP-Connect',
  status: 'coming-soon',
  keywords: ['multiplayer', 'online', 'adhoc', 'friends'],
})

export const all = [project, read, connect]

/** A PC where Pro was never switched on. */
export const noPro: ProView = {
  status: 'none',
  features: [],
  issued: null,
  expires: null,
  hasKey: false,
  keyHint: null,
  renewError: null,
}
