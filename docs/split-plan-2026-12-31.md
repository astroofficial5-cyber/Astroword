# خطة فصل الكوميت d2e0004bf على main

الحالة وقت كتابة هذه الوثيقة:

- `origin/main` = `78b196cc3`
- `origin/green-baseline` = `d2e0004bf` (١١ كوميت فوق `main`، آخرها الكوميت الكبير `d2e0004bf` بتاريخ ٣٠ ديسمبر، ٢٠٢٦، فيه ١٩٩ ملف، ٨٧٨٢ سطر مضاف و٦٧٠ محذوف)

هذه الوثيقة خطة فقط. مفيش فيها تغيير كود، ومفيش دمج على `main`. كل PR من الخطة يتراجع ويتوافق عليه قبل الدمج.

## ١. ما يحتويه الكوميت (بالأرقام)

| الفئة | عدد الملفات | ملاحظة |
|---|---|---|
| كود في `crates/` و`apps/` | ١٣١ | crates: ui-egui (٤٧)، engine (٢٨)، doc (١١)، layout (٨)، docx (٦)، mcp (٦)، bookkit (٤)، formats (٤)، pdf (٣)، geom (٢)، control-key (١)، quran (١) = ١٢١؛ وapps/ (١٠) |
| `packaging/` | ٢٧ | معظمها تسمية الـbinary (`astroword`) وإعادة تسمية الأسماء الظاهرة |
| أصول ثنائية (PNG، ICO، ICNS) | ٢١ | أيقونات ولقطة شاشة `docs/images/review.png` |
| `vendor/` | ٦ | ملف ترخيص وchecksum وأربع ملفات OFL |
| `.github/workflows/` | ٣ | nightly-build وpackaging-lint وwindows-x64 |
| توثيق (`docs/`، `ATTRIBUTION.md`، `MODIFICATIONS.md`) | ١١ | |

## ٢. التحقق من كل بند من الكوميت

### ٢.١ الـworkflows (3 ملفات)
- `nightly-build.yml`: تغيير الاسم من `wordcraft` إلى `astroword` في اسم الأرشيف (`astroword-$VERSION-linux-x86_64-nightly.tar.gz`) وفي مقارنة `--version`. الاسم ده متطابق مع `packaging/linux/nightly.sh` (السطر ١٦) اللي بيكتب نفس الأرشيف. لو الاتنين اتغيروا مع بعض، المشكلة مش هتظهر.
- قسم `sonar` في `nightly-build.yml`: اتغيّر من `storytold/storytold_wordcraft` إلى `astroofficial5-cyber/astroofficial5-cyber_Astroword`. ده متطابق مع `sonar-project.properties` (الملف ده ما اتغيّرش في الكوميت، وكان أصلاً على `astroofficial5-cyber_Astroword`).
- `packaging-lint.yml` و`windows-x64.yml`: تعديلات صغيرة (+٢ و١/-١). ما اتفحصتش سطراً بسطر في هذه الوثيقة.

**الحكم:** التغييرات متسقة داخلياً، لكن قاعدة AGENTS رقم ١٧ (SHOULD) بتقول إن تغيير `.github/workflows/` يتعمل في PR منفصل لمراجعته. **التوصية:** PR مستقل اسمه «CI: follow the Astroword rename».

### ٢.٢ `vendor/` (6 ملفات)
- مصدر `craft-ui-contract` هو git dependency من `storytold/craft-libs` على الـrev `ad10c35ae545f0fb816364381a1a8154012b2359` (من `Cargo.lock`، السطر ٢٢٤١).
- التغيير الدلالي الوحيد هو `vendor/craft-ui-contract/icons/ATTRIBUTION.md`: تصحيح الترخيص لأيقونات Lucide (مشتقة من Feather وبعضها تحت MIT). التغيير ده **موثّق صراحةً** في `MODIFICATIONS.md` (السطر ٩٤).
- باقي الـ٥ ملفات: ملف `.cargo-checksum.json` (اتحدّث هاشه للملف المعدّل) وأربع ملفات ترخيص OFL للخطوط المضمّنة.
- **المشكلة:** `cargo vendor` بيستبدل محتوى المجلد بنسخة الـrev من `craft-libs`، فالتعديل اليدوي هيتمسح عند أي إعادة vendoring. الاستثناء ده مش قابل للاستمرار إلا لو صُلّح في `craft-libs` نفسها (قاعدة ٩ وقاعدة ١٠: rev move له PR منفصل).
- **تخطيط المجلدات:** الـhead فيه ٨٢ مجلد بالاسم والإصدار و٧٩٣ مجلد بالاسم بس. ومجلد `vendor/xml-1.4.0` ما زال موجود، وده الحل اليدوي اللي اتعمل في `b5ec4c19`. الإصلاح الصح (`cargo vendor --versioned-dirs`) موجود على فرع `vendor-versioned-dirs` (الكوميت `d12966634`) ومش على `green-baseline`.

**الحكم:** الـvendor لازم يتعاد بـ`cargo vendor --versioned-dirs` في PR منفصل، ويتضاف فيه الاستثناء الموثّق صراحةً (ATTRIBUTION) مع رابط لمشكلة `craft-libs` المطلوب فتحها. ما ينفعش يتدمج كجزء من الميزات.

### ٢.٣ الأصول الثنائية (٢١ ملف)
- `assets/app-icon/README.md` موجود. وفي `MODIFICATIONS.md` (السطر ٨٢) سطر «Attribution audit completed (2026-12-30)» بيغطي الأصول الـ٨٢ في `vendor/`.
- حسب تحليل تاني (مش متحقق منه هنا): الأيقونات مُصيّرة من `wordcraft.svg` بسكربتات التغليف، ولقطة `docs/images/review.png` من التطبيق نفسه.
- **ما اتحققتش منه:** لم أفتح كل ملف PNG/ICO/ICNS، ولم أعمل إعادة تصيير من `wordcraft.svg` للتأكد من تطابق الناتج. الادعاء ده مبني على الـREADME والـATTRIBUTION، مش على إعادة إنتاج.

**الحكم:** الـprovenance موثّق. التحقق من إعادة الإنتاج لازم يتعمل قبل الدمج. PR مستقل: «assets: attribute app icons and review screenshot».

### ٢.٤ إصلاحات التسمية (`packaging/`)
- `packaging/macos/package.sh` و`packaging/linux/package.sh`: الـbinary اتغير لـ`astroword` (تعليق السطر ٨١ في linux: «the packaged wordcraft command is retained for compatibility»). ده قرار مقصود، ومفيش خطأ فيه.
- **ملحوظة:** `packaging/linux/flatpak/ai.storyteller.wordcraft.yml` (السطر ١٠٧) لسه بيستخدم `target/release/wordcraft`. ده **مش متحقق منه** لأني ما اتأكدتش لو الـflatpak بيتبني فعلاً أو لو الحقل بيعتمد على الاسم القديم.

**الحكم:** PR مستقل صغير: «packaging: name the Astroword binary consistently». يضم إصلاح `flatpak` بعد التأكد منه.

### ٢.٥ الكود (`crates/` و`apps/`)
- ١٣١ ملف متوزعين على ١٢ crate. ui-egui وengine بيتداخلوا، فالفصل بالمسار مش كافي.
- **الاقتراح:** فصل الكود على ٣ مجموعات:
  1. **إصلاحات اختبارات ومسارات** (مثلاً توقيعات الاختبارات المتقادمة والـpdf/mcp): PR صغير، بيتبني ويختبر لوحده.
  2. **ميزات الطباعة والحواشي والفهارس** (layout، engine، doc، docx، pdf، formats): PR أكبر، بعد ما كل جزء يتجرب بدليل.
  3. **واجهة ui-egui**: PR منفصل بعد الميزات، لأنه بيعتمد عليها.
- كل مجموعة لازم تتبني على `main` نفسه، مش على الكوميت المدمج.

## ٣. ترتيب PRs المقترح

| # | الاسم | المحتوى | المطلوب قبل الدمج |
|---|---|---|---|
| ١ | docs: split plan (هذه الوثيقة) | `docs/split-plan-2026-12-31.md` فقط | مراجعة |
| ٢ | packaging: name the Astroword binary | `packaging/*` (بدون flatpak) | بناء macOS وlinux، ومراجعة `bash -n` |
| ٣ | CI: follow the Astroword rename | `.github/workflows/*` | CI ويندوز أخضر |
| ٤ | vendor: regenerate with --versioned-dirs | `vendor/` + ATTRIBUTION استثناء موثّق | `cargo vendor` مكرر بنفس النتيجة، وبناء لينكس |
| ٥ | assets: attribute icons and review screenshot | `assets/app-icon/`، `docs/images/` | إعادة إنتاج الأيقونات من `wordcraft.svg` |
| ٦ | fixes: tests and layers | الإصلاحات الصغيرة من `green-baseline` (clippy لكل حزمة، ٥ توقعات اختبارات، جدول الطبقات) | `cargo xtask ci` أخضر لينكس |
| ٧ | features: print, notes, indexes | `crates/layout`, `crates/engine`, `crates/doc`, `crates/docx`, `crates/pdf`, `crates/formats` | اختبارات كل حزمة، وسكرين شوت أو PDF من البناء الفعلي لكل ميزة |
| ٨ | ui: ribbon and panels | `crates/ui-egui`، `apps/wordcraft` | CI ويندوز أخضر، وسكرين شوت للواجهة |

## ٤. قائمة الدمج على main (checklist)

قبل أي دمج، كل البنود دي لازم تكون ✅:

- [ ] `cargo xtask ci` أخضر على لينكس للـPR (بالحزمة لوحدها)
- [ ] CI ويندوز (`windows-x64`) أخضر، ورابط الـrun مرفق
- [ ] دليل PDF أو سكرين شوت من البناء الفعلي لكل ميزة، مرفق بالـPR
- [ ] كل binary جديد له سطر في `ATTRIBUTION.md` (قاعدة ٢٤)
- [ ] ما فيش اسم crate أو مكتبة اتغير (تعليمة المستخدم الأولى)
- [ ] `vendor/` اتعاد بـ`cargo vendor` أو فيه استثناء موثّق صراحةً
- [ ] `.github/workflows/` في PR منفصل (قاعدة ١٧)
- [ ] PR واحد لكل موضوع (قاعدة ٨)
- [ ] لا تعديل على ملفات `LICENSE` أو `NOTICE`
- [ ] موافقة المستخدم الصريحة على الدمج

## ٥. ما لم يُتحقق منه في هذه الوثيقة

- لم يُبنَ الكوميت `d2e0004bf` ولم تُشغّل له اختبارات.
- لم يُشغّل CI ويندوز.
- لم تُصدَّر أي عينة PDF من البناء الفعلي.
- لم تُعاد إنتاج أيقونات `assets/app-icon/` من `wordcraft.svg`.
- لم يُفحص سطراً بسطر أي ملف `.yml` غير `nightly-build.yml`.
- ما اتأكدتش إن `packaging/linux/flatpak/ai.storyteller.wordcraft.yml` بيتبني فعلاً.

## ٦. تصحيحات لملاحظات سابقة

- `main` موجود على الـremote (`78b196cc3`)، وده مش «fork بدون main».
- تعديل الـvendor لـ`xml-1.4.0` ما زال موجوداً على `green-baseline`، والإصلاح الصح على `vendor-versioned-dirs` فقط. لازم ينتقل لأي PR على `main`.

## ملحق تصحيحي 2027-01-01 (حالة محدثة من GitHub مباشرة)

- `origin/main` و`origin/green-baseline` الآن عند `f1fadb98798fff5895cc5c6eb5bec73754507a90` (كوميت الأيقونة الجديدة فوق `d2e0004bf`). الـ`78b196cc3` أصل تاريخي داخل في `main`، فلا قرار رجوع (no rollback).
- أيقونة `wordcraft.svg` القديمة أُحيلت للتقاعد ونُقلت إلى `assets/app-icon/legacy/wordcraft-page-and-pen.svg` (و`ai.storyteller.wordcraft-scalable.svg`)؛ الأيقونة الحالية من zip المالك `astroword-icon.zip` بتاريخ 2027-01-01، والماستر `astroword-icon-1024.png` (SHA-256 `851b2e9e7d117e17780ae3ad79a30e38d43b393ed633f1b765ee99d9392661d1`). `packaging/icons.sh` يرفض الآن إعادة التوليد.
- فرع `vendor-versioned-dirs` له unrelated-history ويحتاج إعادة توليد `cargo vendor --versioned-dirs` على الـlock الحالي في PR منفصل لاحق — لا يُدمج في هذه الجولة.
- أدلة القبول ومسودة ملاحظات الإصدار موجودة في `docs/evidence-2026-12-31/` (REPORT.md، العينة PDF/DOCX للطبقات الثلاث، RELEASE-NOTES-DRAFT.md).
- هذا الفرع يبقى draft ولا يُدمج في هذه الجولة.
