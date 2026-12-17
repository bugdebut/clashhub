<script setup lang="ts">
// A picture of the program itself.
//
// The pictures live in the public folder, which GitHub Pages hands out under the
// prefix of the repository — so the address of a picture cannot be written as
// "/shots/x.png" in a page. It is put together here, from the prefix the site is
// served with, so the same page works on a local run and on the published one.
const props = defineProps<{
  name: string
  alt?: string
  caption?: string
  wide?: boolean
}>()

const base = useRuntimeConfig().app.baseURL
const src = computed(() => `${base}shots/${props.name}.png`)
</script>

<template>
  <figure class="my-6" style="max-width: 100%">
    <img
      :src="src"
      :alt="alt || caption || name"
      class="rounded-lg border border-default shadow-sm"
      style="display: block; width: 100%; max-width: 100%; height: auto"
      loading="lazy"
    >
    <figcaption
      v-if="caption"
      class="mt-2 text-center text-sm text-muted"
    >
      {{ caption }}
    </figcaption>
  </figure>
</template>
