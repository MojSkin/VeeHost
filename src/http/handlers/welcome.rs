use laravel::inertia::{self, Page, props};
use serde_json::json;

pub async fn show() -> Page {
    inertia::render(
        "Welcome",
        props! {
            brand => json!({
                "name": "VeeHost",
                "tagline": "HOSTING PLATFORM",
            }),
            nav => json!({
                "links": [
                    { "href": "#features", "label": "امکانات" },
                    { "href": "#plans", "label": "پلن‌ها" },
                    { "href": "#veepanel", "label": "وی‌پنل" },
                    { "href": "#contact", "label": "تماس با ما" }
                ],
                "login": "ورود به پنل"
            }),
            hero => json!({
                "eyebrow": "میزبانی مدرن، مدیریت هوشمند",
                "title": "زیرساختی که پشت ",
                "highlight": "محصولت",
                "titleSuffix": " می‌ایستد.",
                "copy": "فقط یک فضای میزبانی نیست؛ محیطی یکپارچه برای اجرای پروژه‌ها، مدیریت منابع، پایگاه داده، کش، پردازش‌های پس‌زمینه و انتشار نسخه‌های جدید. همه‌چیز در یک پنل، با کنترل و شفافیت بیشتر.",
                "actions": [
                    { "label": "مشاهده پلن‌ها ←", "href": "#plans", "variant": "primary" },
                    { "label": "معماری VeeHost", "href": "#architecture", "variant": "outline" }
                ],
                "meta": [
                    "مدیریت متمرکز پروژه‌ها",
                    "مناسب اپلیکیشن‌های مدرن",
                    "توسعه‌پذیر و مقیاس‌پذیر"
                ]
            }),
            console => json!({
                "title": "VeeHost / Overview",
                "status": "System online",
                "cards": [
                    { "label": "وضعیت سرور", "value": "Online", "note": "● تمام سرویس‌ها فعال" },
                    { "label": "پروژه‌های مدیریت‌شده", "value": "12", "note": "پروژه‌های شما" },
                    { "label": "Database", "value": "3 Types", "note": "PostgreSQL / MySQL / SQLite" },
                    { "label": "Runtime", "value": "Multi", "note": "PHP / Node / Go / Rust" }
                ],
                "stack": [
                    { "name": "Nginx · Web Server", "status": "RUNNING" },
                    { "name": "PostgreSQL · Database", "status": "CONNECTED" },
                    { "name": "Redis · Cache", "status": "CONNECTED" },
                    { "name": "Queue · Workers", "status": "ACTIVE" },
                    { "name": "SSL · Certificates", "status": "PROTECTED" }
                ]
            }),
            trustItems => json!([
                { "strong": "Static", "label": "Websites" },
                { "strong": "PHP", "label": "Applications" },
                { "strong": "Laravel", "label": "Projects" },
                { "strong": "Node.js", "label": "Applications" },
                { "strong": "Go / Rust", "label": "Services" }
            ]),
            features => json!({
                "eyebrow": "امکانات پلتفرم",
                "title": "ابزارهای موردنیاز پروژه، ",
                "highlight": "یک‌جا جمع شده‌اند.",
                "description": "از میزبانی یک سایت ساده تا اجرای سرویس‌های چندبخشی؛ زیرساختی با ابزارهای لازم برای مدیریت و توسعه.",
                "items": [
                    { "icon": "DB", "title": "پایگاه داده", "description": "مدیریت PostgreSQL، MySQL و SQLite برای نیازهای متفاوت پروژه‌ها." },
                    { "icon": "R", "title": "Redis و Cache", "description": "مدیریت کش، داده‌های موقت و ارتباط با سرویس‌های وابسته." },
                    { "icon": "Q", "title": "Queue و Worker", "description": "اجرای پردازش‌های پس‌زمینه و مدیریت سرویس‌های دائمی." },
                    { "icon": "RT", "title": "Runtimeهای متنوع", "description": "اجرای پروژه‌های PHP، Laravel، Node.js، Go و Rust." },
                    { "icon": "DNS", "title": "دامنه و DNS", "description": "مدیریت دامنه، رکوردها و اتصال به سرویس‌های DNS." },
                    { "icon": "SSL", "title": "گواهی SSL", "description": "مدیریت گواهی‌های امنیتی و تمدید خودکار آن‌ها." },
                    { "icon": "DEP", "title": "Deployment", "description": "انتشار پروژه از طریق فایل ZIP، مخزن Git و فرایند Build." },
                    { "icon": "BK", "title": "Backup و Restore", "description": "مدیریت نسخه‌های پشتیبان و بازیابی فایل‌ها و داده‌ها." }
                ]
            }),
            architecture => json!({
                "eyebrow": null,
                "steps": [
                    { "symbol": "UI", "title": "رابط کاربری", "description": "نمایی که کاربر می‌بیند؛ سریع، تعاملی و واکنش‌گرا.", "code": "Vue.createApp(App).mount('#app')" },
                    { "symbol": "CFG", "title": "تنظیمات نرم‌افزاری", "description": "مدیریت محیط اجرا و پیکربندی مستقل هر پروژه.", "code": "APP_ENV=production\nAPP_DEBUG=false" },
                    { "symbol": "API", "title": "بک‌اند و منطق برنامه", "description": "پردازش درخواست‌ها، APIها و منطق اصلی محصول.", "code": "Route::get('/api/status', ...)" },
                    { "symbol": "DB", "title": "پایگاه داده", "description": "ذخیره و بازیابی امن داده‌های اصلی برنامه.", "code": "DB_CONNECTION=pgsql\nDB_HOST=127.0.0.1" },
                    { "symbol": "R", "title": "کش و داده‌های موقت", "description": "دسترسی سریع‌تر به داده‌های پرتکرار.", "code": "Cache::store('redis')->get('key')" },
                    { "symbol": "WS", "title": "ارتباطات لحظه‌ای", "description": "ارسال رویدادها و ارتباط دوطرفه در لحظه.", "code": "new WebSocket('wss://example.com')" },
                    { "symbol": "Q", "title": "صف پردازش و Worker", "description": "اجرای کارهای زمان‌بر خارج از چرخه درخواست.", "code": "php artisan queue:work" },
                    { "symbol": "SYS", "title": "زیرساخت سرور", "description": "منابع، شبکه، وب‌سرور و امنیت در کنار هم.", "code": "systemctl status nginx\nsystemctl status redis" }
                ]
            }),
            plans => json!({
                "eyebrow": "پلن‌های میزبانی",
                "title": "برای هر پروژه، ",
                "highlight": "یک انتخاب مناسب.",
                "description": "نوع پروژه و مدت اشتراک را انتخاب کنید تا پلن‌های پیشنهادی را ببینید.",
                "categories": [
                    { "key": "static", "label": "سایت استاتیک" },
                    { "key": "cms", "label": "CMS آماده" },
                    { "key": "pro", "label": "پروژه حرفه‌ای" }
                ],
                "periods": [
                    { "value": 1, "label": "۱ ماه" },
                    { "value": 3, "label": "۳ ماه" },
                    { "value": 6, "label": "۶ ماه" },
                    { "value": 12, "label": "۱ سال" },
                    { "value": 24, "label": "۲ سال" }
                ],
                "discounts": { "1": 0.0, "3": 0.03, "6": 0.07, "12": 0.13, "24": 0.20 },
                "periodLabels": { "1": "ماهانه", "3": "۳ ماهه", "6": "۶ ماهه", "12": "سالانه", "24": "دو ساله" },
                "items": {
                    "static": [
                        { "name": "شروع", "label": "مناسب سایت‌های سبک", "desc": "برای صفحات معرفی و وب‌سایت‌های کم‌مصرف.", "price": 90000, "storage": "۱ گیگابایت", "traffic": "۳۰ گیگابایت", "features": ["وب‌سرور Nginx", "اتصال دامنه", "SSL", "مدیریت فایل"] },
                        { "name": "رشد", "label": "انتخاب متعادل", "desc": "برای سایت‌های استاتیک با بازدید بیشتر.", "price": 160000, "storage": "۳ گیگابایت", "traffic": "۸۰ گیگابایت", "features": ["تمام امکانات شروع", "فضای بیشتر", "Backup", "گزارش مصرف منابع"] },
                        { "name": "گسترده", "label": "برای پروژه‌های پرترافیک", "desc": "منابع بیشتر برای وب‌سایت‌های بزرگ‌تر.", "price": 290000, "storage": "۸ گیگابایت", "traffic": "۲۰۰ گیگابایت", "features": ["تمام امکانات رشد", "محدودیت منابع بالاتر", "نسخه پشتیبان", "پشتیبانی اولویت‌دار"] }
                    ],
                    "cms": [
                        { "name": "CMS Start", "label": "برای وب‌سایت‌های محتوایی", "desc": "مناسب CMSهای سبک و وب‌سایت‌های شرکتی.", "price": 190000, "storage": "۳ گیگابایت", "traffic": "۵۰ گیگابایت", "features": ["PHP Runtime", "پایگاه داده", "SSL", "مدیریت فایل"] },
                        { "name": "CMS Plus", "label": "انتخاب پیشنهادی", "desc": "برای وب‌سایت‌های فعال و فروشگاهی کوچک.", "price": 340000, "storage": "۶ گیگابایت", "traffic": "۱۰۰ گیگابایت", "features": ["تمام امکانات Start", "Redis Cache", "Backup", "مدیریت منابع"] },
                        { "name": "CMS Pro", "label": "برای سایت‌های پرترافیک", "desc": "منابع بیشتر و کنترل دقیق‌تر.", "price": 590000, "storage": "۱۲ گیگابایت", "traffic": "۲۵۰ گیگابایت", "features": ["تمام امکانات Plus", "Worker Management", "منابع بیشتر", "پشتیبانی اولویت‌دار"] }
                    ],
                    "pro": [
                        { "name": "Application", "label": "برای اپلیکیشن‌های کوچک", "desc": "مناسب پروژه‌های برنامه‌نویسی و API.", "price": 490000, "storage": "۸ گیگابایت", "traffic": "۱۰۰ گیگابایت", "features": ["Runtime اختصاصی", "Database", "Git Deployment", "SSL"] },
                        { "name": "Professional", "label": "انتخاب پیشنهادی", "desc": "برای اپلیکیشن‌های فعال و چندبخشی.", "price": 890000, "storage": "۲۰ گیگابایت", "traffic": "۳۰۰ گیگابایت", "features": ["تمام امکانات Application", "Redis", "Queue & Workers", "Backup"] },
                        { "name": "Enterprise", "label": "برای سرویس‌های جدی", "desc": "منابع و امکانات گسترده‌تر برای پروژه‌های پیچیده.", "price": 1590000, "storage": "۴۰ گیگابایت", "traffic": "۶۰۰ گیگابایت", "features": ["تمام امکانات Professional", "مدیریت پیشرفته Runtime", "Monitoring", "پشتیبانی اولویت‌دار"] }
                    ]
                },
                "note": "* قیمت‌ها و ظرفیت‌های نمایش‌داده‌شده در این نسخه صرفاً نمونه نمایشی هستند و باید با تعرفه نهایی جایگزین شوند."
            }),
            veepanel => json!({
                "label": "حرفه‌ای و مقرون‌به‌صرفه",
                "title": "وب‌سایت اختصاصی می‌خواهید؟",
                "highlight": "VeePanel",
                "titleSuffix": " را بشناسید.",
                "description": "طراحی و توسعه وب‌سایت اختصاصی با پنل مدیریت، قالب سفارشی و امکانات قابل توسعه. بدون وابستگی به قالب‌های آماده و بدون محدودیت‌های رایج سیستم‌های عمومی. همراه با زیرساخت میزبانی VeeHost.",
                "actions": [
                    { "label": "درخواست مشاوره", "href": "#contact", "variant": "primary" },
                    { "label": "آشنایی با VeePanel", "href": "https://veepanel.veehost.ir", "variant": "outline" }
                ],
                "previewTitle": "VeePanel Dashboard",
                "previewStatus": "● Connected",
                "previewItems": ["مدیریت محتوای وب‌سایت", "صفحات", "کاربران", "فروشگاه", "گزارش‌ها"]
            }),
            process => json!({
                "eyebrow": "شروع کار",
                "title": "از انتخاب پلن تا ",
                "highlight": "اجرای پروژه",
                "steps": [
                    { "number": "STEP 01", "title": "انتخاب سرویس", "description": "نوع پروژه و پلن متناسب با منابع موردنیاز را انتخاب کنید." },
                    { "number": "STEP 02", "title": "آماده‌سازی محیط", "description": "محیط میزبانی و تنظیمات اولیه پروژه آماده می‌شود." },
                    { "number": "STEP 03", "title": "انتقال یا استقرار", "description": "فایل‌ها، دیتابیس و تنظیمات پروژه را منتقل یا Deploy کنید." },
                    { "number": "STEP 04", "title": "مدیریت و توسعه", "description": "از پنل مدیریت برای کنترل و نگهداری پروژه استفاده کنید." }
                ]
            }),
            contact => json!({
                "eyebrow": "آماده شروع هستید؟",
                "title": "پروژه بعدی‌تان را روی زیرساختی مطمئن اجرا کنید.",
                "description": "برای انتخاب سرویس مناسب یا دریافت اطلاعات بیشتر با ما در ارتباط باشید.",
                "email": "hello@veehost.ir",
                "button": "ارتباط با VeeHost"
            }),
            footer => json!({
                "links": [
                    { "href": "#features", "label": "امکانات" },
                    { "href": "#plans", "label": "پلن‌ها" },
                    { "href": "#veepanel", "label": "VeePanel" },
                    { "href": "mailto:hello@veehost.ir", "label": "تماس" }
                ],
                "copyright": "© VeeHost — تمامی حقوق محفوظ است."
            }),
            laravelVersion => laravel::VERSION,
        },
    )
}
