// Where Raven Suite Pro is bought: the address of its Gumroad page (a product priced
// "$10 or more", with licence keys turned on).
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
