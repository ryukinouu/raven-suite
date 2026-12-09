// How Raven Suite Pro stands on this PC, in words for the Pro page and the apps' pages.

import { formatDate } from './format.ts'
import { settingsPlace } from './platform.ts'
import type { Platform, ProView } from './types.ts'

/** Whether a Pro feature (an id from an app's `pro` list) is unlocked on this PC now. */
export const unlocked = (pro: ProView, featureId: string): boolean =>
  pro.status === 'active' && pro.features.includes(featureId)

/**
 * Whether this PC's user is a supporter: Pro is on, or a licence key is stored (it was bought,
 * and only needs a check or a repair here). A supporter is thanked, never asked to pay again.
 */
export const supporter = (pro: ProView): boolean => pro.status === 'active' || pro.hasKey

/** The sidebar card's line under "Raven Suite Pro". */
export const proLine = (pro: ProView): string =>
  pro.status === 'active'
    ? 'Active on this PC. Thank you!'
    : pro.hasKey
      ? 'Needs a look on this PC.'
      : 'Support the project and get extras.'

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
export function proSummary(pro: ProView, locale?: string, platform: Platform = 'windows'): ProSummary {
  const needsKey = 'Enter your licence key below to switch it on here.'
  switch (pro.status) {
    // Pro is bought once and is the supporter's for good. What runs out after 30 days is only
    // the proof on this PC, which Raven Suite gets again from the licence service by itself:
    // a date is shown only when that has stopped working, as the day to put it right by.
    case 'active':
      return {
        tone: 'active',
        title: 'Pro is yours on this PC',
        detail: !pro.hasKey
          ? `Your licence key is not stored on this PC, so Raven Suite cannot check it. Enter it below to keep Pro switched on after ${day(pro.expires, locale)}.`
          : pro.renewError
            ? `Raven Suite could not check your licence key just now. Pro stays on meanwhile; if no check goes through by ${day(pro.expires, locale)}, it pauses until one does.`
            : `Pro was a single payment and stays switched on: there is nothing to renew. Raven Suite checks your licence key now and then by itself while this PC is online, last on ${day(pro.issued, locale)}.`,
        retry: pro.hasKey ? 'Check now' : null,
      }
    case 'expired':
      return {
        tone: 'warn',
        title: 'Pro is paused on this PC',
        detail: pro.hasKey
          ? `Raven Suite checks your licence key now and then while this PC is online, and could not for 30 days: the last check was on ${day(pro.issued, locale)}. Connect this PC to the internet and check now, and Pro is back at once.`
          : `Pro pauses when your licence key has not been checked for 30 days, and the key is not stored on this PC. Enter it below to switch Pro back on.`,
        retry: pro.hasKey ? 'Check now' : null,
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
        detail: `Your licence key was last checked on ${day(pro.issued, locale)}, which is later than today by this PC's clock. Set the date and time in ${settingsPlace(platform)}, and Pro works again.`,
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
