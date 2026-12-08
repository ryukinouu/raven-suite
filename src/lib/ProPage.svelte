<script lang="ts">
  // Raven Suite Pro, the way to support the project: what the payment is for, and what
  // supporters get in each app as thanks (the catalog's `pro` lists).
  import type { Snapshot } from './types.ts'
  import { PRO } from './pro.ts'
  import { go } from './nav.svelte.ts'
  import * as run from './run.ts'
  import AppIcon from './AppIcon.svelte'
  import Icon from './Icon.svelte'

  let { snapshot }: { snapshot: Snapshot } = $props()

  const apps = $derived(snapshot.apps.filter((a) => a.pro.length > 0))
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
      <p class="price">{PRO.price}</p>
      <p class="terms">One payment. Not a subscription.</p>
      {#if PRO.available}
        <button class="btn btn-sheen btn-l" onclick={() => run.website('pro')}>
          Become a supporter<Icon name="external" size={15} />
        </button>
      {:else}
        <button class="btn btn-sheen btn-l" disabled>Coming soon</button>
      {/if}
    </div>
  </section>

  {#if !PRO.available}
    <p class="notice">
      <Icon name="info" size={17} />
      <span>Pro is not open yet. When it is, this page will have the button to become a supporter.</span>
      <button class="btn btn-quiet btn-s" onclick={() => run.website('pro')}>See Pro on the website<Icon name="external" size={13} /></button>
    </p>
  {/if}

  <h2 class="section-title">What supporters get</h2>
  <div class="apps">
    {#each apps as app (app.id)}
      <section class="surface app" style:--accent={app.accent ?? 'var(--violet)'}>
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
        <span>Pro is a single payment, and you choose the amount: {PRO.price}.</span>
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
      linear-gradient(115deg, rgb(179 168 251 / 0.7), rgb(125 146 244 / 0.25) 50%, rgb(53 197 210 / 0.65)) border-box;
  }
  .glow {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(60% 120% at 0% 0%, rgb(139 124 246 / 0.22), transparent 65%),
      radial-gradient(50% 110% at 100% 100%, rgb(47 193 207 / 0.16), transparent 65%);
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
    background: rgb(255 255 255 / 0.04);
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
    color: var(--accent);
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
  }
  .text strong {
    font-weight: 600;
  }
  .text span {
    color: var(--text-3);
    font-size: 13px;
  }
</style>
