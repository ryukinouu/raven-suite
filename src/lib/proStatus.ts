// How Raven Suite Pro stands on this PC, in words for the Pro page and the apps' pages.

import { formatDate } from './format.ts'
import type { ProView } from './types.ts'

/** Whether a Pro feature (an id from an app's `pro` list) is unlocked on this PC now. */
export const unlocked = (pro: ProView, featureId: string): boolean =>
  pro.status === 'active' && pro.features.includes(featureId)

/** The end of a licence key: enough to tell which key is meant without showing it. */
export const keyEnding = (key: string): string => key.trim().slice(-4)

const day = (seconds: number | null, locale?: string): string =>
  seconds === null ? 'an unknown date' : formatDate(new Date(seconds * 1000).toISOString(), locale)

export interface ProSummary {
  /** `none`: nothing to say, Pro was never switched on here. */
  tone: 'active' | 'warn' | 'none'
  title: string
  detail: string
  /** What the button that asks the licence service again is called. Null when it cannot be
   *  asked, because no licence key is stored on this PC. */
  retry: string | null
}

/** The Pro page's account of where things stand, and what would put them right. */
export function proSummary(pro: ProView, locale?: string): ProSummary {
  const needsKey = 'Enter your licence key below to switch it on here.'
  switch (pro.status) {
    case 'active':
      return {
        tone: 'active',
        title: 'Pro is active on this PC',
        detail:
          pro.renewError || !pro.hasKey
            ? `It works until ${day(pro.expires, locale)}.`
            : `It works until ${day(pro.expires, locale)}, with or without a connection. Raven Suite renews it by itself whenever this PC is online, so that date keeps moving on. Last renewed ${day(pro.issued, locale)}.`,
        retry: pro.hasKey ? 'Renew now' : null,
      }
    case 'expired':
      return {
        tone: 'warn',
        title: 'Pro has run out on this PC',
        detail: pro.hasKey
          ? `It was last renewed on ${day(pro.issued, locale)} and lasted until ${day(pro.expires, locale)}. Connect this PC to the internet and renew it.`
          : `It lasted until ${day(pro.expires, locale)}. ${needsKey}`,
        retry: pro.hasKey ? 'Renew now' : null,
      }
    case 'other-device':
      return {
        tone: 'warn',
        title: 'Pro here was switched on for another PC',
        detail: pro.hasKey
          ? 'Pro is tied to the PC it is switched on for, and these files came from another one. Raven Suite switches it on for this PC the next time it reaches the licence service.'
          : `Pro is tied to the PC it is switched on for, and these files came from another one. ${needsKey}`,
        retry: pro.hasKey ? 'Switch on for this PC' : null,
      }
    case 'clock':
      return {
        tone: 'warn',
        title: "This PC's date looks wrong",
        detail: `Pro was last renewed on ${day(pro.issued, locale)}, which is later than today by this PC's clock. Set the date and time in Windows, and Pro works again.`,
        retry: pro.hasKey ? 'Try again' : null,
      }
    case 'unreadable':
      return {
        tone: 'warn',
        title: "Pro's file on this PC is damaged",
        detail: pro.hasKey
          ? 'Raven Suite replaces it the next time it reaches the licence service.'
          : needsKey,
        retry: pro.hasKey ? 'Repair now' : null,
      }
    default:
      return pro.hasKey
        ? {
            tone: 'warn',
            title: 'Pro is not switched on yet',
            detail: 'Your licence key is stored here. Raven Suite switches Pro on the next time it reaches the licence service.',
            retry: 'Try now',
          }
        : { tone: 'none', title: '', detail: '', retry: null }
  }
}
