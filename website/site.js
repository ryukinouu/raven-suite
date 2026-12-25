// Where Raven Suite Pro is bought: the address of its Gumroad page (a product priced
// "pay what you want", with licence keys turned on).
//
// While this is empty the page says Pro is coming soon. Put the address here, and the Pro
// button becomes "Become a supporter" and opens it. Turn Pro on in the hub at the same time
// (src/lib/pro.ts, `available`).
const CHECKOUT_URL = 'https://mahirhassan.gumroad.com/l/zfcruu'

if (CHECKOUT_URL) {
  for (const button of document.querySelectorAll('[data-checkout]')) {
    button.href = CHECKOUT_URL
    button.textContent = 'Become a supporter'
    button.removeAttribute('aria-disabled')
  }
  for (const note of document.querySelectorAll('[data-checkout-note]')) note.remove()
}

// The hero's download button offers the visitor's own system; without this script it offers
// Windows, and the downloads section near the end lists all three.
const RELEASE = 'https://github.com/ryukinouu/raven-suite/releases/latest/download/'
const SYSTEMS = {
  macos: {
    file: 'RavenSuite-macos.dmg',
    label: 'Download for macOS',
    fine: 'Free. macOS 10.15 or later, on Apple silicon and Intel. New, and not signed by Apple yet: see ',
  },
  linux: {
    file: 'RavenSuite-linux-x86_64.AppImage',
    label: 'Download for Linux',
    fine: 'Free. An AppImage for 64-bit PCs, on X11 and Wayland. New: see ',
  },
}

function visitorSystem() {
  const platform = (navigator.userAgentData?.platform || navigator.platform || '').toLowerCase()
  const agent = navigator.userAgent.toLowerCase()
  if (/android|iphone|ipad|cros/.test(agent)) return null
  if (platform.startsWith('mac')) return 'macos'
  if (platform.includes('linux')) return 'linux'
  return null
}

const system = SYSTEMS[visitorSystem()]
if (system) {
  for (const button of document.querySelectorAll('[data-download]')) {
    button.href = RELEASE + system.file
    button.querySelector('span').textContent = system.label
  }
  for (const fine of document.querySelectorAll('[data-download-fine]')) {
    const more = document.createElement('a')
    more.href = '#download'
    more.textContent = 'all downloads'
    fine.replaceChildren(system.fine, more, '.')
  }
}
