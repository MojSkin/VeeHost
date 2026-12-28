<script setup lang="ts">
import { useAttrs, useId } from 'vue';

import { cn } from '../../lib/cn';

defineOptions({ inheritAttrs: false });

const props = defineProps<{
    label: string;
    error?: string;
    hint?: string;
    id?: string;
    defaultValue?: string;
}>();

const attrs = useAttrs();
const generatedId = useId();
const inputId = props.id ?? generatedId;
const descriptionId = props.error ? `${inputId}-error` : props.hint ? `${inputId}-hint` : undefined;
</script>

<template>
    <div class="space-y-1.5">
        <label :for="inputId" class="block text-sm font-medium text-zinc-800">
            {{ label }}
        </label>
        <input
            v-bind="attrs"
            :id="inputId"
            :value="defaultValue"
            :aria-invalid="error ? true : undefined"
            :aria-describedby="descriptionId"
            :class="
                cn(
                    'block w-full rounded-lg border-0 bg-white px-3 py-2 text-sm text-zinc-900 shadow-xs ring-1 ring-zinc-300 ring-inset',
                    'placeholder:text-zinc-400 focus:ring-2 focus:ring-indigo-600 focus:ring-inset',
                    'focus-visible:outline-none disabled:bg-zinc-50 disabled:text-zinc-500',
                    error && 'ring-red-500 focus:ring-red-500',
                )
            "
        />
        <p v-if="error" :id="`${inputId}-error`" class="text-sm text-red-600">
            {{ error }}
        </p>
        <p v-else-if="hint" :id="`${inputId}-hint`" class="text-sm text-zinc-500">
            {{ hint }}
        </p>
    </div>
</template>
