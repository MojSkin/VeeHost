<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';
import { onMounted, ref } from 'vue';

type Action = { label: string; href: string; variant?: string };
type Card = { label: string; value: string; note: string };
type Stack = { name: string; status: string };
type TrustItem = { strong: string; label: string };
type FeatureItem = { icon: string; title: string; description: string };
type Plan = {
    name: string;
    label: string;
    desc: string;
    price: number;
    storage: string;
    traffic: string;
    features: string[];
};
type Step = { symbol: string; title: string; description: string; code: string };
type ProcessStep = { number: string; title: string; description: string };
type NavLink = { href: string; label: string };

const props = defineProps<{
    brand: { name: string; tagline: string };
    nav: { links: NavLink[]; login: string };
    hero: {
        eyebrow: string;
        title: string;
        highlight: string;
        titleSuffix: string;
        copy: string;
        actions: Action[];
        meta: string[];
    };
    console: { title: string; status: string; cards: Card[]; stack: Stack[] };
    trustItems: TrustItem[];
    features: { eyebrow: string; title: string; highlight: string; description: string; items: FeatureItem[] };
    architecture: { steps: Step[] };
    plans: {
        eyebrow: string;
        title: string;
        highlight: string;
        description: string;
        categories: { key: string; label: string }[];
        periods: { value: number; label: string }[];
        discounts: Record<string, number>;
        periodLabels: Record<string, string>;
        items: Record<string, Plan[]>;
        note: string;
    };
    veepanel: {
        label: string;
        title: string;
        highlight: string;
        titleSuffix: string;
        description: string;
        actions: Action[];
        previewTitle: string;
        previewStatus: string;
        previewItems: string[];
    };
    process: { eyebrow: string; title: string; highlight: string; steps: ProcessStep[] };
    contact: { eyebrow: string; title: string; description: string; email: string; button: string };
    footer: { links: NavLink[]; copyright: string };
    laravelVersion: string;
}>();

const theme = ref('dark');
const menuOpen = ref(false);
const selectedCategory = ref(props.plans.categories[0]?.key ?? 'static');
const selectedPeriod = ref(props.plans.periods[0]?.value ?? 1);
const activeStep = ref(0);

function formatPrice(value: number) {
    return new Intl.NumberFormat('fa-IR').format(Math.round(value));
}

const currentPlans = () => props.plans.items[selectedCategory.value] ?? [];
const discount = () => props.plans.discounts[String(selectedPeriod.value)] ?? 0;
const periodLabel = () => props.plans.periodLabels[String(selectedPeriod.value)] ?? '';

function setCategory(key: string) {
    selectedCategory.value = key;
}

function setPeriod(value: number) {
    selectedPeriod.value = value;
}

function toggleTheme() {
    theme.value = theme.value === 'dark' ? 'light' : 'dark';
    if (typeof document !== 'undefined') {
        document.documentElement.dataset.theme = theme.value;
    }
}

function toggleMenu() {
    menuOpen.value = !menuOpen.value;
}

onMounted(() => {
    if (typeof document !== 'undefined') {
        document.documentElement.dataset.theme = theme.value;
        document.documentElement.dir = 'rtl';
        document.documentElement.lang = 'fa';
    }
    const steps = [...document.querySelectorAll('.arch-step')];
    const visualSymbol = document.getElementById('visualSymbol');
    const visualTitle = document.getElementById('visualTitle');
    const visualDescription = document.getElementById('visualDescription');
    const visualCode = document.getElementById('visualCode');
    const visualIndex = document.getElementById('visualIndex');

    function activateStep(index: number) {
        const item = props.architecture.steps[index];
        if (!item) return;
        activeStep.value = index;
        steps.forEach((step, i) => step.classList.toggle('active', i === index));
        if (visualSymbol) visualSymbol.textContent = item.symbol;
        if (visualTitle) visualTitle.textContent = item.title;
        if (visualDescription) visualDescription.textContent = item.description;
        if (visualCode) visualCode.textContent = item.code;
        if (visualIndex) visualIndex.textContent = `LAYER ${String(index + 1).padStart(2, '0')} / 08`;
    }

    const observer = new IntersectionObserver(
        (entries) => {
            const visible = entries
                .filter((entry) => entry.isIntersecting)
                .sort((a, b) => b.intersectionRatio - a.intersectionRatio);
            if (visible.length) {
                activateStep(Number((visible[0].target as HTMLElement).dataset.step));
            }
        },
        { root: null, rootMargin: '-35% 0px -35% 0px', threshold: [0, 0.2, 0.5, 0.8, 1] },
    );
    steps.forEach((step) => observer.observe(step));
    if (steps.length) activateStep(0);
});
</script>

<template>
    <Head :title="brand.name" />
    <div
        class="min-h-screen bg-[#0b1220] text-[#f5f1e8]"
        dir="rtl"
        lang="fa"
        style="font-family: Shabnam, Tahoma, sans-serif"
    >
        <!-- Header -->
        <header class="sticky top-0 z-50 border-b border-[#2a3140] bg-[#0b1220]/85 backdrop-blur-xl">
            <div class="mx-auto flex h-[76px] w-full max-w-[1160px] items-center justify-between gap-5 px-5">
                <a href="#home" class="flex items-center gap-2.5 text-xl font-bold tracking-tight" aria-label="VeeHost">
                    <span
                        class="grid size-9 place-items-center rounded-xl bg-[#d4af37] text-lg font-black text-[#102522] -skew-x-6"
                        >V</span
                    >
                    <span
                        >{{ brand.name
                        }}<small class="block text-[9px] tracking-[1.6px] text-[#a8a39a]">{{
                            brand.tagline
                        }}</small></span
                    >
                </a>
                <nav class="hidden items-center gap-7 text-sm text-[#a8a39a] md:flex">
                    <a
                        v-for="link in nav.links"
                        :key="link.href"
                        :href="link.href"
                        class="transition-colors hover:text-[#d4af37]"
                        >{{ link.label }}</a
                    >
                </nav>
                <div class="flex items-center gap-2.5">
                    <button
                        class="grid size-10 place-items-center rounded-xl border border-[#2a3140] bg-[#141a28] text-[#f5f1e8]"
                        aria-label="تغییر تم"
                        @click="toggleTheme"
                    >
                        ☼
                    </button>
                    <a
                        href="#login"
                        class="hidden rounded-xl border border-[#2a3140] px-3.5 py-2 text-sm font-medium text-[#f5f1e8] transition-colors hover:border-[#d4af37] hover:text-[#d4af37] md:inline-flex"
                        >{{ nav.login }}</a
                    >
                    <button
                        class="grid size-10 place-items-center rounded-xl border border-[#2a3140] bg-[#141a28] text-[#f5f1e8] md:hidden"
                        aria-label="منو"
                        @click="toggleMenu"
                    >
                        ☰
                    </button>
                </div>
            </div>
            <nav v-if="menuOpen" class="border-t border-[#2a3140] bg-[#141a28] px-5 py-4 md:hidden">
                <a
                    v-for="link in nav.links"
                    :key="link.href"
                    :href="link.href"
                    class="block py-2 text-sm text-[#a8a39a] hover:text-[#d4af37]"
                    >{{ link.label }}</a
                >
            </nav>
        </header>

        <main>
            <!-- Hero -->
            <section id="home" class="relative overflow-hidden px-5 py-20 md:py-[90px]">
                <div
                    class="pointer-events-none absolute -start-24 -top-60 size-[520px] rounded-full bg-[#d4af37] opacity-[0.06] blur-[90px]"
                />
                <div class="mx-auto grid w-full max-w-[1160px] items-center gap-12 md:grid-cols-2 md:gap-16">
                    <div>
                        <span class="inline-flex items-center gap-2 text-sm font-bold text-[#d4af37]"
                            ><span class="size-1.5 rounded-full bg-[#d4af37] shadow-[0_0_15px_#d4af37]" />{{
                                hero.eyebrow
                            }}</span
                        >
                        <h1 class="mt-5 text-4xl font-bold leading-[1.35] tracking-tight md:text-6xl">
                            {{ hero.title }}<span class="text-[#d4af37]">{{ hero.highlight }}</span
                            >{{ hero.titleSuffix }}
                        </h1>
                        <p class="mt-4 max-w-[540px] text-base text-[#a8a39a]">{{ hero.copy }}</p>
                        <div class="mt-7 flex flex-wrap gap-3">
                            <a
                                v-for="action in hero.actions"
                                :key="action.label"
                                :href="action.href"
                                class="inline-flex items-center justify-center gap-2 rounded-xl px-5 py-3 text-sm font-bold transition-transform hover:-translate-y-0.5"
                                :class="
                                    action.variant === 'primary'
                                        ? 'bg-[#d4af37] text-[#102522]'
                                        : 'border border-[#2a3140] text-[#f5f1e8]'
                                "
                            >
                                {{ action.label }}
                            </a>
                        </div>
                        <div class="mt-8 flex flex-wrap gap-5 text-xs text-[#a8a39a]">
                            <span v-for="m in hero.meta" :key="m" class="flex items-center gap-1.5"
                                ><b class="font-black text-[#d4af37]">✓</b>{{ m }}</span
                            >
                        </div>
                    </div>
                    <div class="rounded-3xl border border-[#2a3140] bg-[#141a28] p-5 shadow-2xl md:rotate-y-[-3deg]">
                        <div class="flex items-center justify-between border-b border-[#2a3140] pb-3.5">
                            <div class="flex gap-1.5">
                                <i class="size-2 rounded-full bg-[#a8a39a] opacity-60" /><i
                                    class="size-2 rounded-full bg-[#a8a39a] opacity-60"
                                /><i class="size-2 rounded-full bg-[#a8a39a] opacity-60" />
                            </div>
                            <div class="text-sm font-bold">{{ props.console.title }}</div>
                            <div class="flex items-center gap-1.5 text-xs text-[#d4af37]">
                                <span class="size-1.5 rounded-full bg-[#d4af37]" />{{ props.console.status }}
                            </div>
                        </div>
                        <div class="my-5 grid grid-cols-2 gap-3">
                            <div
                                v-for="card in props.console.cards"
                                :key="card.label"
                                class="rounded-2xl bg-[#1c2436] p-4"
                            >
                                <small class="block text-xs text-[#a8a39a]">{{ card.label }}</small>
                                <strong class="mt-1 block text-xl">{{ card.value }}</strong>
                                <em class="text-[10px] not-italic text-[#d4af37]">{{ card.note }}</em>
                            </div>
                        </div>
                        <div class="grid gap-2">
                            <div
                                v-for="s in props.console.stack"
                                :key="s.name"
                                class="flex items-center justify-between rounded-xl bg-[#1c2436] px-3.5 py-2.5 text-xs"
                            >
                                <span>{{ s.name }}</span><span class="text-[10px] text-[#d4af37]">{{ s.status }}</span>
                            </div>
                        </div>
                    </div>
                </div>
            </section>

            <!-- Trust -->
            <div class="border-y border-[#2a3140] py-5">
                <div class="mx-auto flex w-full max-w-[1160px] flex-wrap items-center justify-between gap-4 px-5">
                    <span v-for="t in trustItems" :key="t.strong" class="text-xs text-[#a8a39a]"
                        ><strong class="text-sm text-[#f5f1e8]">{{ t.strong }}</strong> {{ t.label }}</span
                    >
                </div>
            </div>

            <!-- Features -->
            <section id="features" class="px-5 py-24">
                <div class="mx-auto w-full max-w-[1160px]">
                    <div class="mb-10 max-w-[650px]">
                        <span class="inline-flex items-center gap-2 text-sm font-bold text-[#d4af37]"
                            ><span class="size-1.5 rounded-full bg-[#d4af37] shadow-[0_0_15px_#d4af37]" />{{
                                features.eyebrow
                            }}</span
                        >
                        <h2 class="mt-3 text-3xl font-bold leading-[1.45] md:text-4xl">
                            {{ features.title }}<span class="text-[#d4af37]">{{ features.highlight }}</span>
                        </h2>
                        <p class="mt-3 text-[#a8a39a]">{{ features.description }}</p>
                    </div>
                    <div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                        <article
                            v-for="f in features.items"
                            :key="f.title"
                            class="min-h-[190px] rounded-2xl border border-[#2a3140] bg-[#141a28] p-6 transition-transform hover:-translate-y-1.5 hover:border-[#d4af37]"
                        >
                            <div
                                class="mb-4 grid size-11 place-items-center rounded-xl bg-[#2a2414] text-lg font-bold text-[#d4af37]"
                            >
                                {{ f.icon }}
                            </div>
                            <h3 class="mb-1.5 text-base font-bold">{{ f.title }}</h3>
                            <p class="text-xs text-[#a8a39a]">{{ f.description }}</p>
                        </article>
                    </div>
                </div>
            </section>

            <!-- Architecture -->
            <section id="architecture" class="border-y border-[#2a3140] bg-[#141a28] px-5 py-24">
                <div class="mx-auto grid w-full max-w-[1160px] gap-12 lg:grid-cols-[0.9fr_1.1fr]">
                    <div class="lg:sticky lg:top-[105px]">
                        <div
                            class="min-h-[430px] overflow-hidden rounded-3xl border border-[#2a3140] bg-[#0b1220] p-5 shadow-2xl"
                        >
                            <div class="flex items-center justify-between border-b border-[#2a3140] pb-3.5">
                                <small class="text-[10px] text-[#a8a39a]">VeeHost / Architecture</small>
                                <small id="visualIndex" class="text-[10px] text-[#a8a39a]">LAYER 01 / 08</small>
                            </div>
                            <div class="grid min-h-[340px] place-items-center">
                                <div class="w-full text-center">
                                    <div
                                        id="visualSymbol"
                                        class="mx-auto mb-5 grid size-[125px] place-items-center rounded-3xl border border-[#d4af37] bg-[#2a2414] text-4xl font-bold text-[#d4af37] shadow-[0_0_55px_rgba(212,175,55,0.15)]"
                                    >
                                        {{ architecture.steps[0]?.symbol }}
                                    </div>
                                    <h3 id="visualTitle" class="text-xl font-bold">
                                        {{ architecture.steps[0]?.title }}
                                    </h3>
                                    <p id="visualDescription" class="mx-auto mt-2 max-w-[300px] text-xs text-[#a8a39a]">
                                        {{ architecture.steps[0]?.description }}
                                    </p>
                                    <div
                                        id="visualCode"
                                        class="mt-5 rounded-xl border border-[#2a3140] bg-[#141a28] p-3 text-left font-mono text-[11px] leading-[1.8] text-[#d4af37]"
                                        dir="ltr"
                                    >
                                        {{ architecture.steps[0]?.code }}
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>
                    <div class="grid gap-0">
                        <div
                            v-for="(s, i) in architecture.steps"
                            :key="s.title"
                            class="arch-step min-h-[350px] border-s-2 border-[#2a3140] px-6 py-10 opacity-40 transition-opacity"
                            :class="{ active: i === activeStep, '!opacity-100 !border-[#d4af37]': i === activeStep }"
                            :data-step="i"
                        >
                            <div class="text-xs font-bold text-[#d4af37]">
                                LAYER {{ String(i + 1).padStart(2, '0') }}
                            </div>
                            <h3 class="my-2.5 text-2xl font-bold">{{ s.title }}</h3>
                            <p class="max-w-[460px] text-sm text-[#a8a39a]">{{ s.description }}</p>
                            <div class="mt-5 flex flex-wrap gap-2">
                                <span
                                    class="rounded-lg border border-[#2a3140] bg-[#1c2436] px-2.5 py-1 text-[10px] text-[#a8a39a]"
                                    >{{ s.symbol }}</span
                                >
                            </div>
                        </div>
                    </div>
                </div>
            </section>

            <!-- Plans -->
            <section id="plans" class="px-5 py-24">
                <div class="mx-auto w-full max-w-[1160px]">
                    <div class="mb-10 max-w-[650px]">
                        <span class="inline-flex items-center gap-2 text-sm font-bold text-[#d4af37]"
                            ><span class="size-1.5 rounded-full bg-[#d4af37] shadow-[0_0_15px_#d4af37]" />{{
                                plans.eyebrow
                            }}</span
                        >
                        <h2 class="mt-3 text-3xl font-bold leading-[1.45] md:text-4xl">
                            {{ plans.title }}<span class="text-[#d4af37]">{{ plans.highlight }}</span>
                        </h2>
                        <p class="mt-3 text-[#a8a39a]">{{ plans.description }}</p>
                    </div>
                    <div class="mb-6 flex flex-wrap items-center justify-between gap-5">
                        <div class="flex flex-wrap gap-2">
                            <button
                                v-for="c in plans.categories"
                                :key="c.key"
                                class="rounded-xl border px-4 py-2.5 text-xs transition-colors"
                                :class="
                                    selectedCategory === c.key
                                        ? 'border-[#d4af37] bg-[#2a2414] text-[#d4af37]'
                                        : 'border-[#2a3140] bg-[#141a28] text-[#a8a39a]'
                                "
                                @click="setCategory(c.key)"
                            >
                                {{ c.label }}
                            </button>
                        </div>
                        <div class="flex flex-wrap gap-2">
                            <button
                                v-for="p in plans.periods"
                                :key="p.value"
                                class="rounded-xl border px-4 py-2.5 text-xs transition-colors"
                                :class="
                                    selectedPeriod === p.value
                                        ? 'border-[#d4af37] bg-[#2a2414] text-[#d4af37]'
                                        : 'border-[#2a3140] bg-[#141a28] text-[#a8a39a]'
                                "
                                @click="setPeriod(p.value)"
                            >
                                {{ p.label }}
                            </button>
                        </div>
                    </div>
                    <div class="grid gap-4 md:grid-cols-3">
                        <article
                            v-for="(plan, index) in currentPlans()"
                            :key="plan.name"
                            class="relative overflow-hidden rounded-2xl border bg-[#141a28] p-6"
                            :class="index === 1 ? 'border-[#d4af37]' : 'border-[#2a3140]'"
                        >
                            <span v-if="index === 1" class="absolute inset-x-0 top-0 h-0.5 bg-[#d4af37]" />
                            <span class="text-xs text-[#a8a39a]">{{ plan.label }}</span>
                            <h3 class="mt-2 text-xl font-bold">{{ plan.name }}</h3>
                            <p class="mt-1 min-h-[44px] text-xs text-[#a8a39a]">{{ plan.desc }}</p>
                            <div class="my-5 flex items-baseline gap-1.5">
                                <strong class="text-3xl tracking-tight">{{
                                    formatPrice((plan.price * selectedPeriod * (1 - discount())) / selectedPeriod)
                                }}</strong>
                                <span class="text-xs text-[#a8a39a]">تومان / ماه</span>
                            </div>
                            <div class="text-[11px] text-[#a8a39a]">
                                مبلغ دوره {{ periodLabel() }}:
                                <strong class="text-[#f5f1e8]"
                                    >{{ formatPrice(plan.price * selectedPeriod * (1 - discount())) }} تومان</strong
                                >
                            </div>
                            <ul class="my-5 grid gap-2.5">
                                <li class="flex gap-2 text-xs text-[#a8a39a]">
                                    <span class="text-[#d4af37]">✓</span>{{ plan.storage }} فضای ذخیره‌سازی
                                </li>
                                <li class="flex gap-2 text-xs text-[#a8a39a]">
                                    <span class="text-[#d4af37]">✓</span>{{ plan.traffic }} ترافیک نمونه
                                </li>
                                <li v-for="f in plan.features" :key="f" class="flex gap-2 text-xs text-[#a8a39a]">
                                    <span class="text-[#d4af37]">✓</span>{{ f }}
                                </li>
                            </ul>
                            <a
                                href="#contact"
                                class="inline-flex w-full items-center justify-center rounded-xl px-4 py-2.5 text-sm font-bold"
                                :class="
                                    index === 1
                                        ? 'bg-[#d4af37] text-[#102522]'
                                        : 'border border-[#2a3140] text-[#f5f1e8]'
                                "
                                >انتخاب این پلن</a
                            >
                        </article>
                    </div>
                    <p class="mt-4 text-[11px] text-[#a8a39a]">{{ plans.note }}</p>
                </div>
            </section>

            <!-- VeePanel -->
            <section id="veepanel" class="px-5 py-24">
                <div class="mx-auto w-full max-w-[1160px]">
                    <div
                        class="grid items-center gap-10 overflow-hidden rounded-3xl border border-[#2a3140] bg-gradient-to-br from-[#1c2436] to-[#141a28] p-8 md:grid-cols-2 md:p-12"
                    >
                        <div>
                            <span
                                class="inline-flex rounded-lg bg-[#d4af37]/15 px-3 py-1.5 text-xs font-bold text-[#d4af37]"
                                >{{ veepanel.label }}</span
                            >
                            <h2 class="mt-4 text-3xl font-bold leading-[1.5] md:text-4xl">
                                {{ veepanel.title }}<br /><span class="text-[#d4af37]">{{ veepanel.highlight }}</span
                                >{{ veepanel.titleSuffix }}
                            </h2>
                            <p class="mt-3 text-sm text-[#a8a39a]">{{ veepanel.description }}</p>
                            <div class="mt-6 flex flex-wrap gap-3">
                                <a
                                    v-for="action in veepanel.actions"
                                    :key="action.label"
                                    :href="action.href"
                                    class="inline-flex items-center justify-center gap-2 rounded-xl px-5 py-3 text-sm font-bold transition-transform hover:-translate-y-0.5"
                                    :class="
                                        action.variant === 'primary'
                                            ? 'bg-[#d4af37] text-[#102522]'
                                            : 'border border-[#2a3140] text-[#f5f1e8]'
                                    "
                                >
                                    {{ action.label }}
                                </a>
                            </div>
                        </div>
                        <div class="rotate-[-2deg] rounded-2xl border border-[#2a3140] bg-[#0b1220] p-4 shadow-2xl">
                            <div class="flex items-center justify-between border-b border-[#2a3140] pb-3 text-xs">
                                <strong>{{ veepanel.previewTitle }}</strong
                                ><span class="text-[#d4af37]">{{ veepanel.previewStatus }}</span>
                            </div>
                            <div class="mt-3 grid grid-cols-[70px_1fr] gap-2.5 min-h-[190px]">
                                <div class="rounded-xl bg-[#1c2436]" />
                                <div class="grid grid-rows-[45px_1fr] gap-2.5">
                                    <div class="rounded-xl bg-[#1c2436] p-2.5 text-xs">
                                        {{ veepanel.previewItems[0] }}
                                    </div>
                                    <div class="grid grid-cols-2 gap-2">
                                        <div
                                            v-for="item in veepanel.previewItems.slice(1)"
                                            :key="item"
                                            class="min-h-[60px] rounded-xl bg-[#1c2436] p-2.5 text-xs"
                                        >
                                            {{ item }}
                                        </div>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>
                </div>
            </section>

            <!-- Process -->
            <section class="px-5 py-24">
                <div class="mx-auto w-full max-w-[1160px]">
                    <div class="mb-10 max-w-[650px]">
                        <span class="inline-flex items-center gap-2 text-sm font-bold text-[#d4af37]"
                            ><span class="size-1.5 rounded-full bg-[#d4af37] shadow-[0_0_15px_#d4af37]" />{{
                                process.eyebrow
                            }}</span
                        >
                        <h2 class="mt-3 text-3xl font-bold leading-[1.45] md:text-4xl">
                            {{ process.title }}<span class="text-[#d4af37]">{{ process.highlight }}</span>
                        </h2>
                    </div>
                    <div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                        <article v-for="s in process.steps" :key="s.number" class="border-t border-[#2a3140] pt-5">
                            <strong class="text-xs text-[#d4af37]">{{ s.number }}</strong>
                            <h3 class="mt-2.5 text-base font-bold">{{ s.title }}</h3>
                            <p class="mt-1.5 text-xs text-[#a8a39a]">{{ s.description }}</p>
                        </article>
                    </div>
                </div>
            </section>

            <!-- Contact -->
            <section id="contact" class="px-5 py-24">
                <div class="mx-auto w-full max-w-[1160px]">
                    <div class="rounded-3xl border border-[#d4af37]/35 bg-[#2a2414] p-12 text-center md:p-16">
                        <span class="inline-flex items-center gap-2 text-sm font-bold text-[#d4af37]"
                            ><span class="size-1.5 rounded-full bg-[#d4af37] shadow-[0_0_15px_#d4af37]" />{{
                                contact.eyebrow
                            }}</span
                        >
                        <h2 class="mt-3 text-3xl font-bold md:text-4xl">{{ contact.title }}</h2>
                        <p class="mx-auto mt-3 max-w-[600px] text-[#a8a39a]">{{ contact.description }}</p>
                        <a
                            :href="`mailto:${contact.email}`"
                            class="mt-6 inline-flex items-center justify-center rounded-xl bg-[#d4af37] px-5 py-3 text-sm font-bold text-[#102522]"
                            >{{ contact.button }}</a
                        >
                    </div>
                </div>
            </section>
        </main>

        <footer class="mt-24 border-t border-[#2a3140] px-5 pt-9 pb-24 md:pb-9">
            <div class="mx-auto flex w-full max-w-[1160px] flex-wrap items-center justify-between gap-5">
                <a href="#home" class="flex items-center gap-2.5 text-lg font-bold tracking-tight">
                    <span
                        class="grid size-9 place-items-center rounded-xl bg-[#d4af37] text-lg font-black text-[#102522] -skew-x-6"
                        >V</span
                    >
                    <span
                        >{{ brand.name
                        }}<small class="block text-[9px] tracking-[1.6px] text-[#a8a39a]">{{
                            brand.tagline
                        }}</small></span
                    >
                </a>
                <div class="flex flex-wrap gap-5 text-xs text-[#a8a39a]">
                    <a v-for="link in footer.links" :key="link.href" :href="link.href" class="hover:text-[#d4af37]">{{
                        link.label
                    }}</a>
                </div>
                <span class="text-[11px] text-[#a8a39a]">{{ footer.copyright }}</span>
            </div>
        </footer>

        <nav
            class="fixed inset-x-3 bottom-2.5 z-40 flex justify-around rounded-2xl border border-[#2a3140] bg-[#141a28]/95 p-2 shadow-2xl backdrop-blur md:hidden"
            aria-label="ناوبری موبایل"
        >
            <a class="grid min-w-[50px] justify-items-center gap-0.5 text-[9px] text-[#a8a39a]" href="#home"
                ><span class="text-lg">⌂</span>خانه</a
            >
            <a class="grid min-w-[50px] justify-items-center gap-0.5 text-[9px] text-[#a8a39a]" href="#features"
                ><span class="text-lg">▦</span>امکانات</a
            >
            <a class="grid min-w-[50px] justify-items-center gap-0.5 text-[9px] text-[#a8a39a]" href="#plans"
                ><span class="text-lg">◫</span>پلن‌ها</a
            >
            <a class="grid min-w-[50px] justify-items-center gap-0.5 text-[9px] text-[#d4af37]" href="#veepanel"
                ><span class="text-lg">V</span>VeePanel</a
            >
        </nav>
    </div>
</template>

<style>
.landing-font {
    font-family: Shabnam, Tahoma, sans-serif;
}
</style>
