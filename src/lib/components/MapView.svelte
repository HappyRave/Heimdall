<script lang="ts">
  import { api } from '$lib/api';
  import type { CommandTracker } from '$lib/command-tracker.svelte';
  import type { CarLocation } from '$lib/types';
  import Icon from './Icon.svelte';
  import MapCanvas from './MapCanvas.svelte';

  let { location, tracker, now, onerror }: { location: CarLocation | null; tracker: CommandTracker; now: number; onerror: (e: string) => void } =
    $props();
</script>

{#if location}
  <MapCanvas {location} {now} />
  <div class="row">
    <button class="btn" onclick={() => api.openMaps(location.lat, location.lon).catch((e) => onerror(String(e)))}>
      <Icon name="ext" size={14} />Google Maps
    </button>
    <button class="btn" disabled={!!tracker.pending.flash} onclick={() => tracker.run('flash', 'flash')}>
      <Icon name="flash" size={14} />{tracker.pending.flash ? 'Sent' : 'Flash'}
    </button>
  </div>
  <p class="note">Drag to move, scroll or double-click to zoom.</p>
{:else}
  <p class="note empty">The car hasn't reported a parked position.</p>
{/if}

<style>
  .row {
    display: flex;
    gap: 6px;
    margin-top: 8px;
  }
  .row .btn {
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }
  .note {
    font-size: 11px;
    color: var(--tx3);
    margin-top: 8px;
  }
  .empty {
    font-size: 13px;
    color: var(--tx2);
    margin: 18px 0;
  }
</style>
