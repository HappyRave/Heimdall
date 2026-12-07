<script lang="ts">
  import { WEATHER_NAMES, type WeatherIconName } from '#lib/weather.ts';

  let { name, size = 14 }: { name: WeatherIconName; size?: number } = $props();

  // Masks need ids unique to each icon on the page.
  const id = $props.id();
  const CLOUD_LO = 'M10 20h7.5a3 3 0 0 0 .3-6a4.4 4.4 0 0 0-8.4-1A3.5 3.5 0 0 0 10 20z';
  const CLOUD_HI = 'M7.5 14.5h9.5a3.3 3.3 0 0 0 .3-6.6a4.8 4.8 0 0 0-9.2-1.1A3.85 3.85 0 0 0 7.5 14.5z';
</script>

<svg class="w" viewBox="0 0 24 24" width={size} height={size} role="img" aria-label={WEATHER_NAMES[name]}>
  <title>{WEATHER_NAMES[name]}</title>
  {#if name === 'clear-day'}
    <circle class="s" cx="12" cy="12" r="4" />
    <path class="s" d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6 7 7M17 17l1.4 1.4M5.6 18.4 7 17M17 7l1.4-1.4" />
  {:else if name === 'clear-night'}
    <path class="s" d="M18.5 14.6A7 7 0 0 1 9.4 5.5a7 7 0 1 0 9.1 9.1z" />
    <path class="s" d="M16.5 4.5v2M15.5 5.5h2" />
  {:else if name === 'partly-day' || name === 'partly-night' || name === 'cloudy'}
    <!-- Whatever sits behind the front cloud is cut away with a small gap around it. -->
    <mask id="{id}-m" maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24">
      <rect width="24" height="24" fill="white" />
      <path d={CLOUD_LO} fill="black" stroke="black" stroke-width="3.2" transform={name === 'cloudy' ? 'translate(-3.5 0)' : undefined} />
    </mask>
    {#if name === 'partly-day'}
      <g mask="url(#{id}-m)">
        <circle class="s" cx="9" cy="9" r="3" />
        <path class="s" d="M9 3v1.2M3 9h1.2M4.8 4.8l.9.9M13.2 4.8l-.9.9M4.8 13.2l.9-.9" />
      </g>
      <path d={CLOUD_LO} />
    {:else if name === 'partly-night'}
      <path class="s" mask="url(#{id}-m)" d="M12.6 10.4A4.6 4.6 0 0 1 7.1 4.9a4.6 4.6 0 1 0 5.5 5.5z" />
      <path d={CLOUD_LO} />
    {:else}
      <path class="back" mask="url(#{id}-m)" d="M9.6 9.2a4.2 4.2 0 0 1 8 .6 3 3 0 0 1 1.9 5.2" />
      <path d={CLOUD_LO} transform="translate(-3.5 0)" />
    {/if}
  {:else if name === 'fog'}
    <path d="M7 12.5h10a3 3 0 0 0 .1-6 4.5 4.5 0 0 0-8.6-.9A3.4 3.4 0 0 0 7 12.5z" />
    <path class="haze" d="M4 16h16M7 19.5h10" />
  {:else}
    <path d={CLOUD_HI} />
    {#if name === 'drizzle'}
      <path class="p dot" d="M9 18v.01M12.5 19.5v.01M16 18v.01M10.5 21.5v.01M14.5 21.5v.01" />
    {:else if name === 'rain'}
      <path class="p" d="M9 17.5l-1.2 3M12.8 17.5l-1.2 3M16.6 17.5l-1.2 3" />
    {:else if name === 'snow'}
      <path class="p flake" d="M8.5 17.5v2.4M7.3 18.7h2.4M15.5 17.5v2.4M14.3 18.7h2.4M12 20.2v2.4M10.8 21.4h2.4" />
    {:else}
      <path class="b" d="M12.8 15.5 10.6 19h3l-2 3.5" />
    {/if}
  {/if}
</svg>

<style>
  .w {
    stroke: currentColor;
    fill: none;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
    overflow: visible;
    flex: none;
  }
  .s,
  .b {
    stroke: var(--gold);
  }
  .p {
    stroke: var(--cold);
  }
  .dot {
    stroke-width: 2.2;
  }
  .flake {
    stroke-width: 1.3;
  }
  .back {
    opacity: 0.55;
  }
  .haze {
    opacity: 0.7;
  }
</style>
