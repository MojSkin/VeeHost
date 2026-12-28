<script setup lang="ts">
defineProps<{
    title: string;
    description?: string;
}>();
</script>

<template>
    <div class="flex flex-col items-center justify-center gap-2 px-6 py-14 text-center">
        <p class="text-sm font-semibold text-zinc-900">{{ title }}</p>
        <p v-if="description" class="max-w-sm text-sm text-zinc-500">{{ description }}</p>
        <div v-if="$slots.action" class="mt-2">
            <slot name="action" />
        </div>
    </div>
</template>
