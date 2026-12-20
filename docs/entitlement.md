# The Pro entitlement

Raven Suite Pro is switched on in the hub, with a licence key. The apps never see the key and
never go online for Pro: each app reads one small file the hub keeps, checks its signature with a
public key built into the app, and unlocks its Pro features if the file says so. This page is
that contract, for whoever writes the check in an app.

```
buyer ── licence key ──▶ hub ── key + device ID ──▶ licence service ── asks ──▶ Gumroad
                          │ ◀── signed entitlement ──────┘
                          ▼
        %APPDATA%\Raven Suite\entitlement.json ◀── read and verified by each app
```

Without the file, or with one that fails any check below, an app is the free version. That is
also what it is when it was installed without the hub.

## The file

`entitlement.json` in the folder `Raven Suite` of the user's configuration folder, UTF-8 JSON:

| System | The file |
|---|---|
| Windows | `%APPDATA%\Raven Suite\entitlement.json` (the roaming application data folder, `FOLDERID_RoamingAppData`) |
| macOS | `~/Library/Application Support/Raven Suite/entitlement.json` |
| Linux | `$XDG_CONFIG_HOME/Raven Suite/entitlement.json`, where `$XDG_CONFIG_HOME` is `~/.config` when it is unset, empty or not an absolute path |

(These are what Rust's `dirs::config_dir()` gives, with `Raven Suite` added.)

```json
{
  "payload": "<base64url, without padding, of the payload's UTF-8 bytes>",
  "signature": "<base64url, without padding, of the 64-byte Ed25519 signature>"
}
```

The signature is standard Ed25519 (RFC 8032) over **exactly the payload bytes**: decode
`payload` from base64url and verify those bytes. Nobody has to write the JSON out again, so its
spacing and the order of its fields never matter.

The payload is a JSON object:

```json
{
  "v": 1,
  "tier": "pro",
  "features": ["project.upscaling", "project.frame-generation", "read.catalogs"],
  "device": "92d26586c9f8f9c5341f81bee32914f6",
  "issued": 1796817600,
  "expires": 1799409600
}
```

| Field | Meaning |
|---|---|
| `v` | The format's version, the integer `1`. It changes only if a reader of this page would misread the new format |
| `tier` | `"pro"`. For people reading the file; nothing checks it |
| `features` | The Pro features this unlocks, by id (below). The licence service sends all of the suite's |
| `device` | The PC the entitlement was made for: 32 lowercase hex characters (below) |
| `issued`, `expires` | When the service made it and when it stops counting, in Unix seconds (UTC). `expires` is `issued` plus 30 days |

Fields may be added later without a new `v`: ignore the ones you do not know.

## The checks

An app unlocks a feature when all of these hold, and otherwise behaves as the free version:

1. The file exists and is JSON with the two text fields, and both decode from base64url.
2. The signature verifies over the payload bytes with the public key below.
3. The payload is JSON and its `v` is `1`.
4. `device` is this PC's device ID.
5. `expires` is later than now.
6. `issued` is not more than one day (86 400 seconds) in the future. A file "from the future"
   means the PC's clock was set back; a day of slack covers clocks that are a little off.
7. The feature's id is in `features`.

Check the signature before trusting anything inside the payload. "Now" is the system clock in
Unix seconds.

```
file      = read entitlement.json                      or → free
payload   = base64url_decode(file.payload)             or → free
signature = base64url_decode(file.signature)           or → free   (64 bytes)
ed25519_verify(PUBLIC_KEY, payload, signature)         or → free
p = json_parse(payload)                                or → free
p.v == 1                                               or → free
p.device == device_id()                                or → free
p.expires > now                                        or → free
p.issued <= now + 86400                                or → free
feature_id in p.features                               or → free
→ unlocked
```

Base64url is base64 with `-` and `_` in place of `+` and `/`, and here without the `=` at the
end. Some decoders want the padding back first (in Python:
`base64.urlsafe_b64decode(text + "=" * (-len(text) % 4))`).

## The public key

Ed25519, the raw 32 bytes:

| | |
|---|---|
| Hex | `51987208fe2204cf9e38ab04a2edda24d7e1df63ea1e1c254e83727a2728effe` |
| Base64url | `UZhyCP4iBM-eOKsEou3aJNfh32PqHhwlToNyeico7_4` |

Build it into the app. Do not read it from a file, a setting or an environment variable: whoever
can change the key can sign their own entitlement. The matching private key is held only by the
licence service.

## The device ID

The first 16 bytes, as 32 lowercase hex characters, of SHA-256 over the UTF-8 text
`raven-suite-device:` followed by the machine's ID in lowercase, with any surrounding
whitespace removed. Each system has its own machine ID:

| System | The machine ID |
|---|---|
| Windows | The machine GUID (below) |
| macOS | The `IOPlatformUUID` property of the `IOPlatformExpertDevice` in the I/O Registry: what `ioreg -rd1 -c IOPlatformExpertDevice` prints as `"IOPlatformUUID" = "…"`, or `IORegistryEntryCreateCFProperty` reads |
| Linux | The contents of `/etc/machine-id`, or of `/var/lib/dbus/machine-id` when the first is missing or empty |

Examples: the Linux machine ID `b08dfa6083e7567a1921a715000001fb` gives the device ID
`3792f1131b82015fdd3da045a919050b`; the Mac platform UUID
`A5F4C9B2-3D6E-4F70-8A12-B3C4D5E6F708` gives `988e10489a9c89c0e2c203959148dde3`.

On Windows, the machine GUID is the text value `MachineGuid` under
`HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Cryptography`. Read it from the registry's **64-bit
view** (`KEY_WOW64_64KEY`, or `RRF_SUBKEY_WOW6464KEY` with `RegGetValueW`): a 32-bit program
that does not ask for that view is sent to another part of the registry, where the value is
missing.

Example: the machine GUID `6F9619FF-8B86-D011-B42D-00C04FC964FF` is hashed as
`raven-suite-device:6f9619ff-8b86-d011-b42d-00c04fc964ff` and gives the device ID
`92d26586c9f8f9c5341f81bee32914f6`.

## Feature ids

The ids are the `pro[].id` values of [`catalog/apps.json`](../catalog/apps.json):

| Id | App | Feature |
|---|---|---|
| `project.upscaling` | Project (PSP-Projector) | Upscaling |
| `project.frame-generation` | Project (PSP-Projector) | Frame generation |
| `read.comics` | Read (PSP-Journal) | Manga and webtoons |
| `connect.find-players` | Connect (PSP-Connect) | Find players |
| `control.downscaling` | Control (PSP-Controller) | Downscaling |

An app checks for its own ids and ignores the rest. `read.catalogs` was a feature until
PSP-Journal 2.2.0 made catalogs free; PSP-Journal still takes an entitlement that names only
it as Pro. `connect.friends` (friends and one-click invites) was Connect's feature until
PSP-Connect 1.3.0 made friends free. The licence service still signs it, after the catalog's ids,
for the Pro versions before 1.3.0, and PSP-Connect's Pro version takes it as Find players too.

## Reading the file well

- **Read it when it matters**: at start, and again when a Pro feature is about to be used or
  shown, or when the file's modified time changes. The hub replaces it at every renewal, and
  the user can switch Pro on or take it off the PC while the app is running.
- **Do not keep it open, and never write to it.** The hub replaces the file by writing a new
  one beside it (`entitlement.json.tmp`) and renaming it over the old one, so a reader sees the
  old file or the new one, never half of one. Windows refuses that rename while another program
  holds the file open, so open it, read it and close it at once. If a read fails for a moment,
  keep what the last good read said and try again later.
- **No network.** An app never contacts the licence service. Renewal is the hub's job.
- **A failed check is silent.** The app is the free version; it may point the user to Raven
  Suite's Pro page, which says what is wrong (expired, made for another PC, and so on).
- The licence key is in another file, which belongs to the hub. Apps do not read it.

## How long it lasts

The hub asks the licence service for a fresh entitlement when the one it has is more than 3 days
old: at its start and every few hours while it runs. Each one lasts 30 days from `issued`, so Pro
keeps working for about a month on a PC that is offline, or whose hub is not started. After
that the entitlement has expired and the apps are the free version until the hub renews it.

If the purchase is refunded, the service stops renewing, and Pro ends when the last entitlement
expires.

## A sample to test a reader with

This entitlement is signed with a key made for tests, **not** the real one, so it must verify
with the test public key and must fail with the real one. It is for the machine GUID of the
example above.

| | |
|---|---|
| Test public key, hex | `ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c` |
| Test public key, base64url | `6kpsY-KcUgq-9VB7Ey7F-ZVHdq6-vnuSQh7qaRRG0iw` |

```json
{
  "payload": "eyJ2IjoxLCJ0aWVyIjoicHJvIiwiZmVhdHVyZXMiOlsicHJvamVjdC51cHNjYWxpbmciLCJwcm9qZWN0LmZyYW1lLWdlbmVyYXRpb24iLCJyZWFkLmNhdGFsb2dzIl0sImRldmljZSI6IjkyZDI2NTg2YzlmOGY5YzUzNDFmODFiZWUzMjkxNGY2IiwiaXNzdWVkIjoxNzk2ODE3NjAwLCJleHBpcmVzIjoxNzk5NDA5NjAwfQ",
  "signature": "v07jNZWeYTkVU9DpPloDjtBM2P5mkFcZktmyq82-HfwDt22A_tbSYUL5e_lwQOWCMn4FrtUPMIbDwkUd3gO-AA"
}
```

Its payload is the one shown under "The file": `issued` is 2026-12-09 12:00:00 UTC
(1796817600) and `expires` 2027-01-08 12:00:00 UTC (1799409600). A reader should find that:

- with the test key, the device ID `92d26586c9f8f9c5341f81bee32914f6` and a clock between
  those two times, all three features are unlocked;
- at 1799409600 or later it has expired, and at 1796731199 or earlier (more than a day before
  `issued`) it is refused as made in the future;
- on any other device ID it is refused;
- changing any one character of `payload` or `signature` makes the signature check fail, and so
  does checking it with the real public key.

`cargo test` in `src-tauri` checks this page's keys, the device ID example and this sample
against the hub's own code.

## The licence service

For reference: only the hub talks to it. Its code is in
[`licence-service/`](../licence-service).

`POST /v1/activate` with JSON `{ "key": "<licence key>", "device": "<device ID>" }`. The service
checks the key with Gumroad, where Pro is bought, and answers:

| Answer | Meaning |
|---|---|
| `200` `{ "entitlement": { "payload": "…", "signature": "…" } }` | The key is good. The entitlement is exactly what goes into the file |
| `400` `{ "error": "bad-request" }` | Not a request this service takes |
| `403` `{ "error": "invalid-key" }` | Gumroad does not know the key for this product, or the key was disabled |
| `403` `{ "error": "refunded" }` | The purchase was refunded, charged back, or is disputed |
| `429` `{ "error": "too-many-requests" }` | Too many requests from this internet address (10 a minute) or for this key (5 a minute). Nothing is known about the key; `Retry-After` says how many seconds to wait |
| `502` `{ "error": "store-unreachable" }` | Gumroad could not be asked. Nothing is known about the key |

Any other answer (such as `500` `{ "error": "misconfigured" }` while the service has no signing
key) means the service is not working; the hub keeps what it has and tries again later.
Renewing is the same call again. The service stores nothing and does not limit the number of
PCs a key is used on. The hub verifies the answer by the checks above before it saves anything.

### The apps' Pro versions

The apps whose catalog entry has `release.pro_build` have a Pro version, released in a private
repository under the same tags and file names as the public one. The hub gets it through the
service, which answers only to an entitlement it signed itself and that has not run out.

`POST /v1/pro/releases` with `{ "entitlement": { "payload": "…", "signature": "…" }, "os":
"windows" }` (or `"macos"`, `"linux"`) answers `200` `{ "releases": { "project": { "tag":
"project-v1.1.0", "publishedAt": "…", "asset": { "name": "PSP-Projector.exe", "size": 1234,
"sha256": "…" } }, … } }`: the newest Pro version of every app that has one out. `asset` is
`null` when that version has no file for the system.

`POST /v1/pro/download` with the same and `"app": "project"` (and `"tag"`, to name the
version) answers `200` `{ "tag", "name", "size", "sha256", "url" }`: `url` is an address at
GitHub that works for a few minutes and needs no sign-in. No file passes through the service.

| Answer | Meaning |
|---|---|
| `400` `{ "error": "bad-request" }` | Not a request this service takes |
| `403` `{ "error": "not-entitled" }` | The entitlement is not one this service signed, or it has run out |
| `404` `{ "error": "no-release" }` | No such Pro version, or no file of it for the system |
| `429` `{ "error": "too-many-requests" }` | Too many requests from this internet address or this device |
| `502` `{ "error": "releases-unreachable" }` | GitHub could not be asked |

The hub checks the download against the SHA-256 it was told, as it does for every download.
