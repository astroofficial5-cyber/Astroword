# المراجعة النهائية وخطة الـPRs (٣١ ديسمبر ٢٠٢٦)

تكمّل `docs/split-plan-2026-12-31.md`. مفيش فيها تغيير كود، ومفيش دمج على `main`.

## الحالة الحالية (تحقق من GitHub بتاريخ ١ يناير ٢٠٢٧)

- `main` = `f1fadb987` (Astroword: owner-supplied app icon). قبله `d2e0004bf` (الدمج المعتمد).
- الكوميت `78b196cc3` (drop doc comments in chrome.rs) **مش في تاريخ `main`**. موجود على فروع remote أخرى (`clippy-per-package`، `linux-name`) فقط. أي دمج له لازم يتقرر صراحة.
- `green-baseline` = `d2e0004bf`، مش `f1fadb987`.
- PR #1: مفتوح، draft، الـhead `docs/split-plan`، غير مدموج، من غير تعليقات.
- Releases منشورة على الريموت: `nightly-2026-12-09` و`astroword-v0.20.1-nightly.20261209.4` (pre-release). `v0.20.1` محلي فقط.
- CI على `d2e0004bf`: فشل في `test` (اختبار PDF للآية)، وPrinting، وPackaging lint، وRelease (فحص مصدر Git). نجح Windows x64 وNix وSonarCloud. الأسباب التفصيلية في البند ٥.
- ملفات القبول (PDF/DOCX) ومسودة ملاحظات الإصدار: **لم تُرفع بعد إلى الريبو**. أي ادعاء فيها بلا دليل = «مش متحقق منه».

## ١. مراجعة PR #1

- PR #1 وثيقة خطة فقط، وفيه ملف واحد. الجزء اللي صحّ فيه: تقسيم الفئات، ومراجعة الـworkflows، والاستثناء الموثّق في `MODIFICATIONS.md`.
- الجزء اللي كان ناقص: الـvendor كان مكتوب كأنه جاهز، والحقيقة إن الـhead بتاعه ما زال بتخطيط مختلط (انظر البند ٢).
- ملاحظة: `main` موجود على الـremote، وده تصحيح لرد سابق قال إنه مش موجود.

## ٢. الـvendor: هل `vendor-versioned-dirs` يصلح أساس؟

**لا، كأساس مباشر.** النتائج:
- الفرع `d12966634` مبني على `cec6046` (تاريخ أقدم من `main` الحالي)، والـshallow clone عندنا مش فيه القاعدة المشتركة. `git merge-tree` رجّع `refusing to merge unrelated histories`، يعني مفيش دمج آمن نجربه بدون إعادة بناء.
- الـhead فيه **٨٢ مجلد بالاسم والإصدار و٧٩٣ مجلد بالاسم بس**. الـ٧٩٣ هم اللي يحتاجوا إعادة تسمية.
- التحقق من التسمية: قائمة الأسماء المرجعية (٨٧٥ مجلد بالاسم والإصدار) اتولّدت قبل كده بـ`cargo vendor --versioned-dirs`، وخريطة الـ٧٩٣ تغيير اسم (`mapping.json`) كانت إعادة تسمية نقية (٣٧٣٨٦ ملف بنسبة تشابه ١٠٠٪) في المرة الأولى.
- الـ٦ ملفات اللي غيّرها الكوميت `d2e0004bf` في `craft-ui-contract` (ATTRIBUTION، والـchecksum، و٤ ملفات OFL) **مش موجودة في الـreference**، لأن الـreference اتولّد قبل التعديلات دي. فلازم تتطبق بعد إعادة التوليد، مش بـrebase.

**الحل الصح:**
1. نولّد الـvendor من جديد على `Cargo.lock` الخاص بالـhead بـ`cargo vendor --versioned-dirs` (يحتاج الوصول لـ`storytold/craft-libs` على GitHub، وده متاح).
2. نطبّق بعد التوليد: استثناء `icons/ATTRIBUTION.md` وهاشه، وملفات OFL الأربعة.
3. نتحقق إن `vendor/harfbuzz-subset-sys/hb-src/` موجود (موجود في الـhead، لكن المحتوى ما اتقارنش بالـpatch الأصلي).
4. نتحقق إن `vendor/xml-1.4.0` ما زال بنفس الاسم بعد التوليد، ومفيش مجلد `xml` بدون إصدار.
5. نكتب الاستثناء في `MODIFICATIONS.md` وفي وصف الـPR.

**الاستثناء الموثّق (نص مقترح للـPR):**
> `vendor/craft-ui-contract/icons/ATTRIBUTION.md` معدّل يدوياً لتصحيح ترخيص Lucide (أيقونات مشتقة من Feather تحت MIT). `cargo vendor` سيعيد النسخة الأصلية من `storytold/craft-libs` على الـrev `ad10c35`، فالاستثناء ده يتكرر بعد كل توليد حتى يتصلح التصحيح في `craft-libs`. حتى ذلك الحين، أي توليد لازم يعيد تطبيق هذا التصحيح.

**الحكم:** الـvendor PR لازم يتعمل من التوليد الجديد، مش من `vendor-versioned-dirs`. `vendor-versioned-dirs` مرجع للتسمية فقط.

## ٣. الأيقونات: التحقق من provenance

- **النتيجة: متحقق جزئياً.** المحرك المستخدم في السكربت الأصلي هو `resvg`، وهو **مش متوفر هنا**. استخدمت `rsvg-convert` (renderer مختلف)، فالنتيجة مش byte-identical.
- **تحديث ١ يناير:** الأيقونة الحالية على `main` (`f1fadb987`) هي أيقونة مالك التطبيق (golden A على crescent)، و`wordcraft.svg` القديم اتنقل إلى `assets/app-icon/legacy/`. المقارنة اللي تحت كانت بالـSVG القديم على الـhead السابق، فهي **تاريخية** ولا تنطبق على الأيقونة الحالية. أي تحقق جديد لازم يتم من ملف المالك نفسه.
- المقارنة التاريخية مع الـPNG القديمة (من `wordcraft.svg` القديم):

| الحجم | متوسط الفرق (R,G,B,A) | نسبة البكسلات بفرق أكبر من ٣٢ |
|---|---|---|
| 16px | 6.42، 5.84، 3.67، 1.61 | 1.95٪ |
| 32px | 4.81، 4.31، 4.28، 0.55 | 1.27٪ |
| 256px | 1.01، 1.01، 1.40، 0.08 | 0.46٪ |
| 512px | 0.45، 0.50، 0.72، 0.03 | لم يُحسب |

- التفسير: الفرق على الحواف (anti-aliasing)، والمتوسط صغير في كل الأحجام. ده متسق مع اختلاف renderer، ومش مع رسم مختلف.
- **اللي لم يتحقق منه:** إعادة الإنتاج بـ`resvg` نفسه، وفحص الـ`.icns` و`.ico`.
- الـREADME و`MODIFICATIONS.md` (تدقيق ٣٠ ديسمبر) يغطوا المصدر والترخيص للأصول الـ٨٢ في `vendor/`.

## ٤. دليل القبول (PDF وDOCX للطبقات الثلاث)

- **ما وجدته:** ما وجدتش أي PDF أو DOCX للقبول في الريبو (`d2e0004bf`)، ولا في تعليقات PR #1، ولا في بحث Google Drive (بحث على كلمات Astro وacceptance وlayer رجع فاضي).
- **المطلوب مني:** رابط أو مسار الملفات. مش هقدر أحكم على حاجة مش شايفها.

**قائمة فحص بصري للطبقات الثلاث، بتتطبق لما الملفات توصل:**
1. **الهامش والتجليد في RTL:** الصفحة الفردية والزوجية، والـgutter على الجنب الصح (الشمال للصفحة الفردية في الكتب العربية). القياس المطلوب: حوالي ٢٤.٩ مم شمال و٢٥.٤ مم يمين (من الفرع `rtl-mirror`).
2. **الحواشي في طبقات مختلفة:** كل طبقة ليها عنوان ظاهر، ومفيش حاشية منقولة تحت «فروق النسخ» بالغلط (عطل مذكور في الخطة).
3. **ترقيم الحواشي والفواصل:** لكل طبقة نظامه الظاهر.
4. **الفهرس في RTL:** العنوان والمدخل على اليمين، ورقم الصفحة على الشمال (معكوس عن الـLTR). العطل المذكور: الفهرس مرسوم شمال-يمين حالياً.
5. **الخط العربي:** Amiri مضمّن، ومفيش رسالة «خط غير مثبت».
6. **الآيات:** الحجم يطابق نص الكتاب (١١pt)، والعزو ﴿...﴾ متجه صح داخل الفقرة العربية.

**ما يعتبر ناقص بصرياً قبل الدمج:** أي بند من الستة اللي فوق لم يُثبت بصرياً.

## ٥. خطة الـPRs النهائية (مع الوصف المقترح لكل PR)

ترتيب الدمج: من الأصغر للأكبر، ولكل PR بناء واختبار مستقل على `main`.

| # | الاسم | الملفات | الوصف المقترح | شرط الدمج |
|---|---|---|---|---|
| ١ | `docs: split plan` | `docs/*.md` | وثيقة الخطة (PR #1) | مراجعة |
| ٢ | `packaging: name the Astroword binary` | `packaging/macos/*`، `packaging/linux/package.sh` (بدون flatpak) | يغيّر اسم الـbinary المبني إلى `astroword`، ويحتفظ بالأمر المغلّف `wordcraft` في لينكس للتوافق. flatpak يتأجل لحد التأكد من بنائه | `bash -n` ونجاح تغليف لينكس |
| ٣ | `CI: follow the Astroword rename` | `.github/workflows/*` (٣ ملفات) | يطابق أسماء الأرشيفات والـsonar للإعدادات الحالية (`sonar-project.properties`) | CI ويندوز أخضر (`windows-x64`) |
| ٤ | `vendor: regenerate with --versioned-dirs` | `vendor/*`، `.cargo/config.toml`، `MODIFICATIONS.md` | يعيد توليد الـvendor بالتسمية المحددة بالإصدار، ويطبّق الاستثناء الموثّق لـ`craft-ui-contract` | `cargo vendor` مكرر بنفس النتيجة، وبناء لينكس كامل |
| ٥ | `assets: attribute icons and review screenshot` | `assets/app-icon/*`، `docs/images/review.png`، `ATTRIBUTION.md` | يوثّق مصدر الأيقونات، ويضيف إعادة الإنتاج بـ`resvg` كخطوة تحقق | إعادة إنتاج بـ`resvg` بنفس الأحجام |
| ٦ | `fixes: tests and layers` | إصلاحات الاختبارات والـclippy وجدول الطبقات من `green-baseline` | يصلح اختبارات قديمة (docx، index، layout، latex) ويسجل الـcrates الجديدة في جدول الطبقات | `cargo xtask ci` أخضر على لينكس |
| ٧ | `features: print, notes, indexes` | `crates/layout`، `crates/engine`، `crates/doc`، `crates/docx`، `crates/pdf`، `crates/formats` | ميزات الطباعة والحواشي متعددة الطبقات والفهارس | اختبارات كل حزمة، وعينة PDF/DOCX مرفقة من البناء الفعلي، ومراجعة بصرية بالقائمة في البند ٤ |
| ٨ | `ui: ribbon and panels` | `crates/ui-egui`، `apps/wordcraft` | واجهة الشريط والألواح للميزات | CI ويندوز أخضر، وسكرين شوت للواجهة |

## ٦. ما لم يتحقق منه بعد

- بناء `d2e0004bf` كامل وتشغيل اختباراته (على لينكس)، وCI ويندوز `52995032148`.
- عينة القبول من البناء الفعلي (بند ٤).
- إعادة إنتاج الأيقونات بـ`resvg` نفسه.
- محتوى `vendor/harfbuzz-subset-sys/hb-src/` مقارنة بالـpatch الأصلي.
- الـflatpak: هل يتبنى فعلاً، وهل `target/release/wordcraft` مستخدم.

## ٧. شروط الدمج على `main` (ثلاثة، كلها لازم)

1. CI ويندوز أخضر، ورابط الـrun مرفق بالـPR.
2. دليل PDF أو سكرين شوت من البناء الفعلي على الـhead، مرفق بالـPR.
3. موافقة المستخدم الصريحة على الدمج.

ما فيش دمج قبل الشروط دي كلها.

## ٥. مراجعة قراءة فقط: Release وPrinting وPackaging lint (١ يناير ٢٠٢٧)

على `d2e0004bf`. لا تعديل كود، ولا دمج.

**Release / Git dependencies come from storytold** (run 53125798344)
- ما فيش annotation ولا سطر خطأ واضح في اللوج؛ الـjob بيفشل في الـstep اللي اسمه نفس اسم الـcheck، والاسم ده بييجي من workflow خارجي (`storytold/craft-common-actions`).
- `.cargo/config.toml` على الـhead كله مصادر git من storytold (egui، harfbuzz، winit، craft-libs، craft-ai-integrations، vectorcraft، winprint.rs)، بس فيه `[source.crates-io] replace-with = "vendored-sources"`.
- **فرضية، مش متحقق منها:** الـcheck بيرفض أي `replace-with` أو override على مستوى الـsource مش git من storytold، فيحسب `crates-io` نفسها مخالفة. ماقدرتش أقرأ الـcheck لأن الريبو الخارجي مش متاح للـsession ده.
- **أصغر إصلاح مقترح (لو الفرضية صح):** اختبار الـcheck على ملف config مُعدّل محليًا؛ ولو بيرفض `crates-io`، يتحط الـvendoring كـ`directory` source بدون `replace-with` على الـcrates-io، أو يتطلب استثناء في الـcheck داخل craft-common-actions (ده بره الريبو ويحتاج RFC).

**Print / gate (macos, windows)** (run 53002679321)
- الـannotation الحقيقي: `Gate timed out`، الـgate اتوقف بعد تجاوز الـtimeout، والـlog بيقول يشوف مجموعة "Processes running one minute before the gate timeout" ومجموعة "cargo test has been running for over 60 seconds" عشان يعرف الاختبار المعلّق.
- سطور `dev-codegen-units` و`env: expected KEY=VALUE` و`craft-i18n.rev` تظهر في اللوج كنص سكربت (`'$rev'` مش متوسعة)، فمش متحقق منها كسبب فشل.
- **السبب الجذري المحتمل:** اختبار معلّق أو بطيء، مش خطأ config. محتاج فحص مجموعة "has been running for over 60 seconds" في اللوج.
- **أصغر إصلاح مقترح:** نعرف اسم الاختبار المعلّق من الـlog أولاً، وبعدين نقرر (إصلاح الاختبار أو زيادة الـtimeout مع سبب). ممنوع نمسح الاختبار أو نعمل `#[ignore]` (قاعدة 31).

**Packaging lint** (runs 53002679230)
- **Windows installation policy**: annotation حقيقي: `Expected the app under the Astroword suite folder.` و`Compiled installer policy failed for x64 (exit 1).`
- **السبب المحتمل:** الـinstaller بيتبني تحت اسم `wordcraft` بينما الـpolicy بتتوقع مجلد `Astroword`. ده متسق مع إعادة التسمية (commit `linux-name` وpackaging names)، بس مش متحقق منه بدون فحص ملفات الـfixtures.
- **lint / Run packaging lint**: سطور `invalid actionlint-version` و`missing checksum` ظاهرة في اللوج بصيغة سكربت، فمش متحقق منها كسبب. محتاج فحص الـstep نفسه.
- **أصغر إصلاح مقترح:** تحديث الـexpected folder في الـpolicy ليطابق اسم المجلد الفعلي للـbuild، بعد التأكد من الاسم من الـlog.

**ملاحظة:** الـ`main` الحالي `f1fadb987`، وCI عليه ما اتشغلش بعد. الأرقام دي على `d2e0004bf`.

## ٦. الحالة النهائية (٢ يناير ٢٠٢٧، تحقق من GitHub)

- `main` = `ab2670eea` (الهاش النهائي). `78b196cc3` أصل داخل `main` (تم التحقق بعد `--unshallow`).
- CI `53238674006` على `ab2670eea`: **success** (gate ubuntu نجح، والباقي skipped حسب الـworkflow).
- Windows x64 (unsigned) run `53238672066` على `ab2670eea`: **success**، وله artifact `astroword-windows-x86_64-unsigned` (110435577 bytes). حجم الـzip في المسودة (110435287) مختلف، ومحتاج يتأكد إن الفرق بسبب الـwrapping بتاع الـartifact وإلا يتصحح.
- SonarCloud `53238674117` على `ab2670eea`: **success**.
- Release: **لم يشتغل بعد على `ab2670eea`**؛ آخر فشل على `d2e0004bf` (`53125798344`).
- PR #1: draft، مفتوح، غير مدموج.
- Releases منشورة على الريموت: `nightly-2026-12-09` و`astroword-v0.20.1-nightly.20261209.4` (pre-release). `v0.20.1` محلي فقط، ولا يوجد GitHub Release لـ`v0.20.1`.

### فشل Release وسبب رفض `replace-with` (قراءة فقط)

- الفحص خارجي في `storytold/craft-common-actions` (`release.yml` بيستدعي workflow من هناك). مش قادر أقرأ كوده من الـsession ده، فالسبب **مش متحقق منه بالكامل**.
- `.cargo/config.toml` على `main` فيه `[source.crates-io] replace-with = "vendored-sources"`، وكل مصادر git فيه من storytold.
- **السبب المرجّح:** الفحص بيرفض أي override على `crates-io` بـ`replace-with`، حتى لو كل مصادر git من storytold.
- **أصغر حل:** لازم نشوف نص الفحص أولاً. لو بيسمح باستثناء، نضيفه في `craft-common-actions` بـRFC. إزالة `replace-with` **تكسر البناء offline** للـvendored، فمش حل مقبول.
