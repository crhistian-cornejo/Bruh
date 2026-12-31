<script lang="ts">
  import { onMount } from 'svelte';
  import { mount, type Options } from './silk-background-core';

  let { options = {} }: { options?: Partial<Options> } = $props();
  let host: HTMLDivElement = $state()!;
  let view: ReturnType<typeof mount> | undefined;
  onMount(() => {
    view = mount(host, options);
    return () => view?.destroy();
  });
  $effect(() => { view?.update(options); });
</script>

<div bind:this={host}></div>
