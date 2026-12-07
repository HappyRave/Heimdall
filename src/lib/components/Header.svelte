<script lang="ts">
  import type { View } from '#lib/types.ts';
  import Icon from './Icon.svelte';

  let {
    name,
    online,
    updated,
    refreshing,
    view,
    onrefresh,
    onview,
  }: {
    name: string;
    online: boolean | null;
    updated: string;
    refreshing: boolean;
    view: View;
    onrefresh: () => void;
    onview: (v: View) => void;
  } = $props();
</script>

<div class="hd">
  <span class="dot" class:off={online !== true}></span>
  <span class="car">{name}</span>
  <span class="upd">{online === false ? `Offline · ${updated}` : updated}</span>
  <button class="ib" class:spin={refreshing} title="Refresh" onclick={onrefresh} disabled={refreshing}><Icon name="refresh" /></button>
  <button class="ib" class:cur={view === 'settings'} title="Settings" onclick={() => onview(view === 'settings' ? 'main' : 'settings')}>
    <Icon name="sliders" />
  </button>
</div>

<style>
  .hd {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--tx2);
  }
  .car {
    color: var(--tx);
    font-weight: 600;
    letter-spacing: 0.02em;
    margin-left: 2px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ok);
    flex: none;
  }
  .dot.off {
    background: var(--tx3);
  }
  .upd {
    margin-left: auto;
    margin-right: 2px;
    white-space: nowrap;
  }
  .ib:last-child {
    margin-right: -4px;
  }
  .spin :global(svg) {
    animation: spin 0.9s linear infinite;
  }
  .spin:disabled {
    opacity: 1;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
