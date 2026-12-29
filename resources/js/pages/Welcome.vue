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
    }
    // architecture observer
    const steps = [...document.querySelectorAll('.step')];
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
    <div class="landing" dir="rtl" lang="fa">
        <header class="header">
            <div class="container nav">
                <a class="brand" href="#home" :aria-label="brand.name">
                    <span class="brand-mark">V</span>
                    <span>{{ brand.name }}<small>{{ brand.tagline }}</small></span>
                </a>
                <nav class="nav-links" :class="{ open: menuOpen }">
                    <a v-for="link in nav.links" :key="link.href" :href="link.href">{{ link.label }}</a>
                </nav>
                <div class="nav-actions">
                    <button class="icon-btn" aria-label="تغییر تم" @click="toggleTheme">☼</button>
                    <a class="btn btn-outline btn-sm login" href="#login">{{ nav.login }}</a>
                    <button class="icon-btn menu-btn" aria-label="منو" @click="toggleMenu">☰</button>
                </div>
            </div>
        </header>

        <main>
            <section class="hero" id="home">
                <div class="container hero-grid">
                    <div>
                        <span class="eyebrow">{{ hero.eyebrow }}</span>
                        <h1>{{ hero.title }}<span>{{ hero.highlight }}</span>{{ hero.titleSuffix }}</h1>
                        <p class="hero-copy">{{ hero.copy }}</p>
                        <div class="hero-actions">
                            <a
                                v-for="action in hero.actions"
                                :key="action.label"
                                :href="action.href"
                                class="btn"
                                :class="action.variant === 'primary' ? 'btn-primary' : 'btn-outline'"
                            >
                                {{ action.label }}
                            </a>
                        </div>
                        <div class="hero-meta">
                            <span v-for="m in hero.meta" :key="m"><b class="check">✓</b> {{ m }}</span>
                        </div>
                    </div>
                    <div class="console">
                        <div class="console-top">
                            <div class="dots"><i></i><i></i><i></i></div>
                            <div class="console-title">{{ props.console.title }}</div>
                            <div class="live">{{ props.console.status }}</div>
                        </div>
                        <div class="server-status">
                            <div v-for="card in props.console.cards" :key="card.label" class="status-card">
                                <small>{{ card.label }}</small>
                                <strong>{{ card.value }}</strong>
                                <em>{{ card.note }}</em>
                            </div>
                        </div>
                        <div class="stack-list">
                            <div v-for="s in props.console.stack" :key="s.name" class="stack-item">
                                <span>{{ s.name }}</span><span>{{ s.status }}</span>
                            </div>
                        </div>
                    </div>
                </div>
            </section>

            <div class="trust-strip">
                <div class="container trust-items">
                    <span v-for="t in trustItems" :key="t.strong"><strong>{{ t.strong }}</strong> {{ t.label }}</span>
                </div>
            </div>

            <section class="section" id="features">
                <div class="container">
                    <div class="section-head">
                        <span class="eyebrow">{{ features.eyebrow }}</span>
                        <h2>{{ features.title }}<span class="accent">{{ features.highlight }}</span></h2>
                        <p>{{ features.description }}</p>
                    </div>
                    <div class="feature-grid">
                        <article v-for="f in features.items" :key="f.title" class="feature-card">
                            <div class="feature-icon">{{ f.icon }}</div>
                            <h3>{{ f.title }}</h3>
                            <p>{{ f.description }}</p>
                        </article>
                    </div>
                </div>
            </section>

            <section class="section" id="architecture">
                <div class="container architecture-layout">
                    <div class="architecture-visual">
                        <div class="visual-window">
                            <div class="visual-head">
                                <small>VeeHost / Architecture</small>
                                <small id="visualIndex">LAYER 01 / 08</small>
                            </div>
                            <div class="visual-stage">
                                <div class="visual-content">
                                    <div class="visual-symbol" id="visualSymbol">
                                        {{ architecture.steps[0]?.symbol }}
                                    </div>
                                    <h3 id="visualTitle">{{ architecture.steps[0]?.title }}</h3>
                                    <p id="visualDescription">{{ architecture.steps[0]?.description }}</p>
                                    <div class="visual-code" id="visualCode">{{ architecture.steps[0]?.code }}</div>
                                </div>
                            </div>
                        </div>
                    </div>
                    <div class="steps">
                        <div
                            v-for="(s, i) in architecture.steps"
                            :key="s.title"
                            class="step"
                            :class="{ active: i === activeStep }"
                            :data-step="i"
                        >
                            <div class="step-number">LAYER {{ String(i + 1).padStart(2, '0') }}</div>
                            <h3>{{ s.title }}</h3>
                            <p>{{ s.description }}</p>
                            <div class="step-tags">
                                <span>{{ s.symbol }}</span>
                            </div>
                        </div>
                    </div>
                </div>
            </section>

            <section class="section plans-section" id="plans">
                <div class="container">
                    <div class="section-head">
                        <span class="eyebrow">{{ plans.eyebrow }}</span>
                        <h2>{{ plans.title }}<span class="accent">{{ plans.highlight }}</span></h2>
                        <p>{{ plans.description }}</p>
                    </div>
                    <div class="plan-controls">
                        <div class="tabs">
                            <button
                                v-for="c in plans.categories"
                                :key="c.key"
                                class="tab"
                                :class="{ active: selectedCategory === c.key }"
                                @click="setCategory(c.key)"
                            >
                                {{ c.label }}
                            </button>
                        </div>
                        <div class="periods">
                            <button
                                v-for="p in plans.periods"
                                :key="p.value"
                                class="period"
                                :class="{ active: selectedPeriod === p.value }"
                                @click="setPeriod(p.value)"
                            >
                                {{ p.label }}
                            </button>
                        </div>
                    </div>
                    <div class="plans-grid">
                        <article
                            v-for="(plan, index) in currentPlans()"
                            :key="plan.name"
                            class="plan-card"
                            :class="{ featured: index === 1 }"
                        >
                            <span class="plan-label">{{ plan.label }}</span>
                            <h3>{{ plan.name }}</h3>
                            <p class="plan-desc">{{ plan.desc }}</p>
                            <div class="price">
                                <strong>{{
                                    formatPrice((plan.price * selectedPeriod * (1 - discount())) / selectedPeriod)
                                }}</strong>
                                <span>تومان / ماه</span>
                            </div>
                            <div class="muted" style="font-size: 11px">
                                مبلغ دوره {{ periodLabel() }}:
                                <strong style="color: var(--text)"
                                    >{{ formatPrice(plan.price * selectedPeriod * (1 - discount())) }} تومان</strong
                                >
                            </div>
                            <ul>
                                <li>{{ plan.storage }} فضای ذخیره‌سازی</li>
                                <li>{{ plan.traffic }} ترافیک نمونه</li>
                                <li v-for="f in plan.features" :key="f">{{ f }}</li>
                            </ul>
                            <a class="btn" :class="index === 1 ? 'btn-primary' : 'btn-outline'" href="#contact"
                                >انتخاب این پلن</a
                            >
                        </article>
                    </div>
                    <p class="demo-note">{{ plans.note }}</p>
                </div>
            </section>

            <section class="section" id="veepanel">
                <div class="container">
                    <div class="veepanel-box">
                        <div>
                            <span class="value-label">{{ veepanel.label }}</span>
                            <h2>
                                {{ veepanel.title }}<br /><span class="accent">{{ veepanel.highlight }}</span
                                >{{ veepanel.titleSuffix }}
                            </h2>
                            <p>{{ veepanel.description }}</p>
                            <div class="hero-actions">
                                <a
                                    v-for="action in veepanel.actions"
                                    :key="action.label"
                                    :href="action.href"
                                    class="btn"
                                    :class="action.variant === 'primary' ? 'btn-primary' : 'btn-outline'"
                                >
                                    {{ action.label }}
                                </a>
                            </div>
                        </div>
                        <div class="panel-preview">
                            <div class="preview-bar">
                                <strong>{{ veepanel.previewTitle }}</strong
                                ><span class="accent">{{ veepanel.previewStatus }}</span>
                            </div>
                            <div class="preview-layout">
                                <div class="preview-sidebar"></div>
                                <div class="preview-main">
                                    <div class="preview-widget">{{ veepanel.previewItems[0] }}</div>
                                    <div class="preview-widgets">
                                        <div
                                            v-for="item in veepanel.previewItems.slice(1)"
                                            :key="item"
                                            class="preview-widget"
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

            <section class="section">
                <div class="container">
                    <div class="section-head">
                        <span class="eyebrow">{{ process.eyebrow }}</span>
                        <h2>{{ process.title }}<span class="accent">{{ process.highlight }}</span></h2>
                    </div>
                    <div class="process-grid">
                        <article v-for="s in process.steps" :key="s.number" class="process-card">
                            <strong>{{ s.number }}</strong>
                            <h3>{{ s.title }}</h3>
                            <p>{{ s.description }}</p>
                        </article>
                    </div>
                </div>
            </section>

            <section class="section" id="contact">
                <div class="container">
                    <div class="final-cta">
                        <span class="eyebrow">{{ contact.eyebrow }}</span>
                        <h2>{{ contact.title }}</h2>
                        <p>{{ contact.description }}</p>
                        <a :href="`mailto:${contact.email}`" class="btn btn-primary">{{ contact.button }}</a>
                    </div>
                </div>
            </section>
        </main>

        <footer>
            <div class="container footer-row">
                <a class="brand" href="#home"
                    ><span class="brand-mark">V</span><span>{{ brand.name }}<small>{{ brand.tagline }}</small></span></a
                >
                <div class="footer-links">
                    <a v-for="link in footer.links" :key="link.href" :href="link.href">{{ link.label }}</a>
                </div>
                <span class="muted" style="font-size: 11px">{{ footer.copyright }}</span>
            </div>
        </footer>

        <nav class="mobile-dock" aria-label="ناوبری موبایل">
            <a class="active" href="#home"><span>⌂</span>خانه</a>
            <a href="#features"><span>▦</span>امکانات</a>
            <a href="#plans"><span>◫</span>پلن‌ها</a>
            <a href="#veepanel"><span>V</span>VeePanel</a>
        </nav>
    </div>
</template>

<style>
/* landing styles copied from preview */
:root {
    color-scheme: dark;
    --bg: #0b1220;
    --surface: #141a28;
    --surface-2: #1c2436;
    --surface-3: #242d42;
    --text: #f5f1e8;
    --muted: #a8a39a;
    --line: #2a3140;
    --accent: #d4af37;
    --accent-dark: #2a2414;
    --gold: #e8c97a;
    --blue: #7aa2f7;
    --danger: #e48f8f;
    --radius: 22px;
    --shadow: 0 24px 70px rgba(0, 0, 0, 0.22);
    --container: 1160px;
}
[data-theme='light'] {
    color-scheme: light;
    --bg: #f6f3ec;
    --surface: #ffffff;
    --surface-2: #efeae0;
    --surface-3: #e5dfcf;
    --text: #1a1a22;
    --muted: #6b6558;
    --line: #ddd6c6;
    --accent: #a67c1f;
    --accent-dark: #f3e9cf;
    --gold: #8a6514;
    --blue: #3b5fa8;
    --shadow: 0 24px 70px rgba(25, 20, 10, 0.1);
}
.landing * {
    box-sizing: border-box;
}
.landing {
    margin: 0;
    background: var(--bg);
    color: var(--text);
    font-family: Shabnam, Tahoma, sans-serif;
    line-height: 1.8;
    transition:
        background 0.25s,
        color 0.25s;
}
.landing a {
    color: inherit;
    text-decoration: none;
}
.landing button {
    cursor: pointer;
    font: inherit;
}
.landing .container {
    width: min(var(--container), calc(100% - 40px));
    margin-inline: auto;
}
.landing .muted {
    color: var(--muted);
}
.landing .accent {
    color: var(--accent);
}
.landing .eyebrow {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    color: var(--accent);
    font-size: 13px;
    font-weight: 700;
}
.landing .eyebrow::before {
    content: '';
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
    box-shadow: 0 0 15px var(--accent);
}
.landing .section {
    padding: 105px 0;
}
.landing .section-head {
    max-width: 650px;
    margin-bottom: 42px;
}
.landing .section-head h2 {
    font-size: clamp(28px, 4vw, 43px);
    line-height: 1.45;
    margin: 12px 0;
}
.landing .section-head p {
    color: var(--muted);
    margin: 0;
}
.landing .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 9px;
    border: 1px solid transparent;
    border-radius: 13px;
    padding: 12px 20px;
    font-weight: 700;
    transition: 0.2s;
}
.landing .btn:hover {
    transform: translateY(-2px);
}
.landing .btn-primary {
    background: var(--accent);
    color: #102522;
}
.landing .btn-outline {
    border-color: var(--line);
    color: var(--text);
    background: transparent;
}
.landing .btn-sm {
    padding: 9px 14px;
    font-size: 13px;
}
.landing .header {
    height: 76px;
    position: sticky;
    top: 0;
    z-index: 100;
    background: color-mix(in srgb, var(--bg) 88%, transparent);
    backdrop-filter: blur(18px);
    border-bottom: 1px solid var(--line);
}
.landing .nav {
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
}
.landing .brand {
    display: flex;
    align-items: center;
    gap: 11px;
    font-weight: 800;
    font-size: 23px;
    letter-spacing: -0.8px;
}
.landing .brand-mark {
    width: 37px;
    height: 37px;
    display: grid;
    place-items: center;
    border-radius: 12px;
    background: var(--accent);
    color: #102522;
    font-size: 22px;
    font-weight: 900;
    transform: skew(-5deg);
}
.landing .brand small {
    display: block;
    font-size: 9px;
    color: var(--muted);
    letter-spacing: 1.6px;
    line-height: 1;
}
.landing .nav-links {
    display: flex;
    align-items: center;
    gap: 28px;
    font-size: 13px;
    color: var(--muted);
}
.landing .nav-links a:hover {
    color: var(--accent);
}
.landing .nav-actions {
    display: flex;
    align-items: center;
    gap: 10px;
}
.landing .icon-btn {
    width: 40px;
    height: 40px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--surface);
    color: var(--text);
}
.landing .menu-btn {
    display: none;
}
.landing .hero {
    padding: 90px 0 75px;
    overflow: hidden;
    position: relative;
}
.landing .hero::before {
    content: '';
    position: absolute;
    width: 520px;
    height: 520px;
    border-radius: 50%;
    background: var(--accent);
    opacity: 0.055;
    filter: blur(90px);
    top: -240px;
    left: -100px;
    pointer-events: none;
}
.landing .hero-grid {
    display: grid;
    grid-template-columns: 1.05fr 0.95fr;
    align-items: center;
    gap: 65px;
}
.landing .hero h1 {
    font-size: clamp(37px, 5.3vw, 62px);
    line-height: 1.38;
    margin: 20px 0;
    letter-spacing: -1.5px;
}
.landing .hero h1 span {
    color: var(--accent);
}
.landing .hero-copy {
    color: var(--muted);
    font-size: 16px;
    max-width: 540px;
}
.landing .hero-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    margin-top: 30px;
}
.landing .hero-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 22px;
    margin-top: 32px;
    color: var(--muted);
    font-size: 12px;
}
.landing .hero-meta span {
    display: flex;
    align-items: center;
    gap: 7px;
}
.landing .check {
    color: var(--accent);
    font-weight: 900;
}
.landing .console {
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 25px;
    padding: 20px;
    box-shadow: var(--shadow);
    position: relative;
    transform: perspective(1000px) rotateY(-3deg);
}
.landing .console::after {
    content: '';
    position: absolute;
    inset: 20px -12px -12px 20px;
    border: 1px solid var(--line);
    border-radius: 25px;
    z-index: -1;
}
.landing .console-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding-bottom: 15px;
    border-bottom: 1px solid var(--line);
}
.landing .dots {
    display: flex;
    gap: 6px;
}
.landing .dots i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--muted);
    opacity: 0.6;
}
.landing .live {
    color: var(--accent);
    font-size: 11px;
    display: flex;
    align-items: center;
    gap: 7px;
}
.landing .live::before {
    content: '';
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
}
.landing .console-title {
    font-size: 13px;
    font-weight: 700;
}
.landing .server-status {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    margin: 20px 0;
}
.landing .status-card {
    padding: 15px;
    background: var(--surface-2);
    border-radius: 15px;
}
.landing .status-card small {
    color: var(--muted);
    display: block;
    font-size: 11px;
}
.landing .status-card strong {
    display: block;
    font-size: 20px;
    margin-top: 5px;
}
.landing .status-card em {
    color: var(--accent);
    font-size: 10px;
    font-style: normal;
}
.landing .stack-list {
    display: grid;
    gap: 8px;
}
.landing .stack-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: var(--surface-2);
    border-radius: 11px;
    padding: 10px 13px;
    font-size: 12px;
}
.landing .stack-item span:last-child {
    color: var(--accent);
    font-size: 10px;
}
.landing .trust-strip {
    border-block: 1px solid var(--line);
    padding: 23px 0;
}
.landing .trust-items {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 18px;
    flex-wrap: wrap;
}
.landing .trust-items span {
    color: var(--muted);
    font-size: 12px;
}
.landing .trust-items strong {
    color: var(--text);
    font-size: 14px;
}
.landing .feature-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 15px;
}
.landing .feature-card {
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 18px;
    padding: 23px;
    min-height: 190px;
    transition: 0.25s;
}
.landing .feature-card:hover {
    transform: translateY(-5px);
    border-color: var(--accent);
}
.landing .feature-icon {
    width: 43px;
    height: 43px;
    display: grid;
    place-items: center;
    border-radius: 13px;
    background: var(--accent-dark);
    color: var(--accent);
    font-size: 17px;
    font-weight: 800;
    margin-bottom: 16px;
}
.landing .feature-card h3 {
    font-size: 15px;
    margin: 0 0 7px;
}
.landing .feature-card p {
    color: var(--muted);
    font-size: 12px;
    margin: 0;
}
.landing .architecture {
    background: var(--surface);
    border-block: 1px solid var(--line);
}
.landing .architecture-layout {
    display: grid;
    grid-template-columns: 0.9fr 1.1fr;
    gap: 65px;
    align-items: start;
}
.landing .architecture-visual {
    position: sticky;
    top: 105px;
}
.landing .visual-window {
    min-height: 430px;
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: 24px;
    padding: 20px;
    overflow: hidden;
    box-shadow: var(--shadow);
}
.landing .visual-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-bottom: 1px solid var(--line);
    padding-bottom: 13px;
}
.landing .visual-head small {
    color: var(--muted);
    font-size: 10px;
}
.landing .visual-stage {
    min-height: 340px;
    display: grid;
    place-items: center;
    position: relative;
}
.landing .visual-content {
    width: 100%;
    text-align: center;
}
.landing .visual-symbol {
    width: 125px;
    height: 125px;
    border-radius: 30px;
    display: grid;
    place-items: center;
    margin: 0 auto 23px;
    border: 1px solid var(--accent);
    background: var(--accent-dark);
    color: var(--accent);
    font-size: 38px;
    font-weight: 800;
    box-shadow: 0 0 55px color-mix(in srgb, var(--accent) 15%, transparent);
}
.landing .visual-content h3 {
    font-size: 21px;
    margin: 0 0 8px;
}
.landing .visual-content p {
    color: var(--muted);
    font-size: 12px;
    margin: 0 auto;
    max-width: 300px;
}
.landing .visual-code {
    direction: ltr;
    text-align: left;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 12px;
    padding: 12px;
    margin-top: 20px;
    color: var(--accent);
    font: 11px/1.8 monospace;
    overflow: hidden;
}
.landing .steps {
    display: grid;
    gap: 0;
}
.landing .step {
    min-height: 350px;
    padding: 42px 25px;
    border-right: 2px solid var(--line);
    position: relative;
    opacity: 0.42;
    transition:
        opacity 0.3s,
        border-color 0.3s;
}
.landing .step::before {
    content: '';
    position: absolute;
    right: -7px;
    top: 52px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--muted);
    border: 2px solid var(--surface);
}
.landing .step.active {
    opacity: 1;
    border-color: var(--accent);
}
.landing .step.active::before {
    background: var(--accent);
    box-shadow: 0 0 15px var(--accent);
}
.landing .step-number {
    color: var(--accent);
    font-size: 12px;
    font-weight: 700;
}
.landing .step h3 {
    font-size: 24px;
    margin: 10px 0;
}
.landing .step p {
    color: var(--muted);
    font-size: 14px;
    max-width: 460px;
}
.landing .step-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 20px;
}
.landing .step-tags span {
    background: var(--surface-2);
    border: 1px solid var(--line);
    padding: 5px 10px;
    border-radius: 8px;
    font-size: 10px;
    color: var(--muted);
}
.landing .plans-section {
    background: var(--bg);
}
.landing .plan-controls {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 20px;
    margin-bottom: 25px;
}
.landing .tabs,
.landing .periods {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
}
.landing .tab,
.landing .period {
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--muted);
    border-radius: 11px;
    padding: 10px 15px;
    font-size: 12px;
    transition: 0.2s;
}
.landing .tab.active,
.landing .period.active {
    background: var(--accent-dark);
    color: var(--accent);
    border-color: var(--accent);
}
.landing .plans-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 17px;
}
.landing .plan-card {
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 21px;
    padding: 25px;
    position: relative;
    overflow: hidden;
}
.landing .plan-card.featured {
    border-color: var(--accent);
}
.landing .plan-card.featured::before {
    content: '';
    position: absolute;
    top: 0;
    right: 0;
    left: 0;
    height: 3px;
    background: var(--accent);
}
.landing .plan-label {
    font-size: 11px;
    color: var(--muted);
}
.landing .plan-card h3 {
    font-size: 21px;
    margin: 8px 0 4px;
}
.landing .plan-desc {
    color: var(--muted);
    font-size: 11px;
    min-height: 44px;
}
.landing .price {
    margin: 20px 0;
    display: flex;
    align-items: baseline;
    gap: 6px;
}
.landing .price strong {
    font-size: 30px;
    letter-spacing: -1px;
}
.landing .price span {
    color: var(--muted);
    font-size: 11px;
}
.landing .plan-card ul {
    list-style: none;
    padding: 0;
    margin: 20px 0;
    display: grid;
    gap: 10px;
}
.landing .plan-card li {
    font-size: 12px;
    display: flex;
    gap: 8px;
    color: var(--muted);
}
.landing .plan-card li::before {
    content: '✓';
    color: var(--accent);
    font-weight: 800;
}
.landing .plan-card .btn {
    width: 100%;
}
.landing .demo-note {
    font-size: 11px;
    color: var(--muted);
    margin-top: 18px;
}
.landing .veepanel-box {
    display: grid;
    grid-template-columns: 1fr 0.8fr;
    gap: 40px;
    padding: 48px;
    border: 1px solid var(--line);
    border-radius: 28px;
    background: linear-gradient(120deg, var(--surface-2), var(--surface));
    align-items: center;
    overflow: hidden;
    position: relative;
}
.landing .value-label {
    display: inline-flex;
    padding: 7px 12px;
    border-radius: 9px;
    color: var(--gold);
    background: color-mix(in srgb, var(--gold) 12%, transparent);
    font-size: 11px;
    font-weight: 700;
}
.landing .veepanel-box h2 {
    font-size: clamp(27px, 4vw, 40px);
    line-height: 1.5;
    margin: 16px 0;
}
.landing .veepanel-box p {
    color: var(--muted);
    font-size: 14px;
}
.landing .panel-preview {
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: 19px;
    padding: 15px;
    box-shadow: var(--shadow);
    transform: rotate(-2deg);
}
.landing .preview-bar {
    display: flex;
    justify-content: space-between;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--line);
    font-size: 11px;
}
.landing .preview-layout {
    display: grid;
    grid-template-columns: 70px 1fr;
    gap: 10px;
    margin-top: 12px;
    min-height: 190px;
}
.landing .preview-sidebar {
    background: var(--surface-2);
    border-radius: 9px;
}
.landing .preview-main {
    display: grid;
    gap: 9px;
    grid-template-rows: 45px 1fr;
}
.landing .preview-widget {
    border-radius: 9px;
    background: var(--surface-2);
    padding: 10px;
}
.landing .preview-widgets {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
}
.landing .preview-widgets .preview-widget {
    min-height: 60px;
}
.landing .process-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 15px;
}
.landing .process-card {
    border-top: 1px solid var(--line);
    padding: 20px 10px 0;
}
.landing .process-card strong {
    color: var(--accent);
    font-size: 12px;
}
.landing .process-card h3 {
    font-size: 15px;
    margin: 10px 0 5px;
}
.landing .process-card p {
    color: var(--muted);
    font-size: 12px;
    margin: 0;
}
.landing .final-cta {
    padding: 65px 30px;
    border-radius: 26px;
    text-align: center;
    background: var(--accent-dark);
    border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
}
.landing .final-cta h2 {
    font-size: clamp(26px, 4vw, 39px);
    margin: 0 0 10px;
}
.landing .final-cta p {
    color: var(--muted);
    margin: 0 0 24px;
}
.landing footer {
    border-top: 1px solid var(--line);
    padding: 35px 0;
    margin-top: 100px;
}
.landing .footer-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 20px;
    flex-wrap: wrap;
}
.landing .footer-links {
    display: flex;
    flex-wrap: wrap;
    gap: 20px;
    color: var(--muted);
    font-size: 12px;
}
.landing .mobile-dock {
    display: none;
}
@media (max-width: 950px) {
    .landing .hero-grid {
        gap: 35px;
    }
    .landing .feature-grid {
        grid-template-columns: repeat(2, 1fr);
    }
    .landing .architecture-layout {
        gap: 30px;
    }
    .landing .plans-grid {
        grid-template-columns: repeat(2, 1fr);
    }
    .landing .plan-card:last-child {
        grid-column: 1/-1;
    }
}
@media (max-width: 700px) {
    .landing .container {
        width: min(100% - 30px, var(--container));
    }
    .landing .section {
        padding: 72px 0;
    }
    .landing .header {
        height: 66px;
    }
    .landing .brand {
        font-size: 20px;
    }
    .landing .brand-mark {
        width: 34px;
        height: 34px;
    }
    .landing .nav-links {
        display: none;
        position: absolute;
        top: 66px;
        right: 0;
        left: 0;
        background: var(--surface);
        border-bottom: 1px solid var(--line);
        padding: 18px 22px;
        flex-direction: column;
        align-items: stretch;
        gap: 15px;
    }
    .landing .nav-links.open {
        display: flex;
    }
    .landing .nav-actions .login {
        display: none;
    }
    .landing .menu-btn {
        display: inline-grid;
        place-items: center;
    }
    .landing .hero {
        padding: 60px 0 50px;
    }
    .landing .hero-grid {
        grid-template-columns: 1fr;
        gap: 42px;
    }
    .landing .hero h1 {
        font-size: 39px;
    }
    .landing .hero-copy {
        font-size: 14px;
    }
    .landing .console {
        transform: none;
        padding: 15px;
    }
    .landing .console::after {
        display: none;
    }
    .landing .trust-items {
        justify-content: center;
        text-align: center;
    }
    .landing .trust-items span {
        flex-basis: 42%;
    }
    .landing .feature-grid {
        gap: 10px;
    }
    .landing .feature-card {
        padding: 17px;
        min-height: 175px;
    }
    .landing .architecture-layout {
        grid-template-columns: 1fr;
        gap: 22px;
    }
    .landing .architecture-visual {
        top: 70px;
        z-index: 5;
    }
    .landing .visual-window {
        min-height: 240px;
        padding: 13px;
    }
    .landing .visual-stage {
        min-height: 175px;
    }
    .landing .visual-symbol {
        width: 65px;
        height: 65px;
        border-radius: 18px;
        font-size: 23px;
        margin-bottom: 12px;
    }
    .landing .visual-content h3 {
        font-size: 16px;
    }
    .landing .visual-content p {
        font-size: 10px;
    }
    .landing .visual-code {
        margin-top: 10px;
        padding: 7px;
        font-size: 9px;
    }
    .landing .step {
        min-height: 255px;
        padding: 35px 20px;
    }
    .landing .step h3 {
        font-size: 20px;
    }
    .landing .step p {
        font-size: 12px;
    }
    .landing .plan-controls {
        display: grid;
    }
    .landing .tabs,
    .landing .periods {
        display: grid;
        grid-template-columns: repeat(2, 1fr);
    }
    .landing .tab,
    .landing .period {
        text-align: center;
    }
    .landing .plans-grid {
        grid-template-columns: 1fr;
    }
    .landing .plan-card:last-child {
        grid-column: auto;
    }
    .landing .veepanel-box {
        grid-template-columns: 1fr;
        padding: 27px 20px;
        gap: 25px;
    }
    .landing .panel-preview {
        transform: none;
    }
    .landing .process-grid {
        grid-template-columns: repeat(2, 1fr);
        gap: 25px 12px;
    }
    .landing .final-cta {
        padding: 45px 18px;
    }
    .landing footer {
        margin-bottom: 65px;
    }
    .landing .mobile-dock {
        display: flex;
        position: fixed;
        z-index: 90;
        bottom: 10px;
        left: 12px;
        right: 12px;
        padding: 8px;
        background: color-mix(in srgb, var(--surface) 92%, transparent);
        border: 1px solid var(--line);
        border-radius: 17px;
        backdrop-filter: blur(18px);
        justify-content: space-around;
        box-shadow: var(--shadow);
    }
    .landing .mobile-dock a {
        display: grid;
        justify-items: center;
        gap: 2px;
        color: var(--muted);
        font-size: 9px;
        min-width: 50px;
    }
    .landing .mobile-dock a span {
        font-size: 17px;
    }
    .landing .mobile-dock a.active {
        color: var(--accent);
    }
}
@media (max-width: 380px) {
    .landing .hero h1 {
        font-size: 34px;
    }
    .landing .feature-grid {
        grid-template-columns: 1fr 1fr;
    }
    .landing .feature-card {
        padding: 13px;
    }
    .landing .feature-card h3 {
        font-size: 13px;
    }
    .landing .feature-card p {
        font-size: 11px;
    }
}
@media (prefers-reduced-motion: reduce) {
    .landing *,
    .landing *::before,
    .landing *::after {
        scroll-behavior: auto !important;
        transition-duration: 0.01ms !important;
        animation-duration: 0.01ms !important;
    }
}
</style>
