<div dir="rtl">

<p align="center">
  <img src="assets/icon.png" width="104" height="104" alt="شعار Flowbit">
</p>

<h1 align="center">Flowbit</h1>

<p align="center">
  <strong>شاهد التورنت وهو يُنزَّل.</strong><br>
  برنامج تورنت مجاني ومفتوح المصدر لويندوز ولينكس،<br>
  فيه مكتبة للمشاهدة ومترجم للترجمات.<br>
  بدون إعلانات، وبدون حساب، ومجانًا بالكامل.
</p>

<p align="center">
  <a href="https://github.com/GENERAL868/flowbit/releases/download/v0.2.2/Flowbit-0.2.2-setup.exe"><img src="assets/download-windows-ar.svg" height="48" alt="تنزيل لويندوز"></a>
  &nbsp;
  <a href="#لينكس"><img src="assets/download-linux-ar.svg" height="48" alt="تنزيل للينكس"></a>
</p>

<p align="center">
  <sub>ويندوز 10 و11 (64 بت) · <a href="#ويندوز">النسخة المحمولة</a> · <a href="#معلومات-مفيدة">ظهر لك تحذير من ويندوز؟</a></sub>
</p>

<p align="center">
  <a href="https://github.com/GENERAL868/flowbit/releases/latest"><img src="https://img.shields.io/github/v/release/GENERAL868/flowbit?label=release&color=3DDC97&cacheSeconds=600" alt="آخر إصدار"></a>
  <a href="https://github.com/GENERAL868/flowbit/actions/workflows/ci.yml"><img src="https://github.com/GENERAL868/flowbit/actions/workflows/ci.yml/badge.svg?event=pull_request" alt="حالة الفحص"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/GENERAL868/flowbit"><img src="https://api.scorecard.dev/projects/github.com/GENERAL868/flowbit/badge" alt="تقييم OpenSSF الأمني"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux-blue" alt="ويندوز ولينكس">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="رخصة MIT"></a>
</p>

<p align="center">
  <a href="https://general868.github.io/flowbit/ar/">الموقع</a> · <a href="README.md">English</a> · <b>العربية</b>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/screenshots/home-ar.png">
    <img src="docs/screenshots/demo-ar.webp" width="900" alt="فيديو ما زال قيد التنزيل في Flowbit: عند الضغط على تشغيل يفتح في mpv ويستمر التنزيل خلفه">
  </picture>
</p>

## المزايا

### شاهد أثناء التنزيل

اضغط تشغيل ليفتح الفيديو في [mpv](https://mpv.io) بينما يستمر تنزيل الباقي. واختر الملفات التي تريدها واترك ما لا تحتاجه.

### تابع ما تشاهده

أكمل من حيث توقفت. الحلقات مرتبة حسب المسلسل، وما تنتهي منه يُعلَّم تلقائيًا، والصور مأخوذة من الفيديو نفسه.

<p align="center">
  <img src="docs/screenshots/library-ar.png" width="800" alt="مكتبة المشاهدة بالعربية">
</p>

### ترجم الترجمات

ترجم ملفات SRT و WebVTT و ASS إلى 21 لغة، مع بقاء التوقيت والتنسيق والمواضع كما هي تمامًا. ويُحفظ الملف الجديد بجانب الفيديو ليحمّله mpv.

يعمل Google Translate بدون أي إعداد. ويمكنك أيضًا استخدام DeepL أو LibreTranslate أو نماذج الذكاء الاصطناعي (Gemini و Groq و OpenRouter و OpenAI و Ollama وأي خادم متوافق مع OpenAI)، ولكل منها شرح للإعداد داخل البرنامج. وتراعي الترجمة بالذكاء الاصطناعي سياق الجمل السابقة وتحافظ على الأسماء، ويمكنك اختيار العربية الفصحى أو الخليجية أو المصرية أو الشامية.

<p align="center">
  <img src="docs/screenshots/translator-ar.png" width="800" alt="مترجم الترجمات بالعربية">
</p>

### ومزايا أخرى

- **واجهة عربية كاملة** من اليمين إلى اليسار، بجانب الإنجليزية، مع مظهر فاتح وداكن
- **حدّد ما تريد أو حدّد الكل** واحذفها معًا، مع ملفاتها أو بدونها
- **شارك** ملفاتك ومجلداتك، أو أنشئ ملف `.torrent`
- **حدود لسرعة التنزيل والرفع**، ومنفذ الاتصال، ومتتبعات إضافية
- **إيقاف تلقائي عند الاكتمال**، أو استمر في مشاركة ما تختاره
- **خفيف في شريط المهام:** حوالي 60 ميجابايت والنافذة مغلقة
- **يحدّث نفسه** بعد موافقتك، ويعرض لك الجديد أولًا. يبحث عن الإصدارات الجديدة على GitHub مرة في اليوم، وتقدر توقف ذلك
- **يفتح روابط magnet وملفات `.torrent`** بدون صلاحيات المسؤول

## التنزيل

نزّل آخر إصدار من **[صفحة الإصدارات](https://github.com/GENERAL868/flowbit/releases/latest)**.

### ويندوز

لويندوز 10 و11 (64 بت)، و mpv مضمَّن معه.

| الملف | الوصف |
|---|---|
| `Flowbit-x.y.z-setup.exe` | مثبّت لحسابك فقط، بدون صلاحيات المسؤول |
| `Flowbit-x.y.z-portable.zip` | نسخة محمولة: فك الضغط في أي مكان وشغّل `Flowbit.exe`، وتبقى الإعدادات في المجلد نفسه |

### لينكس

للتوزيعات 64 بت من عام 2022 فما بعد. وحزم `.deb` و `.rpm` تثبّت mpv تلقائيًا.

| التوزيعة | الملف | التثبيت |
|---|---|---|
| Ubuntu و Debian و Mint و Pop!_OS | `Flowbit-x.y.z-linux-amd64.deb` | `sudo apt install ./Flowbit-x.y.z-linux-amd64.deb` |
| Fedora و openSUSE و RHEL | `Flowbit-x.y.z-linux-x86_64.rpm` | `sudo dnf install ./Flowbit-x.y.z-linux-x86_64.rpm` |
| غيرها | `Flowbit-x.y.z-linux-x86_64.AppImage` | ثبّت `mpv`، ثم `chmod +x Flowbit-*.AppImage` وشغّله |

## معلومات مفيدة

<details>
<summary><b>ويندوز يقول إنه حمى جهازي</b></summary>
<br>
البرنامج غير موقّع رقميًا بعد، لذلك يعرض SmartScreen تحذيرًا. اختر <b>مزيد من المعلومات ← التشغيل على أي حال</b>.
</details>

<details>
<summary><b>كيف أتأكد أن الملف أصلي؟</b></summary>
<br>
ابتداءً من 0.2.0 تُبنى كل الملفات على GitHub من هذا المستودع، ومعها إثبات موقّع. تحقق من ملفك باستخدام <a href="https://cli.github.com">GitHub CLI</a>:<br>
<code dir="ltr">gh attestation verify &lt;file&gt; --repo GENERAL868/flowbit</code>
</details>

<details>
<summary><b>التورنت لا يبدأ التنزيل</b></summary>
<br>
يتصل Flowbit بالأجهزة الأخرى عبر TCP، ولا تعمل التورنتات التي مصادرها روابط ويب فقط أو متصفحات (WebRTC) فقط.
</details>

<details>
<summary><b>أين توجد إعداداتي؟</b></summary>
<br>
في <code dir="ltr">%LOCALAPPDATA%\app.flowbit.desktop</code> على ويندوز، و<code dir="ltr">~/.local/share/app.flowbit.desktop</code> على لينكس. أما النسخة المحمولة فتحفظها في مجلدها.
</details>

هذا البرنامج أداة عامة الاستخدام، فالرجاء تنزيل ومشاركة ما يحق لك فقط.

## سياسة التوقيع (Code signing policy)

ملفات ويندوز غير موقّعة حتى الآن. ننوي التقديم إلى [SignPath Foundation](https://signpath.org) التي توقّع المشاريع المفتوحة مجانًا. [تفاصيل السياسة بالإنجليزية](README.md#code-signing-policy)، و[سياسة الخصوصية](PRIVACY.md): بماذا يتصل Flowbit ومن يرى ماذا.

## المساهمة

نرحب بالإبلاغ عن الأخطاء وبالترجمات وطلبات الدمج.

- [دليل المساهمة](CONTRIBUTING.md) و[قواعد السلوك](CODE_OF_CONDUCT.md)
- [البناء من الكود وتنظيم المشروع](docs/DEVELOPMENT.md)
- [سياسة الأمان](SECURITY.md)
- [سجل التغييرات](CHANGELOG.md)

## الرخصة

رخصة البرنامج هي [MIT](LICENSE)، وللمكونات الخارجية رخصها الخاصة: librqbit (Apache-2.0) و mpv (GPL-2.0-or-later) والخطوط (SIL OFL 1.1). التفاصيل في [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

</div>
