<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref, watch } from 'vue';
import { mount, type Options } from './silk-background-core';

const props = defineProps<{ options?: Partial<Options> }>();
const host = ref<HTMLDivElement>();
let view: ReturnType<typeof mount> | undefined;
onMounted(() => { view = mount(host.value!, props.options); });
watch(() => props.options, options => view?.update(options ?? {}), { deep: true });
onBeforeUnmount(() => view?.destroy());
</script>

<template><div ref="host"></div></template>
