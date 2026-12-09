// The Cloudflare Worker: every request goes to the licence service (service.js).
//
// This file exports the Worker and nothing else: the Workers runtime takes every export of a
// Worker's main file for something it can call, and refuses to start on one that is not.

import { handle } from './service.js'

export default {
  fetch(request, env) {
    return handle(request, env)
  },
}
