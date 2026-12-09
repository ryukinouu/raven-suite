// What the hub itself can do from the search palette, next to the apps and their actions.

import type { Command } from './search.ts'

export const COMMANDS: Command[] = [
  { id: 'home', label: 'Home', hint: 'All your apps', keywords: ['apps', 'library', 'start'], icon: 'home' },
  {
    id: 'check',
    label: 'Check for updates',
    hint: 'For the apps and for Raven Suite',
    keywords: ['refresh', 'update', 'new version', 'latest'],
    icon: 'refresh',
    verb: 'Check now',
  },
  {
    id: 'pro',
    label: 'Raven Suite Pro',
    hint: 'Support the project and get extras',
    keywords: [
      'support',
      'supporter',
      'donate',
      'upgrade',
      'buy',
      'licence',
      'license',
      'premium',
      'upscaling',
      'frame generation',
      'catalogs',
    ],
    icon: 'sparkle',
  },
  {
    id: 'settings',
    label: 'Settings',
    hint: 'Search keys, start-up and more',
    keywords: [
      'options',
      'preferences',
      'shortcut',
      'hotkey',
      'startup',
      'sign-in',
      'login',
      'tray',
      'notification area',
      'menu bar',
      'start menu',
      'app menu',
    ],
    icon: 'settings',
  },
]
