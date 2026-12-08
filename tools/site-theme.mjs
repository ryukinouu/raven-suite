// Copies the hub's theme (src/theme.css) to the website, which uses the same file.
//   npm run site:theme
// `npm test` fails while the two differ.
import { copyFileSync } from 'node:fs'

copyFileSync(new URL('../src/theme.css', import.meta.url), new URL('../website/theme.css', import.meta.url))
console.log('website/theme.css is the hub\'s theme.')
