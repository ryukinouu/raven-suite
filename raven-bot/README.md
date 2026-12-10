# Raven, Raven Suite's Discord bot

Raven is a Cloudflare Worker that looks after the Raven Suite Discord server through Discord's
REST API. It does two things:

- **Support tickets.** The hub's *Get help* page sends a ticket here; Raven opens a post for it
  in the server's private `tickets` forum, with the whole ticket and each log attached, and
  answers the hub with the ticket's number (`RS-` and six characters).
- **The Community role.** Every minute it gives the role `Community` to every member of the
  server who does not have it yet.

It stores nothing and needs no IDs copied from Discord: it finds its server, the role and the
forum by name. It never connects to Discord's gateway, so in the member list Raven always shows
as offline; that is expected, and it still works.

| File | |
|---|---|
| `src/service.js` | The requests: `POST /v1/tickets` and `GET /v1/health` |
| `src/ticket.js` | A ticket: checking it, its number, and the forum post it becomes |
| `src/sweep.js` | The Community role, run by the Cron Trigger |
| `src/discord.js` | Discord's REST API: calls, rate limits, finding the server, role and forum, permissions |
| `src/index.js` | The Worker around them |
| `test/` | Tests, in Node, with Discord acted out (`fake-discord.js`) |
| `wrangler.toml` | The Worker's name, the names Raven looks for, the schedule, the logs and the rate limits |

## Setting up Discord

Once, in this order. Nothing here needs Developer Mode or any ID but the application's own.

1. **The application.** In the [Developer Portal](https://discord.com/developers/applications),
   *New Application*, named `Raven`. On *General Information*, give it its avatar (App Icon).
   Note the *Application ID*: the invite link needs it.
2. **The bot.** On *Bot*:
   - Give it the same avatar, and keep the name `Raven`.
   - *Reset Token*, and copy the token: it is `DISCORD_TOKEN` below. Keep it out of every file,
     chat and screenshot; anyone with it can act as Raven. If it ever leaks, reset it here and
     set it again.
   - Under *Privileged Gateway Intents*, turn on **Server Members Intent**. Without it Discord
     will not list the members, and no one gets the Community role.
   - Optionally turn off *Public Bot*, so that only you can add Raven to a server (the portal
     may first ask to set *Installation*, *Install Link* to *None*).
3. **The invite.** Open this link, with the Application ID in it, and pick the Raven Suite server:

   ```
   https://discord.com/oauth2/authorize?client_id=APPLICATION_ID&scope=bot&permissions=309506198528
   ```

   `309506198528` is View Channels, Send Messages, Embed Links, Attach Files, Read Message
   History, Manage Roles, Create Public Threads and Send Messages in Threads.
4. **The role.** In *Server Settings*, *Roles*: create `Community` if it is not there, and drag
   the role `Raven` (made by the invite) **above** `Community`. Discord lets a bot give only roles
   below its own highest role.
5. **The forum.** Create a channel of the type *Forum*, named `tickets`, and make it private
   (*Private Channel* on, then add Raven and whoever reviews tickets). If it is made private
   before Raven joins, add Raven in the channel's *Permissions* with View Channel, Create Posts,
   Embed Links and Attach Files.

   Tags are optional. When the forum has tags with these names (case does not matter), Raven
   sets them on each post:

   | Ticket | Tag names that fit |
   |---|---|
   | Kind | `Problem` or `Bug`, `Question`, `Supporter` or `Pro` or `Raven Suite Pro`, `Idea` or `Suggestion` |
   | App | `Raven Suite` or `Hub`, `Project`, `Read`, `Connect`, `Manage`, `Recalibrate`, `Control`, `Other` (or the apps' full names, such as `PSP-Projector`) |

   Tags only moderators may set are left alone. If the forum requires a tag on every post, it
   needs at least one of these.

To use other names than `Community` and `tickets`, change `COMMUNITY_ROLE` and
`TICKETS_CHANNEL` in `wrangler.toml` and deploy again. If Raven is ever in more than one server,
set `GUILD_ID` there too.

## Deploying

Needs a Cloudflare account (the free plan is enough), the one the licence service is on, so that
Raven's address is `https://raven-suite-support.raven-suite.workers.dev`, the address the hub
sends tickets to (`SUPPORT_URL` in [`src-tauri/src/pro.rs`](../src-tauri/src/pro.rs)).

```sh
cd raven-bot
npx wrangler@4 login                       # once: opens the browser
npx wrangler@4 deploy                      # prints the Worker's address and its schedule
npx wrangler@4 secret put DISCORD_TOKEN    # paste the bot's token when asked
```

Until `DISCORD_TOKEN` is set, tickets are answered `503 not-set-up`, and each minute the sweep
only writes that the token is missing.
Setting the secret takes effect at once; a new token replaces it the same way.

### Checking it

```sh
curl -s https://raven-suite-support.raven-suite.workers.dev/v1/health
```

It asks Discord what Raven can see and do, and answers `200` when everything is in place,
`503` otherwise. It shows names and yes or no only, never an ID or the token:

```json
{
  "ok": true,
  "bot": { "signedIn": true, "name": "Raven" },
  "server": { "found": true, "name": "Raven Suite" },
  "community": { "name": "Community", "found": true, "membersIntent": true, "manageRoles": true, "belowRaven": true },
  "tickets": { "name": "tickets", "found": true, "canPost": true, "tags": ["Problem", "Question", "Supporter", "Idea"] },
  "missing": []
}
```

When something is missing, `missing` says in words what to do:

| What it shows | What is wrong | What to do |
|---|---|---|
| `bot.signedIn: false` | No token, or Discord refuses it | Set `DISCORD_TOKEN` again (step 2) |
| `server.found: false` | Raven is in no server, or in several | Invite it (step 3); with several, set `GUILD_ID` |
| `community.membersIntent: false` | Discord answers `403` (`50001 Missing Access`) to the member list | Turn on Server Members Intent (step 2) |
| `community.manageRoles: false` | Raven's role lacks Manage Roles; giving the role fails with `403` (`50013 Missing Permissions`) | Give Raven's role Manage Roles, or invite it again with the link above |
| `community.belowRaven: false` | `Community` is above Raven's role, also `50013` | Drag Raven's role above `Community` (step 4) |
| `community.found: false` | No role by that name | Create it (step 4) |
| `tickets.found: false` | No forum channel by that name | Create it (step 5) |
| `tickets.canPost: false` | Raven cannot see or post in the forum | Add Raven to the forum's permissions (step 5) |

The health check may be asked 10 times a minute from one address. Each check also makes the
next ticket look for the server and forum afresh, so a change made on Discord counts at once.

What Raven writes (a ticket posted or not, a sweep that stopped and why) is kept in Workers
Logs: Cloudflare's dashboard, *Workers*, *raven-suite-support*, *Logs*. `npx wrangler@4 tail`
shows it live.

## Support tickets

`POST /v1/tickets`, with a JSON body:

| Field | |
|---|---|
| `app` | What it is about: `hub`, `project`, `read`, `connect`, `manage`, `calibrate`, `control` or `other` |
| `kind` | `problem`, `question`, `supporter` (about Raven Suite Pro) or `idea` |
| `summary` | One line, required, at most 120 characters |
| `details` | At most 4000 characters; may be empty |
| `contact` | How to reach the sender, optional, at most 200 characters |
| `system` | `{ hub, os, apps: [{ name, version }] }`: the hub's version, the system, the installed apps (at most 20) |
| `logs` | `[{ name, text }]`, at most 9 |

Characters are counted as people count them (an emoji is one). Control characters are refused
except line breaks and tabs in `details` and the logs; fields Raven does not know are ignored.
Anything that looks like a licence key in the short fields is replaced with `<licence key>`.

A request may be at most 6 MB, and all of a ticket's files together at most 8 MB, under
Discord's 10 MB for a message. When the logs are too long for that, the longest are cut first,
each keeping its end (where the trouble usually is) from the start of a line, with a first line
that says how much was left out. The hub sends at most the last 512 KB of each log, so this
happens only with many long logs.

The answers, each JSON:

| Status | Body | When |
|---|---|---|
| `200` | `{ "ticket": "RS-7KQ2MX" }` | Posted |
| `400` | `{ "error": "bad-request", "field": "summary" }` | A field is missing or wrong (`field` says which; `body` for JSON that does not parse) |
| `405` | `{ "error": "method-not-allowed" }` | Not a POST |
| `413` | `{ "error": "too-large" }` | Over 6 MB |
| `429` | `{ "error": "too-many-requests" }` | More than 2 tickets a minute from one address; `Retry-After: 60` |
| `502` | `{ "error": "discord-unreachable" }` | Discord did not answer |
| `502` | `{ "error": "discord-refused" }` | Discord refused the post for another reason |
| `503` | `{ "error": "discord-busy" }` | Discord asked to slow down for more than a few seconds; `Retry-After` |
| `503` | `{ "error": "not-set-up" }` | No token, or the server or forum is missing or out of reach: see `/v1/health` |
| `500` | `{ "error": "internal-error" }` | A fault in Raven; Workers Logs has it |

The hub turns each of these into a sentence for the user, and keeps what they typed.

### How a ticket looks

A post in `tickets`, titled `RS-7KQ2MX · Project · The picture freezes after a minute`, with the
fitting tags, a line of text and an embed coloured by the kind:

> New ticket **RS-7KQ2MX**: problem about Project. Everything is in RS-7KQ2MX.md.
>
> **The picture freezes after a minute**
> It starts fine, then the picture stops while the sound goes on.
>
> **Kind** Problem · **About** Project (PSP-Projector v0.2.0) · **Raven Suite** 0.4.0
> **System** Windows 11 Home 24H2 (build 26100.2605), x86_64
> **Apps installed** PSP-Projector v0.2.0, PSP-Journal v1.1.0
> **Contact** someone on Discord
> **Logs** PSP-Projector log.txt (14 KB)
>
> *RS-7KQ2MX · sent from Raven Suite 0.4.0*

and these files:

- `RS-7KQ2MX.md`: the whole ticket in one file, the details, the system and every log, to hand on
  as it is. Long details are cut in the embed but always whole here.
- one `.txt` for each log, such as `PSP-Projector_log.txt`.

What the sender typed is shown as typed: Markdown and links are escaped, and no mention (not
even `@everyone`) pings anyone.

### What the hub sends

The hub (*Get help*, [`src-tauri/src/support.rs`](../src-tauri/src/support.rs)) adds the system,
the installed apps' versions and the logs of these files, when they exist, each cut to its last
512 KB:

| App | Log |
|---|---|
| Project (Windows) | `%APPDATA%\PSP-Projector\log.txt`, written when it is started with "Start with a log file"; `driver-setup-log.txt` beside it, from its USB driver setup |
| Connect (Windows) | `%LOCALAPPDATA%\PSP-Connect\PSP-Connect.log`, always written; `server\server.log` beside it, when this PC hosts or plays |
| Control (Windows) | `%LOCALAPPDATA%\PSP-Controller\log.txt`, always written |
| Raven Suite, Read, Manage, Recalibrate | none: they keep no log file |

Project, Connect and Control run only on Windows, so on macOS and Linux a ticket carries no logs. Before
sending, the hub replaces the user's name and home folder with `<user>` and `<home>` and leaves
out licence keys and PSP-Connect join codes; it never reads the licence, the entitlement or any
app's settings or keys. The user can untick each log and see the whole ticket before it goes.

## The Community role

The Cron Trigger runs `src/sweep.js` every minute. It lists the members, a thousand at a time,
and gives `Community` to everyone who does not have it, skipping:

- bots;
- members still *pending* the server's membership screening (rules to accept): they get the role
  in the first minute after they accept;
- members who already have it.

The free plan allows a Worker 10 ms of processing and 50 requests to Discord a run. So one run
reads at most 4 pages (4,000 members, about 3 ms) and gives the role at most 25 times, then
stops and the next minute goes on where it stopped. When Discord says a limit is reached, Raven
waits a few seconds if that is all it asks, and otherwise stops for this minute; it never
retries in a loop. A server of a few hundred members is gone through in one run, and new members
get the role within a minute or two.

Each run that gives the role writes how many it gave; a run that stops early writes why, in
words (the missing intent, permission or role order in the table above), to Workers Logs.

## Tests

```sh
npm test
```

Nothing to install: Node's own test runner (Node 22 or later). Discord is acted out, so the tests
never contact it. They cover the ticket's checks and limits, the forum post (the exact calls,
the multipart body, the tags, `allowed_mentions`), the answers, finding and remembering the
server, role and forum, the health check, and the sweep (pending members, bots, members who
have the role, pages, missing intent or permission, Discord's rate limits). CI runs them on
every push.

To try the hub's *Get help* page against a Raven on this PC, run `npx wrangler@4 dev` here (with
a test server's token in `.dev.vars`, which git ignores) and start a debug build of the hub with
`RAVEN_SUITE_SUPPORT_URL=http://localhost:8787`.
