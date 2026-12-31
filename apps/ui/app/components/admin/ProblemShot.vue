<script setup lang="ts">
// Снимок экрана из сообщения: маленький в списке, по нажатию — целиком в новой вкладке
const props = defineProps<{ id: string }>()
const bridge = useBridge()
const { t } = useScopedI18n('pages.admin.problems')
const src = ref<string | null>(null)
let gone = false

onMounted(async () => {
  const url = await bridge.admin.problemShot(props.id).catch(() => null)
  if (gone && url) URL.revokeObjectURL(url)
  else src.value = url
})
onBeforeUnmount(() => {
  gone = true
  if (src.value) URL.revokeObjectURL(src.value)
})
</script>

<template>
  <a v-if="src" class="ps" :href="src" target="_blank" rel="noopener"><img :src="src" :alt="t('shot')"></a>
</template>

<style scoped>
.ps { display: inline-block; margin-top: 10px; border-radius: var(--r-2); }
.ps img { display: block; max-width: 200px; max-height: 140px; border-radius: inherit; box-shadow: 0 0 0 1px var(--hair); }
</style>
