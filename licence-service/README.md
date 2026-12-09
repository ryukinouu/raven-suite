# Raven Suite's licence service

A Cloudflare Worker that switches Raven Suite Pro on. The hub sends it a licence key and the
PC's device ID; it checks the key with Gumroad, where Pro is bought, and answers with an
entitlement signed with Ed25519, which the hub saves and the apps verify with the public key
they carry. It stores nothing. The format and the answers are in
[docs/entitlement.md](../docs/entitlement.md).

| File | |
|---|---|
| `src/service.js` | The service: the request, the key check with Gumroad, the signature |
| `src/index.js` | The Worker around it |
| `test/activate.test.js` | Tests, in Node, with Gumroad acted out and a key pair of their own |
| `wrangler.toml` | The Worker's name, its one setting, `PRODUCT_ID` (the Gumroad product; not a secret), and its rate limits |

It answers at most 10 requests a minute from one internet address and checks one licence key at
most 5 times a minute, wherever the requests come from; past that it answers `429
too-many-requests` without asking Gumroad. The limits are Cloudflare's rate limiting binding
(`[[ratelimits]]` in `wrangler.toml`, Wrangler 4.36 or later): counted roughly, and separately
in each Cloudflare location. A fault in them lets requests through rather than turn supporters
away. Renewals come from each hub about once every few days, so the limits are far from them.

The Pro features it signs for are the `pro` lists of [`catalog/apps.json`](../catalog/apps.json),
read when the Worker is built, so a new Pro feature needs a new deployment.

## Tests

```sh
npm test
```

Nothing to install: the tests use Node's own test runner (Node 22 or later). The hub's tests
(`cargo test` in `src-tauri`) also run this code, through
[`tools/fake-licence.mjs`](../tools/fake-licence.mjs), and activate, renew and remove Pro
against it.

## Deploying

Needs a Cloudflare account (the free plan is enough) and the signing key, the Ed25519 private
key as PKCS8 PEM text. The key never goes into this repository.

```sh
cd licence-service
npx wrangler@4 login                                      # once: opens the browser
npx wrangler@4 deploy                                     # prints the Worker's address
npx wrangler@4 secret put SIGNING_KEY < path/to/the-signing-key.pem
```

Until `SIGNING_KEY` is set the service answers `500 { "error": "misconfigured" }`. Setting the
secret takes effect at once; it can be replaced the same way.

The address is `https://raven-suite-licence.<account subdomain>.workers.dev`. Check it (Gumroad
is asked once, with a made-up key):

```sh
curl -s -X POST https://raven-suite-licence.<account subdomain>.workers.dev/v1/activate \
  -H "Content-Type: application/json" \
  -d '{"key":"MADE-UP-KEY","device":"0123456789abcdef0123456789abcdef"}'
# {"error":"invalid-key"}
```

Then put the address in `SERVICE_URL` in [`src-tauri/src/pro.rs`](../src-tauri/src/pro.rs). Until
then it is a placeholder under `.invalid`, the hub never contacts it, and `cargo test` keeps
Pro from being opened in the hub (`available` in `src/lib/pro.ts`).

To try the hub against the service on this PC instead, see `tools/fake-licence.mjs`.
