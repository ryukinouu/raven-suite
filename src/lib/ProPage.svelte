<script lang="ts">
  // Raven Suite Pro, the way to support the project: what the payment is for, what supporters
  // get as thanks (in Raven Suite itself its themes and fonts, in each app the catalog's `pro`
  // list), and, once Pro is open, where a licence key switches it on for this PC and how it
  // stands here.
  import type { Snapshot } from './types.ts'
  import { proOpen } from './api.ts'
  import { PRO } from './pro.ts'
  import { proSummary, supporter, unlocked } from './proStatus.ts'
  import { nameList, proVersionWaits } from './format.ts'
  import { go } from './nav.svelte.ts'
  import * as run from './run.ts'
  import { busy, proForm } from './ui.svelte.ts'
  import { FONTS, THEMES } from './appearance.ts'
  import AppIcon from './AppIcon.svelte'
  import Icon from './Icon.svelte'
  import Logo from './Logo.svelte'

  let { snapshot }: { snapshot: Snapshot } = $props()

  const apps = $derived(snapshot.apps.filter((a) => a.pro.length > 0))
  const pro = $derived(snapshot.pro)
  const active = $derived(pro.status === 'active')
  const thanked = $derived(supporter(pro))
  const summary = $derived(proSummary(pro, undefined, snapshot.platform))
  // Installed apps whose Pro version has not taken their place yet.
  const waiting = $derived(snapshot.apps.filter(proVersionWaits))

  function activate(e: SubmitEvent) {
    e.preventDefault()
    run.activatePro()
  }
</script>

<div class="page">
  <section class="hero">
    <div class="glow" aria-hidden="true"></div>
    <div class="pitch">
      <span class="pro-badge">PRO</span>
      <h1>Raven Suite <span class="sheen-text">Pro</span></h1>
      <p>
        Raven Suite and its apps are free. Pro is how you support the project: one payment that keeps it going and
        helps bring Raven Suite to other consoles in the future. As thanks, it unlocks the extra features below.
      </p>
    </div>
    <div class="offer">
      {#if thanked}
        <p class="price">Thank you</p>
        <p class="terms">
          {active ? 'You support Raven Suite, and Pro is active on this PC.' : 'You support Raven Suite. Pro on this PC needs a look: see below.'}
        </p>
      {:else}
        <p class="price">{PRO.price}</p>
        <p class="terms">Pay what you want. One $0+ payment, not a subscription.</p>
        {#if proOpen}
          <button class="btn btn-sheen btn-l" onclick={() => run.website('pro')}>
            Become a supporter<Icon name="external" size={15} />
          </button>
        {:else}
          <button class="btn btn-sheen btn-l" disabled>Coming soon</button>
        {/if}
      {/if}
    </div>
  </section>

  {#if !proOpen}
    <p class="notice">
      <Icon name="info" size={17} />
      <span>Pro is not open yet. When it is, this page will have the button to become a supporter.</span>
      <button class="btn btn-quiet btn-s" onclick={() => run.website('pro')}>See Pro on the website<Icon name="external" size={13} /></button>
    </p>
  {:else}
    <h2 class="section-title">Pro on this PC</h2>
    <div class="surface rows">
      {#if summary.title}
        <div class="row">
          <span class="mark {summary.tone}"><Icon name={active ? 'check' : 'info'} size={16} stroke={active ? 2.4 : 1.8} /></span>
          <div class="text">
            <strong>{summary.title}</strong>
            <span>{summary.detail}</span>
            {#if pro.renewError}<span class="problem">{pro.renewError}</span>{/if}
          </div>
          {#if summary.retry}
            <button class="btn btn-ghost btn-s" disabled={busy.pro} onclick={run.renewPro}>
              <Icon name="refresh" size={14} spin={busy.pro} />{summary.retry}
            </button>
          {/if}
        </div>
      {/if}
      {#if active}
        <div class="row">
          <div class="text">
            <strong>Pro versions of the apps</strong>
            <span>
              With Pro on, Raven Suite installs each app's Pro version: the one with its Pro features in it.
              {waiting.length
                ? `${nameList(waiting.map((a) => a.name))} still ${waiting.length === 1 ? 'waits' : 'wait'} for ${waiting.length === 1 ? 'its' : 'theirs'}.`
                : ''}
            </span>
          </div>
          {#if waiting.length}
            <button class="btn btn-ghost btn-s" disabled={busy.pro} onclick={run.getProVersions}>
              Get {waiting.length === 1 ? 'it' : 'them'}
            </button>
          {/if}
        </div>
      {/if}
      {#if pro.hasKey}
        <div class="row">
          <div class="text">
            <strong>Licence key</strong>
            <span>{pro.keyHint ? `The key ending in ${pro.keyHint}.` : 'Stored on this PC.'} Raven Suite keeps it to check now and then that Pro is still yours.</span>
          </div>
        </div>
      {:else}
        <form class="row" onsubmit={activate}>
          <div class="text">
            <strong>{pro.status === 'none' ? 'Already a supporter? Enter your licence key' : 'Licence key'}</strong>
            <span>The key is in the receipt Gumroad e-mailed you. It switches Pro on for this PC.</span>
            <div class="key">
              <input
                type="text"
                bind:value={proForm.key}
                placeholder="XXXXXXXX-XXXXXXXX-XXXXXXXX-XXXXXXXX"
                aria-label="Licence key"
                autocomplete="off"
                spellcheck="false"
                disabled={busy.pro}
              />
              <button class="btn btn-sheen" type="submit" disabled={busy.pro || !proForm.key.trim()}>
                {busy.pro ? 'Checking…' : 'Activate'}
              </button>
            </div>
            {#if proForm.error}<span class="problem" role="alert">{proForm.error}</span>{/if}
          </div>
        </form>
      {/if}
      {#if pro.status !== 'none' || pro.hasKey}
        <div class="row">
          <div class="text">
            <strong>Remove from this PC</strong>
            <span>Switches Pro's features off here and forgets the licence key. Your purchase is not affected.</span>
          </div>
          <button class="btn btn-ghost btn-s btn-danger" disabled={busy.pro} onclick={run.removePro}>
            <Icon name="trash" size={14} />Remove
          </button>
        </div>
      {/if}
    </div>
  {/if}

  <h2 class="section-title">What supporters get</h2>
  <div class="apps">
    <section class="surface app accented">
      <button class="app-head" onclick={() => go({ name: 'settings' })}>
        <Logo size={38} />
        <span class="app-name">
          <strong>Raven Suite</strong>
          <span>This window</span>
        </span>
        <Icon name="chevron-right" size={15} />
      </button>
      <ul>
        <li>
          <span class="tick"><Icon name="check" size={13} stroke={2.6} /></span>
          <div>
            <strong>Themes and fonts</strong>
            {#if active}<span class="pill unlocked">Unlocked</span>{/if}
            <p>
              Give the window another look in Settings: {THEMES.filter((t) => !t.free).length} more themes and
              {FONTS.length - 1} fonts, the ones of Read's reader on the PSP. Dark, Light and High contrast are
              everyone's.
            </p>
          </div>
        </li>
      </ul>
    </section>
    {#each apps as app (app.id)}
      <section class="surface app accented" style:--app-accent={app.accent}>
        <button class="app-head" onclick={() => go({ name: 'app', id: app.id })}>
          <AppIcon name={app.name} accent={app.accent} glyph={app.glyph} size={38} />
          <span class="app-name">
            <strong>{app.name}</strong>
            <span>{app.product}</span>
          </span>
          <Icon name="chevron-right" size={15} />
        </button>
        <ul>
          {#each app.pro as feature (feature.id)}
            <li>
              <span class="tick"><Icon name="check" size={13} stroke={2.6} /></span>
              <div>
                <strong>{feature.label}</strong>
                {#if unlocked(pro, feature.id)}<span class="pill unlocked">Unlocked</span>{/if}
                <p>{feature.description}</p>
              </div>
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>

  <h2 class="section-title">Where your support goes</h2>
  <div class="surface rows">
    <div class="row">
      <div class="text">
        <strong>Keeping the project going</strong>
        <span>It pays for the time that goes into Raven Suite and its apps.</span>
      </div>
    </div>
    <div class="row">
      <div class="text">
        <strong>Other consoles, in the future</strong>
        <span>Raven Suite starts with the PSP. Support is what makes it possible to bring it to other consoles.</span>
      </div>
    </div>
  </div>

  <h2 class="section-title">Good to know</h2>
  <div class="surface rows">
    <div class="row">
      <div class="text">
        <strong>The apps stay free</strong>
        <span>Raven Suite and its apps are free to download and use. Pro is optional.</span>
      </div>
    </div>
    <div class="row">
      <div class="text">
        <strong>You pay once</strong>
        <span>Pro is a single payment, and you choose the amount.</span>
      </div>
    </div>
  </div>
</div>

<style>
  /* Ink with the sheen as its border, and the sheen's two ends as light behind the text. */
  .hero {
    position: relative;
    display: flex;
    align-items: center;
    gap: 28px;
    padding: 30px 32px;
    overflow: hidden;
    border: 1px solid transparent;
    border-radius: var(--radius-xl);
    background:
      linear-gradient(var(--ink-2), var(--ink-2)) padding-box,
      linear-gradient(115deg, color-mix(in srgb, var(--sheen-1) 70%, transparent), color-mix(in srgb, var(--sheen-2) 25%, transparent) 50%, color-mix(in srgb, var(--sheen-3) 65%, transparent)) border-box;
  }
  .glow {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(60% 120% at 0% 0%, color-mix(in srgb, var(--violet) 22%, transparent), transparent 65%),
      radial-gradient(50% 110% at 100% 100%, color-mix(in srgb, var(--teal) 16%, transparent), transparent 65%);
    pointer-events: none;
  }
  .pitch {
    position: relative;
    flex: 1;
    min-width: 0;
  }
  h1 {
    margin-top: 12px;
    font-size: 34px;
    letter-spacing: -0.03em;
  }
  .pitch p {
    margin-top: 10px;
    max-width: 470px;
    color: var(--text-2);
    font-size: 15px;
  }
  .offer {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    min-width: 200px;
    text-align: center;
  }
  .price {
    font-family: var(--font-display);
    font-size: 28px;
    font-weight: 650;
    letter-spacing: -0.02em;
  }
  .terms {
    margin-bottom: 14px;
    color: var(--text-3);
    font-size: 12.5px;
  }
  .offer .btn {
    width: 100%;
  }
  .offer .btn:disabled {
    filter: saturate(0.5) brightness(0.75);
  }
  /* In a narrow window the offer goes under the pitch. */
  @container (max-width: 660px) {
    .hero {
      flex-direction: column;
      align-items: stretch;
      gap: 22px;
      padding: 24px;
    }
    .offer {
      align-items: flex-start;
      text-align: left;
    }
  }

  .notice {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 12px;
    padding: 8px 8px 8px 14px;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    color: var(--text-2);
  }
  .notice span {
    flex: 1;
  }
  .notice > :global(svg) {
    color: var(--violet-light);
  }

  /* How Pro stands here: a tick when it is active, a warning when something is in its way. */
  .mark {
    display: grid;
    place-items: center;
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: color-mix(in oklab, var(--warn), transparent 86%);
    color: var(--warn);
  }
  .mark.active {
    background: color-mix(in oklab, var(--ok), transparent 86%);
    color: var(--ok);
  }
  .text .problem {
    margin-top: 4px;
    color: var(--danger);
  }
  .key {
    display: flex;
    gap: 8px;
    margin-top: 10px;
  }
  .key input {
    flex: 1;
    min-width: 0;
    max-width: 380px;
    height: 36px;
    padding: 0 12px;
    border: 1px solid var(--line-2);
    border-radius: 10px;
    background: var(--ink-1);
    color: var(--text);
    font: inherit;
    font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace;
    font-size: 13px;
    letter-spacing: 0.02em;
  }
  .key input::placeholder {
    color: var(--text-3);
    opacity: 0.6;
  }
  .key input:focus-visible {
    outline: 2px solid var(--violet-light);
    outline-offset: 1px;
  }
  .key .btn:disabled {
    filter: saturate(0.5) brightness(0.75);
  }
  .unlocked {
    height: 20px;
    margin-left: 6px;
    padding: 0 8px;
    border-color: color-mix(in oklab, var(--ok), transparent 60%);
    background: color-mix(in oklab, var(--ok), transparent 90%);
    color: var(--ok);
    font-size: 11.5px;
    vertical-align: 1px;
  }

  .apps {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 14px;
  }
  .app {
    padding: 6px;
  }
  .app-head {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 10px 12px 10px 10px;
    border: 0;
    border-radius: 11px;
    background: none;
    color: var(--text-3);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .app-head:hover {
    background: rgb(var(--tint) / 0.04);
  }
  .app-name {
    flex: 1;
    display: flex;
    flex-direction: column;
    font-size: 12.5px;
  }
  .app-name strong {
    color: var(--text);
    font-family: var(--font-display);
    font-size: 16px;
    font-weight: 650;
  }
  ul {
    display: flex;
    flex-direction: column;
    gap: 14px;
    margin: 0;
    padding: 12px 14px 14px;
    border-top: 1px solid var(--line);
    list-style: none;
  }
  li {
    display: flex;
    gap: 12px;
  }
  .tick {
    display: grid;
    place-items: center;
    flex: none;
    width: 22px;
    height: 22px;
    margin-top: 1px;
    border-radius: 50%;
    background: color-mix(in oklab, var(--accent), transparent 82%);
    color: var(--accent-text);
  }
  li strong {
    font-weight: 600;
  }
  li p {
    margin-top: 2px;
    color: var(--text-3);
    font-size: 13px;
  }

  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .text strong {
    font-weight: 600;
  }
  .text span {
    color: var(--text-3);
    font-size: 13px;
  }
</style>
