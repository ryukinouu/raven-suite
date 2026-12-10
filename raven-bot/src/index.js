// The Cloudflare Worker: requests go to service.js (tickets, GitHub's release notices, the health
// check), and the Cron Trigger in wrangler.toml runs the Community role's sweep (sweep.js) every
// minute.
//
// This file exports the Worker and nothing else: the Workers runtime takes every export of a
// Worker's main file for something it can call, and refuses to start on one that is not.

import { handle } from './service.js'
import { sweep } from './sweep.js'

export default {
  fetch(request, env) {
    return handle(request, env)
  },
  scheduled(controller, env, ctx) {
    ctx.waitUntil(sweep(env))
  },
}
