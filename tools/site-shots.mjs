// Remakes the website's pictures of the hub (website/assets/hub-*.png): screenshots of the
// browser preview with its sample data, at twice the window's size, taken with Microsoft Edge.
//   npm run site:shots
// Run it after changing how the hub looks. EDGE names Edge's program if it is somewhere unusual.
// It also marks the link preview's picture (og:image in website/index.html) with the new
// picture's checksum: Discord and the like keep a picture by its address, so a new address is
// what makes them show the new one.
import { spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createServer } from 'vite'

// The picture's name, and the preview's address for it (see src/lib/demo.ts).
const SHOTS = {
  'hub-home': '?scene=home',
  'hub-app': '?scene=home&open=project',
  'hub-search': '?scene=home&open=search',
}
// The hub window's own size (src-tauri/tauri.conf.json), less its title bar.
const SIZE = '1040,661'
const PORT = 1421

const edge = [
  process.env.EDGE,
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
].find((path) => path && existsSync(path))
if (!edge) {
  console.error('Microsoft Edge was not found. Set EDGE to the path of msedge.exe.')
  process.exit(1)
}

/** Runs a program to its end, for a minute at most. Not spawnSync: the preview's server is in
 *  this process and has to keep answering while Edge loads the page. */
function run(program, args) {
  return new Promise((resolve) => {
    const child = spawn(program, args, { stdio: 'ignore' })
    const timer = setTimeout(() => child.kill(), 60_000)
    child.on('exit', () => {
      clearTimeout(timer)
      resolve()
    })
  })
}

const server = await createServer({ server: { port: PORT, strictPort: true }, logLevel: 'error' })
await server.listen()
// A profile of its own, so an Edge that is already open is left alone.
const profile = mkdtempSync(join(tmpdir(), 'raven-suite-shots-'))
let failed = false
try {
  for (const [name, query] of Object.entries(SHOTS)) {
    const picture = fileURLToPath(new URL(`../website/assets/${name}.png`, import.meta.url))
    rmSync(picture, { force: true })
    await run(edge, [
      '--headless',
      '--hide-scrollbars',
      '--force-device-scale-factor=2',
      `--window-size=${SIZE}`,
      `--user-data-dir=${profile}`,
      // Long enough for the sample data to arrive and the page to finish drawing.
      '--virtual-time-budget=5000',
      `--screenshot=${picture}`,
      `http://localhost:${PORT}/${query}`,
    ])
    if (existsSync(picture)) console.log(`website/assets/${name}.png`)
    else {
      console.error(`Edge did not make ${name}.png.`)
      failed = true
    }
  }
} finally {
  await server.close()
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 })
}

// The link preview's picture: hub-home.png, with ?v= its checksum's start.
const home = fileURLToPath(new URL('../website/assets/hub-home.png', import.meta.url))
if (existsSync(home)) {
  const page = fileURLToPath(new URL('../website/index.html', import.meta.url))
  const v = createHash('sha256').update(readFileSync(home)).digest('hex').slice(0, 10)
  const html = readFileSync(page, 'utf8')
  const marked = html.replace(/(<meta property="og:image" content="[^"?]*hub-home\.png)(\?v=[0-9a-f]*)?"/, `$1?v=${v}"`)
  if (marked === html && !html.includes(`hub-home.png?v=${v}"`)) {
    console.error('website/index.html has no og:image for hub-home.png to mark.')
    failed = true
  } else if (marked !== html) {
    writeFileSync(page, marked)
    console.log(`website/index.html: og:image marked ?v=${v}`)
  }
}
process.exit(failed ? 1 : 0)
