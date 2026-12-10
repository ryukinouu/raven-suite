<script lang="ts">
  // Get help: a support ticket for the Raven Suite team. What is typed stays (ui.svelte.ts) while
  // the window is open and when sending fails; the logs of the installed apps go with it unless
  // unticked, and "See what will be sent" shows all of it as it will go. The core gathers the
  // system and the logs and sends the ticket to Raven, which posts it on Discord for the team
  // (src-tauri/src/support.rs, raven-bot/).
  import { untrack } from 'svelte'
  import type { Snapshot, SupportInfo } from './types.ts'
  import { sendTicket, supportInfo } from './api.ts'
  import { formatSize } from './format.ts'
  import {
    KINDS,
    LIMITS,
    appChoices,
    characters,
    included,
    newForm,
    preview,
    problem,
    ticketApp,
    ticketBody,
    toggle,
  } from './support.ts'
  import { errorText, help, toast } from './ui.svelte.ts'
  import Icon from './Icon.svelte'

  let { snapshot, app }: { snapshot: Snapshot; app?: string } = $props()

  // Opened from an app's page: a ticket about that app.
  $effect.pre(() => {
    const about = app
    if (!about) return
    untrack(() => {
      if (help.sent) Object.assign(help, { form: newForm(about), sent: null, error: '' })
      else help.form.app = ticketApp(about)
    })
  })

  let info = $state<SupportInfo | null>(null)
  let gathering = $state(true)
  let showing = $state(false)
  let tried = $state(false)

  async function gather() {
    gathering = true
    try {
      info = await supportInfo()
    } catch (e) {
      // Without it, the ticket goes with what the window knows and no logs.
      info = {
        hub: snapshot.hubVersion,
        os: 'not known',
        apps: snapshot.apps
          .filter((a) => a.installState === 'installed')
          .map((a) => ({ name: a.product, version: a.installed?.version ?? '' })),
        logs: [],
        who: { user: null, home: null },
      }
      console.warn('support info', e)
    } finally {
      gathering = false
    }
  }
  gather()

  const form = $derived(help.form)
  const choices = $derived(appChoices(snapshot.apps))
  const kind = $derived(KINDS.find((k) => k.id === form.kind) ?? KINDS[0])
  const ticket = $derived(info ? ticketBody(form, info) : null)
  const blocker = $derived(problem(form, info))
  const logs = $derived(info?.logs ?? [])
  const sending = $derived(help.sending)
  const installedCount = $derived(info?.apps.length ?? 0)

  async function send(e: SubmitEvent) {
    e.preventDefault()
    tried = true
    if (blocker || !ticket || help.sending) return
    help.sending = true
    help.error = ''
    try {
      help.sent = await sendTicket(ticket)
      help.form = newForm()
      tried = false
      showing = false
    } catch (err) {
      help.error = errorText(err)
    } finally {
      help.sending = false
    }
  }

  async function copyNumber() {
    try {
      await navigator.clipboard.writeText(help.sent ?? '')
      toast('Ticket number copied.')
    } catch {
      toast('Could not copy it. Select the number and copy it instead.')
    }
  }

  function another() {
    help.sent = null
    help.error = ''
  }

  const count = (text: string, most: number) => `${characters(text)} / ${most}`
</script>

<div class="page">
  <h1 class="page-title">Get help</h1>
  <p class="page-sub">
    Something wrong, a question or an idea? Tell the Raven Suite team here: your ticket goes to them on Discord.
  </p>

  {#if help.sent}
    <section class="surface sent">
      <span class="sent-icon"><Icon name="check" size={22} stroke={2.2} /></span>
      <div class="sent-text">
        <h2>Ticket sent</h2>
        <p>It went to the Raven Suite team on Discord. Its number is</p>
        <div class="number">
          <code class="selectable">{help.sent}</code>
          <button class="btn btn-ghost btn-s" onclick={copyNumber}><Icon name="copy" size={14} />Copy</button>
        </div>
        <p class="aside">Keep the number: mention it if you write to us about this again.</p>
      </div>
      <button class="btn btn-quiet btn-s" onclick={another}>Send another</button>
    </section>
  {:else}
    <form onsubmit={send} novalidate>
      <h2 class="section-title">What is it about?</h2>
      <div class="chips" role="radiogroup" aria-label="What is it about?">
        {#each choices as choice (choice.id)}
          <button
            type="button"
            class="chip"
            role="radio"
            aria-checked={form.app === choice.id}
            class:on={form.app === choice.id}
            onclick={() => (help.form.app = choice.id)}>{choice.label}</button
          >
        {/each}
      </div>
      <div class="chips kinds" role="radiogroup" aria-label="What kind of ticket?">
        {#each KINDS as k (k.id)}
          <button
            type="button"
            class="chip"
            role="radio"
            aria-checked={form.kind === k.id}
            class:on={form.kind === k.id}
            onclick={() => (help.form.kind = k.id)}>{k.label}</button
          >
        {/each}
      </div>

      <div class="surface fields">
        <label class="field">
          <span class="label">
            Sum it up in a line
            <span class="count" class:over={characters(form.summary.trim()) > LIMITS.summary}
              >{count(form.summary.trim(), LIMITS.summary)}</span
            >
          </span>
          <input
            bind:value={help.form.summary}
            maxlength={LIMITS.summary * 2}
            placeholder={form.kind === 'idea' ? 'A way to sort saves by game' : 'The picture freezes after a minute'}
            aria-invalid={tried && !!blocker && !form.summary.trim()}
          />
        </label>
        <label class="field">
          <span class="label">
            Tell us more
            <span class="count" class:over={characters(form.details.trim()) > LIMITS.details}
              >{count(form.details.trim(), LIMITS.details)}</span
            >
          </span>
          <textarea bind:value={help.form.details} rows="6" placeholder={kind.placeholder}></textarea>
        </label>
        <label class="field">
          <span class="label">How can we reach you? <span class="optional">Optional</span></span>
          <input
            bind:value={help.form.contact}
            maxlength={LIMITS.contact * 2}
            placeholder="Your Discord name or email, if you would like an answer"
          />
        </label>
      </div>

      <h2 class="section-title">Logs to include</h2>
      <div class="surface rows logs">
        {#if gathering}
          <div class="row quiet"><Icon name="refresh" size={15} spin />Looking for your apps' logs…</div>
        {:else if logs.length === 0}
          <div class="row quiet">
            <Icon name="info" size={16} />
            <span>
              None of your apps has written a log on this PC. Raven Suite, Read, Manage and Recalibrate keep none; Project writes one
              when started with "Start with a log file".
            </span>
          </div>
        {:else}
          {#each logs as log (log.id)}
            {@const on = !form.skipped.includes(log.id)}
            <label class="row log" class:off={!on}>
              <input type="checkbox" checked={on} onchange={() => toggle(help.form, log.id)} />
              <span class="row-icon"><Icon name="file" size={16} /></span>
              <span class="text">
                <strong>{log.name}</strong>
                <span class="path selectable" title={log.path}>{log.path}</span>
              </span>
              <span class="size">
                {formatSize(log.size)}{#if log.cut}<span class="cut">, its last {formatSize(log.size - log.cut)}</span>{/if}
              </span>
            </label>
          {/each}
        {/if}
        {#if info}
          <div class="row system">
            <span class="row-icon"><Icon name="window" size={16} /></span>
            <span class="text">
              <strong>This PC</strong>
              <span class="selectable">
                Raven Suite {info.hub} · {ticket?.system.os} · {installedCount === 0
                  ? 'no apps installed'
                  : `${installedCount} ${installedCount === 1 ? 'app' : 'apps'} installed, with their versions`}
              </span>
            </span>
            <span class="size">Always sent</span>
          </div>
        {/if}
      </div>
      <p class="privacy">
        <Icon name="check" size={14} />
        Your user name and home folder are replaced with &lt;user&gt; and &lt;home&gt;, and join codes and licence keys
        are left out. Your licence and your settings are never sent.
      </p>

      {#if showing && ticket}
        <div class="surface preview">
          <div class="preview-head">
            <strong>What will be sent</strong>
            <span>{included(form, logs).length === 1 ? '1 log' : `${included(form, logs).length} logs`}</span>
            <button type="button" class="btn btn-quiet btn-s" onclick={() => (showing = false)}>
              <Icon name="x" size={14} />Hide
            </button>
          </div>
          <pre class="selectable">{preview(ticket)}</pre>
        </div>
      {/if}

      {#if help.error}
        <p class="error" role="alert"><Icon name="info" size={15} />{help.error}</p>
      {:else if tried && blocker}
        <p class="error" role="alert"><Icon name="info" size={15} />{blocker}</p>
      {/if}

      <div class="actions">
        <button type="button" class="btn btn-ghost" disabled={!ticket} onclick={() => (showing = !showing)}>
          <Icon name="eye" size={15} />{showing ? 'Hide what will be sent' : 'See what will be sent'}
        </button>
        <button type="submit" class="btn btn-primary" disabled={sending || gathering}>
          {#if sending}<Icon name="refresh" size={15} spin />Sending…{:else}<Icon name="send" size={15} />Send ticket{/if}
        </button>
      </div>
    </form>
  {/if}
</div>

<style>
  form {
    display: block;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .kinds {
    margin-top: 10px;
  }
  .chip {
    height: 32px;
    padding: 0 13px;
    border: 1px solid var(--line-2);
    border-radius: 999px;
    background: var(--ink-2);
    color: var(--text-2);
    font: inherit;
    font-size: 13px;
    cursor: pointer;
    transition:
      background 0.15s,
      border-color 0.15s,
      color 0.15s;
  }
  .chip:hover {
    border-color: rgb(255 255 255 / 0.22);
    color: var(--text);
  }
  .chip.on {
    border-color: color-mix(in oklab, var(--violet), transparent 35%);
    background: color-mix(in oklab, var(--violet), transparent 82%);
    color: var(--text);
  }
  .chip:focus-visible {
    outline: 2px solid var(--violet-light);
    outline-offset: 1px;
  }

  .fields {
    display: grid;
    gap: 16px;
    margin-top: 16px;
    padding: 18px;
  }
  .field {
    display: grid;
    gap: 7px;
  }
  .label {
    display: flex;
    align-items: baseline;
    gap: 8px;
    color: var(--text);
    font-weight: 600;
  }
  .count,
  .optional {
    margin-left: auto;
    color: var(--text-3);
    font-size: 12px;
    font-weight: 400;
    font-variant-numeric: tabular-nums;
  }
  .optional {
    margin-left: 0;
  }
  .count.over {
    color: var(--danger);
  }
  .field input,
  .field textarea {
    width: 100%;
    padding: 9px 12px;
    border: 1px solid var(--line-2);
    border-radius: 10px;
    background: var(--ink-1);
    color: var(--text);
    font: inherit;
    line-height: 1.5;
  }
  .field input {
    height: 38px;
  }
  .field textarea {
    min-height: 120px;
    resize: vertical;
  }
  .field input::placeholder,
  .field textarea::placeholder {
    color: var(--text-3);
    opacity: 0.7;
  }
  .field input:focus-visible,
  .field textarea:focus-visible {
    outline: 2px solid var(--violet-light);
    outline-offset: 1px;
  }
  .field input[aria-invalid='true'] {
    border-color: var(--danger);
  }

  .logs .row {
    min-height: 54px;
  }
  .row-icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 9px;
    background: rgb(255 255 255 / 0.05);
    color: var(--text-2);
  }
  .text {
    display: grid;
    flex: 1;
    min-width: 0;
    gap: 2px;
  }
  .text span {
    overflow: hidden;
    color: var(--text-3);
    font-size: 12.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .size {
    flex: none;
    color: var(--text-2);
    font-size: 12.5px;
    font-variant-numeric: tabular-nums;
  }
  .cut {
    color: var(--text-3);
  }
  .log {
    cursor: pointer;
  }
  .log input {
    flex: none;
    width: 16px;
    height: 16px;
    accent-color: var(--violet);
    cursor: pointer;
  }
  .log.off .text,
  .log.off .size,
  .log.off .row-icon {
    opacity: 0.45;
  }
  .log.off strong {
    text-decoration: line-through;
  }
  .quiet {
    gap: 10px;
    color: var(--text-3);
  }
  .system .size {
    color: var(--text-3);
  }

  .privacy {
    display: flex;
    gap: 8px;
    margin-top: 10px;
    color: var(--text-3);
    font-size: 12.5px;
    line-height: 1.5;
  }
  .privacy :global(svg) {
    margin-top: 2px;
    color: var(--ok);
  }

  .preview {
    margin-top: 16px;
    overflow: hidden;
  }
  .preview-head {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 8px 8px 16px;
    border-bottom: 1px solid var(--line);
  }
  .preview-head span {
    flex: 1;
    color: var(--text-3);
    font-size: 12.5px;
  }
  pre {
    max-height: 340px;
    margin: 0;
    padding: 14px 16px;
    overflow: auto;
    color: var(--text-2);
    font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace;
    font-size: 12px;
    line-height: 1.55;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .error {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin-top: 16px;
    color: var(--danger);
    line-height: 1.5;
  }
  .error :global(svg) {
    margin-top: 2px;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 18px;
  }

  .sent {
    display: flex;
    align-items: flex-start;
    gap: 16px;
    margin-top: 24px;
    padding: 22px;
  }
  .sent-icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 50%;
    background: color-mix(in oklab, var(--ok), transparent 85%);
    color: var(--ok);
  }
  .sent-text {
    flex: 1;
  }
  .sent h2 {
    margin-bottom: 6px;
    font-size: 18px;
  }
  .sent p {
    color: var(--text-2);
    line-height: 1.55;
  }
  .number {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 10px 0 12px;
  }
  .number code {
    padding: 6px 12px;
    border: 1px solid var(--line-2);
    border-radius: 10px;
    background: var(--ink-1);
    color: var(--text);
    font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace;
    font-size: 18px;
    letter-spacing: 0.06em;
  }
  .sent .aside {
    color: var(--text-3);
    font-size: 12.5px;
  }
</style>
