<script setup lang="ts">
defineProps<{
    error: {
        status: number;
        message: string;
    };
}>();
</script>

<template>
    <div class="flex min-h-screen items-center justify-center bg-[#101b20] px-6 text-[#eff6f2]">
        <main class="text-center">
            <p class="text-7xl font-bold text-[#5ed6c0]">{{ error.status }}</p>
            <p class="mt-4 text-lg text-[#9eb1ad]">{{ error.message }}</p>
            <a
                href="/"
                class="mt-8 inline-flex items-center justify-center rounded-lg bg-[#5ed6c0] px-5 py-2.5 text-sm font-bold text-[#102522]"
            >
                بازگشت به خانه
            </a>
        </main>
    </div>
</template>

<style>
body {
    font-family: Shabnam, Tahoma, sans-serif;
}
</style>
