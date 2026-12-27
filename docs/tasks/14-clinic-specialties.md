# Task 14 — Clinic specialties

Status: **phases 1–5 implemented; phase 6 pending**. Research and specification date: 2026-12-27.
Base: `codex/daily-clinic-work` (schema 10). New migrations start at `0011`.

## 1. Goal

The clinic chooses its specialty during first setup or later in Settings. The choice decides which clinical sections, measurements and forms the doctor sees for **new work**. Changing it:

- shows the sections of the new specialty;
- hides the sections that no longer apply;
- **never deletes, rewrites or converts anything already recorded**. Old records stay readable under "Earlier records" and become editable again if the specialty is switched back.

## 2. Decisions

| # | Decision | Reason |
| --- | --- | --- |
| D1 | A clinic has one **primary** specialty and up to 5 **additional** ones. Setup asks only for the primary. | Egyptian products serve single clinics and multi-specialty centres. One doctor should still have only one question to answer. |
| D2 | Existing clinics become `general` on upgrade. | It keeps the whole medical screen they have today. Practitioner specialty is free text and must not be guessed from. |
| D3 | Specialties and forms live in one versioned catalogue file shipped with the app, not in the database. | One definition for Rust validation and the React form; no form builder to secure. |
| D4 | Forms are independent of specialties; a specialty lists the forms it uses. | Orthopaedics and physiotherapy share the joint form, so switching between them hides nothing they share. |
| D5 | Records of an inactive form are read-only, not hidden completely. | The doctor must be able to see history; new edits belong to the current specialty. |
| D6 | The app records and calculates dates, ratios and counts. It does not diagnose, grade, colour or call a value normal/abnormal. | No reviewed clinical rules exist in this project. |
| D7 | Doctor/admin only for every clinical record. Reception sees the clinic's specialty name only. | Same rule as medical profile and measurements. |
| D8 | Payments, prepaid session packages, stock, WhatsApp and AI are outside this task. | They are common in the market but are separate product areas; the app has no billing yet. |

## 3. Egyptian market findings

Read on 2026-12-27. These are vendors' own marketing pages. They show what is *sold* to each specialty; they were not tried and their numbers were not verified.

| Specialty | What vendors add beyond a general file | Source |
| --- | --- | --- |
| Nutrition | Weight/BMI curve against a goal, waist, hip, fat and muscle mass, diet plan, stage photos | [TabibSoft](https://tabibsoft.com/specialties/nutrition), [Smart Clinic](https://www.smartclinicplus.com/ar/specialties/nutrition), [3yadty](https://www.3yadty.com/nutrition-clinic-software) |
| Dental | FDI chart with history per tooth, multi-stage plan, orthodontic/implant stages, lab work | [TabibSoft](https://tabibsoft.com/specialties/dentistry), [Smart Clinic](https://www.smartclinicplus.com/ar/specialties/dental) |
| Obstetrics/gynaecology | LMP → EDD and week, antenatal visit rows (BP, weight, fetal heart, position, fluid, placenta), BPD/HC/AC/FL, separate infertility and gynaecology forms | [Smart Clinic](https://www.smartclinicplus.com/ar/specialties/obgyn), [TabibSoft](https://tabibsoft.com/specialties/obstetrics) |
| Paediatrics | Weight, length, head circumference, vaccination record, milestones, siblings | [Smart Clinic](https://www.smartclinicplus.com/ar/specialties/pediatrics), [TabibSoft](https://tabibsoft.com/specialties/children) |
| Dermatology/laser | Structured lesion description, treated areas, device settings and pulses, filler/botox amounts, before/after photos | [TabibSoft](https://tabibsoft.com/specialties/dermatology), [Smart Clinic](https://www.smartclinicplus.com/ar/specialties/dermatology) |
| Physiotherapy | Initial assessment (pain, range, strength), sessions done/remaining, home exercises | [TabibSoft](https://tabibsoft.com/specialties/physiotherapy), [Smart Clinic](https://www.smartclinicplus.com/ar/specialties/physiotherapy) |
| Ophthalmology | Every value per eye; refraction, IOP history, slit lamp | [TabibSoft](https://tabibsoft.com/specialties/ophthalmology), [Smart Clinic](https://www.smartclinicplus.com/ar/specialties/ophthalmology) |
| Internal medicine | Blood sugar/HbA1c, kidney, liver and lipid results compared over time | [TabibSoft](https://tabibsoft.com/specialties/internal), [Smart Clinic](https://www.smartclinicplus.com/ar/specialties/general) |
| Cardiology | Blood pressure over time, ECG and echo results, long-term medicines | [TabibSoft](https://tabibsoft.com/specialties/cardiology) |
| Orthopaedics | Tests chosen by joint, range in degrees, pain at rest/effort, fracture and cast record | [TabibSoft](https://tabibsoft.com/specialties/orthopedics) |
| ENT | Audiometry, tympanometry, endoscopy, small operations | [TabibSoft](https://tabibsoft.com/specialties/ent) |
| Urology | Urine/culture, PSA over time, cystoscopy | [TabibSoft](https://tabibsoft.com/specialties/urology) |
| Neurology | Seizure/headache log, GCS, NIHSS, strength 0–5 per limb | [TabibSoft](https://tabibsoft.com/specialties/neurology) |
| Psychiatry | Rating-scale totals over time, stronger privacy, session plan | [TabibSoft](https://tabibsoft.com/specialties/psychiatry), [3yadty](https://www.3yadty.com/psychiatry-clinic-software) |
| General surgery | Pre-operative list, operation record, wound follow-up | [TabibSoft](https://tabibsoft.com/specialties/general-surgery) |

Two useful comparisons:

- [Kashf w Roshetta](https://kashfwroshetta.com/) describes a specialty as *settings* (examination form, vital signs) and not as a separate program, with right/left fields. That is the approach used here.
- 3yadty says openly that it has no [tooth chart](https://www.3yadty.com/dental-clinic-software), [EDD calculator](https://www.3yadty.com/gynecology-clinic-software) or [eye measurement fields](https://www.3yadty.com/ophthalmology-clinic-software) yet. These three are therefore a real difference, not a basic feature everyone has.

Clinical form references: [physiotherapy evaluation form](https://www.physio-pedia.com/images/9/99/ORTHOPEDIC_PHYSIOTHERAPY_EVALUATION_FORM_WM.pdf) (active/passive range, right/left), [eye record form](https://seattlecenter.org/wp-content/uploads/2026/03/2026-FRM-Vision-Record_Watermark.pdf) (Sph, Cyl, Axis, Add, BCVA), [laser record template](https://pabau.com/templates/gentlelase/) (spot, fluence, pulse, passes per area), [body measurements guideline](https://www.albertahealthservices.ca/assets/info/nutrition/if-nfs-ng-body-measurements.pdf).

### Findings that limit the first version

1. **Vaccination schedule: sources disagree.** [El Balad](https://www.elbalad.news/7187480) and [El Watan](https://www.elwatannews.com/news/details/8372063) list BCG, hepatitis B, oral/injected polio, pentavalent, MMR at 12 and 18 months and a DPT booster. [Clinit](https://clinit.app/ar/blog/egypt-moh-vaccination-schedule-2026) puts MMR at 9 months and adds rotavirus and pneumococcal. A ministry source also told [El Watan](https://www.elwatannews.com/news/details/8385168) that the schedule will change. No official ministry text was found. → Record doses actually given; do not calculate due or late doses.
2. **WHO growth curves.** WHO [publications are CC BY-NC-SA](https://www.who.int/about/policies/publishing/copyright), which excludes commercial use without permission; the terms of the raw tables were not confirmed. → Do not embed WHO curves or percentiles. Show the child's own values over time.
3. **Psychiatric scales.** Reuse terms for question wording and Arabic translations were not confirmed. → Store scale name, date and total typed by the doctor. Do not ship question text or severity labels.
4. **Privacy law.** [Law 151/2020 and its regulations](https://eg.andersen.com/wp-content/uploads/2026/02/Law-No.-151-of-2020.pdf) (unofficial translation) treat health data and all children's data as sensitive, and require a licence/permit and explicit written consent, a guardian's for a child, unless the law allows otherwise. More structured medical data makes this more important. The owner needs a lawyer's answer before release; this task makes no compliance claim.

## 4. Specialties in the first version

| ID | Arabic | English | Forms (section 6) |
| --- | --- | --- | --- |
| `general` | ممارسة عامة | General practice | `examination`, `lab_results` |
| `internal` | باطنة وسكر وغدد | Internal medicine, diabetes and endocrine | `examination`, `lab_results`, `diabetes_followup` |
| `nutrition` | تغذية وسمنة | Nutrition and obesity | `nutrition_plan`, `nutrition_followup`, `lab_results` |
| `dental` | أسنان | Dentistry | `tooth_record`, `dental_plan`, `dental_session` |
| `obgyn` | نساء وتوليد | Obstetrics and gynaecology | `pregnancy`, `antenatal_visit`, `obstetric_ultrasound`, `gynecology_visit`, `infertility_cycle`, `lab_results` |
| `pediatrics` | أطفال | Paediatrics | `growth_visit`, `vaccination`, `development_note`, `examination`, `lab_results` |
| `dermatology` | جلدية وليزر وتجميل | Dermatology, laser and cosmetic | `skin_examination`, `laser_course`, `laser_session`, `injection_session` |
| `physiotherapy` | علاج طبيعي | Physiotherapy | `therapy_course`, `joint_assessment`, `therapy_session` |
| `orthopedics` | عظام | Orthopaedics | `joint_assessment`, `injury_record`, `procedure_record`, `examination` |
| `ophthalmology` | عيون | Ophthalmology | `eye_examination`, `procedure_record` |
| `cardiology` | قلب وأوعية دموية | Cardiology | `cardiac_investigation`, `lab_results`, `examination` |
| `ent` | أنف وأذن وحنجرة | ENT | `ent_examination`, `hearing_test`, `procedure_record` |
| `urology` | مسالك وذكورة | Urology and andrology | `urology_visit`, `semen_analysis`, `lab_results`, `procedure_record` |
| `neurology` | مخ وأعصاب | Neurology | `neurology_examination`, `attack_log`, `scale_score` |
| `psychiatry` | نفسية | Psychiatry | `therapy_course`, `scale_score` |
| `general_surgery` | جراحة عامة | General surgery | `procedure_record`, `wound_followup`, `examination`, `lab_results` |

Oncology (chemotherapy doses and cycles), speech therapy, chest, nephrology, rheumatology and fertility laboratories are **later**. They choose `general` or `internal` for now; the setup help text says so.

## 5. Measurements

The seven existing measurements stay in `patient_measurements`. New shared fields, stored in the same dated row:

| Key | Unit | Accepted range* |
| --- | --- | --- |
| `spo2Percent` | % | 0–100 |
| `respiratoryRate` | /min | 0–200 |
| `waistCm`, `hipCm`, `chestCm` | cm | >0–400 |
| `neckCm`, `armCm`, `thighCm`, `headCircumferenceCm` | cm | >0–200 |
| `bodyFatPercent` | % | 0–100 |
| `muscleMassKg` | kg | 0–500 |
| `bodyWaterL` | L | 0–500 |
| `visceralFatLevel` | device level | 0–100 |

\* All ranges in this file only catch typing mistakes. They are not normal ranges.

Fields offered in a **new** measurement. BP = systolic/diastolic.

| Specialty | Fields |
| --- | --- |
| general, internal, general_surgery | all seven existing, SpO₂, respiratory rate; internal also waist |
| nutrition | weight, height, BP, glucose, waist, hip, chest, neck, arm, thigh, fat, muscle, water, visceral fat |
| dental | BP, pulse, glucose |
| obgyn | BP, weight, height, pulse, temperature, glucose |
| pediatrics | weight, height, head circumference, temperature, pulse, SpO₂, respiratory rate, BP |
| dermatology | weight, height |
| physiotherapy | BP, pulse, weight, height, SpO₂ |
| orthopedics | weight, height, BP |
| ophthalmology | BP, glucose |
| cardiology | BP, pulse, weight, height, SpO₂, glucose, waist |
| ent | temperature, BP, weight |
| urology | BP, temperature, weight, glucose |
| neurology, psychiatry | BP, pulse, weight, height; neurology also temperature and glucose |

Rules:

- With several specialties, offer the union, in catalogue order.
- History always displays every stored value, including fields not offered now.
- Correcting an old row offers the current fields **plus every field that already has a value** in that row. Nothing may be cleared silently.
- Calculated, never stored: BMI; waist-to-hip ratio when both values are in the same row.

## 6. Form catalogue

Field types: `number(unit, min–max)`, `int`, `date`, `text` (200 characters), `long` (4,000), `choice`, `multi`, `rows` (repeatable group, one level, maximum 40 rows). `R/L` means separate `right` and `left` values, never one shared value. Bold = required. Every form has an optional `notes` (`long`) and must contain at least one non-note value unless a required field is listed.

Two kinds:

- **course**: something that lasts (a pregnancy, a treatment plan). Has a start date, open/closed status and optional end date.
- **entry**: one dated record. May belong to a course and may be linked to one of the patient's appointments.

"With measurements" means the entry dialog also shows those measurement fields. Measurements are optional. When entered on creation, both are saved in one transaction as one normal measurement row, and a visit may contain only measurements if the form has no required field.

### Shared

| Form | Kind | Fields |
| --- | --- | --- |
| `examination` | entry | complaint `long`; examination `long`; assessment `long`; plan `long` |
| `lab_results` | entry | sampleDate `date`; laboratory `text`; **results** `rows`: **test** `text`, **value** `text`, unit `text`, laboratoryReference `text` (copied from the paper; never interpreted). The form suggests names from the specialty: internal HbA1c, fasting/2-hour glucose, creatinine, urea, ALT, AST, cholesterol, LDL, HDL, triglycerides, TSH; urology PSA, urine culture; obgyn Hb, blood group, TSH, AMH, FSH, LH, E2, prolactin |
| `procedure_record` | entry | **procedure** `text`; side `choice` right/left/both/not applicable; surgeon `text`; place `text`; anaesthesia `choice` none/local/regional/sedation/general; findings `long`; implantDetails `long`; complications `long`; followUpDate `date` |
| `scale_score` | entry | **scaleName** `text` (suggestions: psychiatry PHQ-9, GAD-7, Y-BOCS; neurology GCS, NIHSS); **total** `number` 0–1000; maximum `number` 0–1000 |

### Nutrition

| Form | Kind | Fields |
| --- | --- | --- |
| `nutrition_plan` | course | goal `text`; targetWeightKg `number` >0–500; targetDate `date`; dailyKcal `int` 0–20000; proteinG, carbohydrateG, fatG `number` 0–2000; mealPlan `long`; foodAllergiesAndDislikes `long`; activityPlan `long` |
| `nutrition_followup` | entry, with measurements (all nutrition fields) | adherence `int` 0–10; hunger `int` 0–10; sleepHours `number` 0–24; waterL `number` 0–20; difficulties `long`; planChange `long` |

### Dentistry

| Form | Kind | Fields |
| --- | --- | --- |
| `tooth_record` | entry | **tooth** `choice` FDI 11–18, 21–28, 31–38, 41–48, 51–55, 61–65, 71–75, 81–85; surfaces `multi` mesial/occlusal-incisal/distal/buccal-labial/lingual-palatal; **status** `choice` finding/planned/done; **condition** `choice` caries, filling, root canal, crown, bridge, implant, extraction, missing, fracture, mobility, impacted, orthodontic, other; description `text` |
| `dental_plan` | course | **type** `choice` general/orthodontic/implant/prosthetic/periodontal/other; stages `rows`: **stage** `text`, plannedDate `date`, done `choice` yes/no; plannedSessions `int` 1–200 |
| `dental_session` | entry (may belong to a plan) | teeth `multi` FDI; workDone `long`; labWork `rows`: **item** `text`, laboratory `text`, shade `text`, sentDate `date`, receivedDate `date`; nextStep `long` |

A tooth keeps its full dated history. The chart shows the latest record by date, then creation time. Adding a treatment never overwrites the earlier finding.

### Obstetrics and gynaecology

| Form | Kind | Fields |
| --- | --- | --- |
| `pregnancy` | course | lmpDate `date`; cycleDays `int` 20–45, default 28; eddOverride `date`; eddBasis `choice` lmp/ultrasound/ivf; gravida, para, abortions `int` 0–30; previousCaesareans `int` 0–20; bloodGroup `choice` A/B/AB/O; rhesus `choice` positive/negative; riskNotes `long`; when closed: outcome `choice` vaginal birth/caesarean/miscarriage/ectopic/other, outcomeDate `date`, babies `rows`: sex `choice` female/male, weightG `int` 100–10000. LMP **or** EDD override is required |
| `antenatal_visit` | entry in a pregnancy, with measurements (BP, weight) | fetalHeartRate `int` 0–300; presentation `choice` cephalic/breech/transverse/oblique/not determined; fundalHeightCm `number` 0–60; oedema `choice` no/yes; urineProtein `choice` not done/negative/trace/+/++/+++; fetalMovement `choice` present/reduced/absent/not assessed; nextVisitPlan `long` |
| `obstetric_ultrasound` | entry in a pregnancy | fetuses `rows` (max 6): **label** `text`, crlMm, bpdMm, hcMm, acMm, flMm `number` 0–600, estimatedWeightG `int` 0–10000, heartActivity `choice` seen/not seen, presentation as above; placenta `text`; amnioticFluidIndexCm `number` 0–60; report `long` |
| `gynecology_visit` | entry | lmpDate `date`; cycleDays `int` 10–120; bleeding `choice` none/light/moderate/heavy; pain `int` 0–10; contraception `text`; examination `long`; ultrasoundReport `long`; plan `long` |
| `infertility_cycle` | course | **cycleStart** `date`; treatment `long`; follicles `rows`: **date** `date`, side `choice` right/left, sizeMm `number` 0–100, endometriumMm `number` 0–50; triggerDate `date`; procedureDate `date`; result `choice` pending/positive/negative/cancelled |

Calculated, never stored: EDD = LMP + 280 days + (cycle − 28), unless `eddOverride` exists; gestational age in whole weeks + days on the *record's* date; for a closed pregnancy, use its outcome date rather than today. Always show the basis ("from last period" or "date entered by the doctor"). Before LMP or after 45 weeks show "check the dates", not a number.

The pregnancy section must not depend on, guess or require the patient's sex if it is not recorded.

### Paediatrics

| Form | Kind | Fields |
| --- | --- | --- |
| `growth_visit` | entry, with measurements (weight, height, head circumference, temperature) | feeding `choice` breast/formula/mixed/solid/not applicable; birthWeightG `int` 200–10000; gestationWeeksAtBirth `int` 20–45; concerns `long`; examination `long` |
| `vaccination` | entry | **vaccine** `text` with suggestions BCG, Hepatitis B, OPV, IPV, Pentavalent, MMR, DPT, Rotavirus, Pneumococcal, Meningococcal, Varicella, Influenza, Hepatitis A; doseLabel `text`; **givenOn** `date`; site `text`; batch `text`; source `choice` given here/from card/told by family; reaction `long` |
| `development_note` | entry | grossMotor, fineMotor, language, social `long` |

Show age on the record's date in years/months/days from the recorded birth date; show nothing when it is missing. Text states that vaccination history is not a due-dose reminder.

### Dermatology, laser and cosmetic

| Form | Kind | Fields |
| --- | --- | --- |
| `skin_examination` | entry | sites `text`; primaryLesion `multi` macule/patch/papule/plaque/nodule/vesicle/bulla/pustule/wheal/other; secondaryChange `multi` scale/crust/erosion/ulcer/fissure/scar/atrophy/lichenification/none; colour, border, arrangement `text`; description `long`; assessment, plan `long` |
| `laser_course` | course | **purpose** `text`; areas `text`; skinType `choice` I–VI; plannedSessions `int` 1–100; cautions `long` |
| `laser_session` | entry (may belong to a course) | **device** `text`; wavelengthNm `int` 100–20000; areas `rows`: **area** `text`, spotMm `number` 0–100, fluenceJcm2 `number` 0–1000, pulseMs `number` 0–10000, passes `int` 0–100, pulses `int` 0–1000000; cooling `text`; reaction `long`; aftercare `long` |
| `injection_session` | entry | items `rows`: **product** `text`, **area** `text`, amount `number` 0–10000, unit `choice` ml/units/mg, batch `text`, expiry `date`; reaction `long` |

Never suggest a device setting or dose. Photos use existing attachments (category `photo`).

### Physiotherapy and orthopaedics

| Form | Kind | Fields |
| --- | --- | --- |
| `therapy_course` | course | **problem** `text`; goals `long`; plannedSessions `int` 1–300; precautions `long`; homeProgramme `long`. In psychiatry the label is "Treatment plan" and `homeProgramme` is not offered |
| `joint_assessment` | entry (may belong to a course) | painRest, painEffort `int` 0–10; movements `rows`: **region** `choice` neck/shoulder/elbow/wrist/hand/upper back/lower back/hip/knee/ankle/foot/other, **movement** `text`, side `choice` right/left/midline, activeDeg, passiveDeg `number` −180–360, strength `choice` 0–5; tests `rows`: **test** `text`, side as above, result `choice` positive/negative/not done; function `long`. Test suggestions for the knee: Lachman, anterior drawer, McMurray, Apley, Thessaly, valgus stress, varus stress |
| `therapy_session` | entry in a course | painBefore, painAfter `int` 0–10; treatments `multi` exercise/manual therapy/electrotherapy/ultrasound/heat/cold/laser/shockwave/traction/taping/other; details `long`; tolerance `long`; homeExercises `long` |
| `injury_record` | entry | **site** `text`; side `choice` right/left/midline; injuryDate `date`; type `choice` fracture/dislocation/sprain/tear/other; openInjury `choice` yes/no/not assessed; treatment `choice` observation/splint/cast/operation/other; castAppliedOn, castDueOffOn `date`; description `long` |

Calculated: sessions recorded and, only if `plannedSessions` exists, remaining. If more are recorded than planned, show the real count; never show a negative number or block the entry.

### Ophthalmology — `eye_examination` (entry)

All `R/L`: vaUnaided, vaCorrected, vaPinhole `choice` (6/60, 6/36, 6/24, 6/18, 6/12, 6/9, 6/6, 6/5, 5/60, 4/60, 3/60, 2/60, 1/60, CF, HM, PL, NPL); sphere `number` −40–40 D; cylinder `number` −20–20 D; axis `int` 0–180; add `number` 0–10 D; iopMmHg `number` 0–100; anteriorSegment, lens, fundus `long`.
Shared: refractionType `choice` subjective/cycloplegic/final; iopMethod `text`; pupillaryDistanceMm `number` 0–100; plan `long`.
Axis is required when cylinder is not zero, and only then meaningful. Always show the sign (`+1.25`, `-0.50`). Right and left stay in fixed labelled columns in Arabic and English.

### Remaining forms

| Form | Kind | Fields |
| --- | --- | --- |
| `diabetes_followup` | entry, with measurements (BP, weight, glucose, waist) | homeReadings `long`; hypoglycaemiaEpisodes `int` 0–1000; footExamination `long`; eyeExaminationDate, kidneyTestDate `date`; plan `long` |
| `cardiac_investigation` | entry, with measurements (BP, pulse) | **type** `choice` ECG/echocardiogram/stress test/Holter/ABPM/angiography/other; ejectionFractionPercent `number` 0–100; result `long`; plan `long` |
| `ent_examination` | entry | earRight, earLeft, nose, throat, larynx, neck, endoscopy, plan `long` |
| `hearing_test` | entry | thresholds `rows`: **side** `choice` right/left, **conduction** `choice` air/bone, **frequencyHz** `choice` 250/500/1000/2000/3000/4000/6000/8000, **thresholdDb** `number` −20–140; tympanogramRight, tympanogramLeft `choice` A/As/Ad/B/C/not done; report `long` |
| `urology_visit` | entry | symptoms `long`; urinaryFrequencyDay, nocturia `int` 0–100; residualVolumeMl `number` 0–5000; prostateVolumeMl `number` 0–1000; stoneDetails `long`; examination `long`; cystoscopyReport `long`; plan `long` |
| `semen_analysis` | entry | abstinenceDays `int` 0–365; volumeMl `number` 0–50; concentrationMillionPerMl `number` 0–2000; totalMotilityPercent, progressiveMotilityPercent, normalFormsPercent `number` 0–100; report `long` |
| `neurology_examination` | entry | consciousness, cranialNerves, sensation, reflexes, coordination, gait `long`; strength `rows`: **limb** `choice` right arm/left arm/right leg/left leg, **grade** `choice` 0–5; plan `long` |
| `attack_log` | entry | **type** `choice` seizure/headache/dizziness/other; attacks `int` 1–10000; periodStart, periodEnd `date`; severity `int` 0–10; durationText, triggers `text`; description `long` |
| `wound_followup` | entry | site `text`; lengthCm, widthCm, depthCm `number` 0–200; discharge `text`; stitchesRemovedOn `date`; description `long`; plan `long` |

**Psychiatry:** conversation content belongs in the existing encrypted confidential notes. The psychiatry screen says this and links there. `therapy_course` and `scale_score` are not encrypted.

## 7. Storage

`src/features/specialties/catalogue.json` is the only definition: TypeScript imports it, Rust embeds it with `include_str!`. It holds specialties, form IDs, form versions, field keys, types, limits, choices and required flags. Labels are translation keys in both locale files.

Catalogue rules: IDs and field keys are permanent. A field that is no longer wanted is marked `retired`, never removed, renamed, re-typed or given a new unit; it stays readable. Any change raises the form's version.

| Migration | Contents |
| --- | --- |
| `0011_clinic_specialties.sql` | `clinic_specialties(specialty_id PK, is_primary, position)`, unique index allowing one primary; one seeded row `general`/primary; `clinic_settings.specialties_revision INTEGER NOT NULL DEFAULT 1` |
| `0012_extended_measurements.sql` | Adds `extra_json` (validated JSON object, default `{}`). The current CHECK rejects a row holding only, for example, head circumference, so the table is rebuilt and copied inside the migration with every ID, author, time and revision unchanged, and the index recreated |
| `0013_clinical_records.sql` | `clinical_courses` and `clinical_entries` |

Both record tables: `id`, `patient_id` (cascade), `template_id`, `template_version`, `values_json` (JSON object, at most 64 KB), `author_staff_user_id` (set null), `revision`, `created_at`, `updated_at`. Courses add `status`, `started_on`, `ended_on`. Entries add `recorded_at`, `course_id`, `appointment_id` (set null). A composite foreign key `(course_id, patient_id)` guarantees that an entry and its course belong to the same patient. Indexes by patient and date, and by course. No specialty ID is stored on a record: whether it is active follows from the catalogue and the current selection.

## 8. Commands

| Command | Roles | Notes |
| --- | --- | --- |
| `specialties_get` | all signed-in | Selection and revision; no patient information |
| `specialties_preview` | admin | Sections added/hidden, and number of existing records per hidden form; counts only |
| `specialties_save` | admin | Loaded revision required; known IDs, one primary, no duplicates, at most 5 additional |
| `clinical_records_list` | doctor/admin | One patient, paged; states `editable` per record |
| `clinical_course_save`, `clinical_entry_save` | doctor/admin | Create/update; author or admin may update |
| `clinical_course_delete`, `clinical_entry_delete` | author or admin | Explicit confirmation; a course with entries is refused |

`bootstrap_first_admin` gains a required specialty ID, saved in its existing transaction.

Every write runs in an IMMEDIATE transaction that rechecks the fresh role, the **current** selection, patient, course/appointment ownership, revision and the full value set against the catalogue. Stable errors include `SPECIALTY_INVALID`, `SPECIALTY_STALE`, `CLINICAL_INVALID`, `CLINICAL_STALE`, `CLINICAL_FORM_INACTIVE`, `CLINICAL_COURSE_CLOSED`, `CLINICAL_COURSE_HAS_ENTRIES`. Audit rows contain IDs and form ID only, never values.

## 9. What switching does

| Item | After switching |
| --- | --- |
| Patients, appointments, queue, profile, allergies, attachments, confidential notes | unchanged |
| Records of a form both specialties use | unchanged and editable |
| Records of a form no longer active | kept; listed under "Earlier records", read-only, with author, date and all values |
| Open courses of an inactive form (for example a pregnancy) | stay open and unchanged; read-only until switched back |
| Measurements | all stored values visible; only the current specialty's fields offered for new rows |
| A dialog open on another session when the switch happens | save refused with `CLINICAL_FORM_INACTIVE`; typed text remains visible for copying |
| Switching back | everything reappears as it was, editable by the same author/admin rule |

The settings page shows the preview before confirmation: "will appear", "will be hidden from new work", "kept: N records". It suggests *adding* a specialty when the clinic really serves both.

## 10. Screens

- **Setup:** one required specialty choice after name/username/password, no preselection, helper text "You can change this later. Nothing recorded is deleted".
- **Settings → new "Specialty" tab:** primary, additional specialties, preview, confirmation. Doctors may view it read-only if they can open Settings today; do not widen page access.
- **Patient page:** order is allergies → open courses → specialty forms → measurements → profile → attachments → earlier records. "Earlier records" is shown only when there are some.
- **Forms** come from one generic renderer. Custom views only for the tooth chart, pregnancy summary, eye right/left table and the simple trend chart.
- **Trend chart:** one numeric measurement or IOP R/L over time, from at least two dated values, with a readable table alternative. No target zones except the plan's own target weight.
- The tooth chart is operable by keyboard and does not rely on colour alone. Tooth positions do not mirror in Arabic; the patient's right/left labels are always visible. New artwork goes through `src/icons`.

## 11. Backups and compatibility

- 0.2.0 (schema 5), schema 4 and branch schema 6–10 databases/backups must still open and restore, ending as `general`.
- A restored backup brings its own specialty selection.
- Validate required new tables/columns by schema version in `validate_restore_candidate`, never in `REQUIRED_TABLES`.
- Danger Zone removes clinical records with patients and keeps the clinic's specialty choice.
- Records stay out of CSV, existing printouts, global search and notifications.

## 12. Implementation tasks

- [x] **Phase 1 — Selection.** Catalogue file and its consistency tests; migration 0011; get/preview/save; setup choice; Settings tab.
- [x] **Phase 2 — Measurements.** Migration 0012; extended fields; per-specialty offering; safe correction of old rows; ratio; trend chart.
- [x] **Phase 3 — Record engine.** Migration 0013; commands; generic renderer; courses; earlier records; all forms except the special views below.
- [x] **Phase 4 — Mothers, children and eyes.** Pregnancy calculations and summary, antenatal rows, growth visit, vaccination history, eye R/L table.
- [x] **Phase 5 — Dentistry.** Tooth chart, plan stages, session and lab work.
- [x] **Phase 6 — Switching proof.** Full switch-and-return tests over every specialty, upgrade/restore matrix, documentation.

## 13. Acceptance checks

1. A new clinic cannot finish setup without a specialty; an upgraded clinic is `general` and loses no field.
2. For **every ordered pair** of the 16 specialties: switch A → B → A leaves every row of courses, entries and measurements byte-for-byte unchanged, including revision and update time.
3. After A → B, forms not in B refuse create, update and delete from the native command, not only in the interface.
4. Correcting a measurement with hidden values keeps those values.
5. An unknown, retired or wrongly typed field, wrong unit range, extra key, oversize text, or another patient's course/appointment is refused natively.
6. Two administrators saving specialties from the same revision: the second is refused.
7. Reception and signed-out callers receive no clinical record, count or value.
8. Entry plus measurement: a failure in either leaves neither.
9. EDD/week tests cover leap years, year end, 21/28/35-day cycles, override, closed pregnancy and impossible dates.
10. The same tooth with finding → planned → done shows three history rows and one current state.
11. Every catalogue item has Arabic and English labels; the build of both type sides agrees with the catalogue in tests.

## 14. Before release

- A doctor of each specialty should review its fields and Arabic medical terms. The lists come from public pages and forms, not from observing Egyptian clinics.
- The owner should get legal advice on Law 151/2020.
- Later candidates: printing a diet plan or glasses prescription, before/after photo comparison, reviewed vaccination reminders, licensed growth curves, prepaid sessions with billing, custom forms, more specialties.

## 15. Implementation report — phase 1

Branch `codex/clinic-specialties` starts at `876ffd4` on `codex/daily-clinic-work`. That tip already committed this specification and task 13's review follow-up. The tracked tree was clean; only the existing untracked `.mece/` directory was present and it remains untouched.

Phase-1 commit: `feat: add clinic specialty selection with shared catalogue` (the commit containing this report). **This is a completed phase checkpoint, not completion of task 14. Phases 2–6 have not started.** Current schema is **11**; minimum restorable schema remains **4**.

### Changes and files

- `src/features/specialties/catalogue.json` defines all 16 specialties, 35 version-1 forms, fields and nested rows, required flags, limits, choices, course links, specialty-specific suggestions, psychiatry's treatment-plan label/home-programme restriction, and 20 ordered measurement fields. These are definitions for the later phases; the new forms and extra measurements are not yet writable. Rust embeds this exact file with `include_str!`; TypeScript imports it. Catalogue types, ordered-union helpers, selection validation, typed repository/service and stable error mapping live beside it.
- `src-tauri/migrations/0011_clinic_specialties.sql` adds only `clinic_specialties`, its single-primary/position constraints, the explicit `general` seed, and `clinic_settings.specialties_revision`. No practitioner text is interpreted. Migrations 0001–0010, dependencies, Tauri configuration, CSP, capabilities and `REQUIRED_TABLES` are unchanged.
- `src-tauri/src/data/specialties.rs` implements `specialties_get` for all saved-session roles and admin-only `specialties_preview`/`specialties_save`. The latter commands resolve fresh authorization and selection under IMMEDIATE transactions. Unknown/duplicate IDs, more than five additional choices, damaged selections and stale revisions fail closed. Preview returns added/hidden forms and measurement fields in catalogue order; hidden-record counts use only form IDs, with no values read. Before schema 13 those counts are zero because no clinical-record tables exist. Once those tables exist, both are counted. Save modifies only the selection and its revision, with an IDs-only audit in the same transaction; patient and clinical rows are not rewritten.
- `src-tauri/src/lib.rs` and `database.rs` register schema 11 and its commands. Restore checks the new table/columns only for schema 11 onward, preserving schema-4–10 compatibility. Bootstrap now takes a required known specialty and saves it alongside the first administrator, audit and session in one IMMEDIATE transaction. A failure in any part leaves no partial setup.
- `src/components/specialties/{SpecialtySelect,SpecialtySettings}.tsx`, `src/pages/AuthPages/ClinicAuth.tsx`, the auth provider/service and the existing Settings page add an initially empty required setup choice and the Specialty tab. The tab supports one primary and up to five additional choices, explicit preview followed by confirmation, kept-record counts, a suggestion to add a specialty when both are served, and explicit reload after a conflict. Refused saves preserve the choices. Obsolete initial loads are ignored; loaded choices are not reset by changing language. Settings access remains administrator-only as before; page access was not widened.
- English/Arabic labels, units, options, suggestions, helper text and errors are in `src/locales/{en,ar}/common.json`. Existing translation values are unchanged. The controlled select uses the existing Label and theme styling because the template Select owns its value internally and cannot safely reflect a conflict reload. Existing Checkbox/Button primitives are reused, with logical utilities and dark variants. No global provider or package was added.

### Exact verification

| Check | Before changes | After phase 1 |
| --- | --- | --- |
| `cargo test --manifest-path src-tauri/Cargo.toml --lib -j 1` | 149 passed, 0 failed, 1 ignored benchmark | 160 passed, 0 failed, 1 ignored benchmark |
| `npm test` | 102 passed, 0 failed/skipped | 106 passed, 0 failed/skipped |
| `npx tsc --noEmit -p tsconfig.app.json` | passed | passed |
| `npm run lint` | 0 errors, 5 existing warnings | 0 errors, same 5 warnings |

The added **11 native tests** cover: shared catalogue/type/label consistency; every role and revoked/expired/deactivated/uncredentialed sessions; native ID/duplicate/count/primary constraints; union preview and metadata-only hidden counts; midway and audit rollback; two admins on separate connections saving the same revision; every schema 4–10 upgraded/restored to general with every existing table's old column values unchanged; a current backup retaining its own primary/additional choices/revision; missing version-specific table/columns; migration interruption/retry; bootstrap validation and audit/session failure rollback; unchanged medical/patient/practitioner rows across switching; and every existing Danger Zone cleanup retaining specialty selection/revision. All database files are temporary or in memory and temporary directories are removed through a checked cleanup guard.

The added **4 frontend tests** cover all catalogue translation references and matching English/Arabic key sets; a real TypeScript compile of the JSON literal against its declared types plus the Rust shared-file reference; selection bounds and canonical form/measurement unions; separate preview/save calls and an IDs-only service projection; and required setup forwarding/no default plus bilingual errors. The Rust catalogue parser denies unrecognized definition properties. The previously ignored 500 MB benchmark was not rerun because this phase changes no attachment/backup IO path. Independent Rust/frontend/type/lint checks ran in parallel. `git diff --check` and protected-file comparisons pass.

### Remaining work and limits

There is no phase-1 specification deviation. Bootstrap's session insertion was moved inside its existing transaction so a session failure cannot leave a half-completed setup. The controlled select is a local UI choice, not a new dependency or provider. No additional medical field, rule, diagnosis, grading, vaccine schedule, dose or device-setting recommendation was added beyond the specification.

**Not implemented or tested yet:** migration 0012 and extended measurement persistence/correction/trends; migration 0013 and the record engine/forms/earlier-records views; inactive-form create/update/delete refusal; linked course/appointment validation; malformed clinical `values_json`; entry-plus-measurement rollback; pregnancy calculations; child history/age views; fixed eye columns; tooth chart/history and dental workflows; and the complete 16 × 15 switch-and-return matrix over clinical courses, entries and measurements. These belong to phases 2–6. The current ordinary medical screen is unchanged by selecting a specialty until phase 2 adds field offering. A full task-14 release is therefore not ready.

No running app or screen was opened. Setup navigation, native window interactions, Arabic/RTL/dark appearance, keyboard interactions, restore restart and desktop print preview remain unverified manually. No build, packaging, app launch, real `com.eyadabox.clinicdesk` data access, dependency installation, version change, tag, push, merge or release was performed.

Doctors from each specialty still need to review the catalogue fields, units, choice labels and Arabic terminology before release. The catalogue follows the supplied specification; it is not a clinical recommendation. Future structured records and the current medical data are **not encrypted**; psychiatry conversation content must remain in the existing encrypted confidential notes. No change was made to that encryption or its permissions.

## 16. Review follow-up — phase 1

- Arabic labels corrected: distal tooth surface, tooth mobility, functional ability, reaction, observation, regional anaesthesia, cranial nerves, procedure findings and valgus/varus tests. Family concerns are no longer labelled the same as notes. Laboratory test names have their own label, separate from joint tests, and protein/carbohydrate/fat show "per day". Only labels changed; no ID, field key, limit or form version changed.
- Settings shows a loading message, and an unchanged selection can no longer be previewed or saved as a new revision.
- Setup and the Specialty tab were opened in a browser with simulated native commands (Arabic, light and dark): required choice, sent specialty, preview, confirmation and stale refusal behaved as specified. The real desktop application was not opened.

Rules for later phases:

- Adding any specialty, form, field or choice after release requires a schema version increase, even without a table change. Otherwise an older app could restore a backup containing IDs it does not know, and every specialty command would refuse it.
- Labels may be corrected without raising a form version.

## 17. Continuation — phase 2

The eight reviewed phase-1 files were committed as `eab5fc2` (`fix: address clinic specialties phase 1 review`) before implementation. Baseline on that commit: **160 Rust passed, 0 failed, 1 ignored benchmark; 106 frontend passed; TypeScript passed; lint 0 errors and the same 5 warnings**. No other starting change existed beyond untracked `.mece/`, which remains untouched.

Phase-2 commit: `feat: extend specialty measurements with preserved history and trends` (the commit containing this report). Schema **12** rebuilds `patient_measurements` through migration `0012_extended_measurements.sql`, explicitly copying every original column and recreating the patient/date index. The only new column is JSON-object `extra_json`, default `{}`, and an extra-only row is supported. Migrations 0001–0011 and catalogue IDs/keys/types/units/limits remain unchanged.

Native changes are in `data/medical.rs`, `data/medical/extended_tests.rs`, the existing medical/time-off fixtures, `data/specialties.rs`, migration registry and version-conditional restore checks. All measurement values use catalogue bounds. Existing pressure, timestamp, author/admin and revision checks remain. New fields outside the current selection are refused natively with `CLINICAL_FORM_INACTIVE`; existing hidden base and extra values are merged back if a correction omits them. The editor offers current plus stored fields in catalogue order and refuses a blank hidden stored value rather than implying it was removed. To clear such a field, first restore the offering by adding/switching specialty. No value is silently cleared. This retention behavior is deliberate; editing a nonblank hidden value remains supported.

The typed medical API returns current offered fields only to clinicians. `domain/extended.ts`, measurement validation/editor/history, the medical refresh hook and new `MeasurementTrend.tsx` show all stored values with translated units, calculate same-row waist/hip ratio without persisting it, and offer a neutral single-series trend once two dated values exist. The chart loads `react-apexcharts` lazily, follows light/dark mode, uses locale dates/numbers, and always has a readable table. Its optional additional series input supports the later eye-history phase. A refused save retains all typed fields, including a field made inactive while the dialog was open. Focus refresh updates the offering without resetting an open editor.

Added **5 native tests** cover every extended bound and extra-only rows; unknown/base-key extra rejection; hidden-value omission and preserved author/precise timestamp; a save after selection changes and shared offerings; audit rollback and reception refusal; and migration-12 failure/retry with every original ID/author/time/revision/value unchanged. Existing backup coverage now includes decimal waist/hip values, the backup's own selection, and missing extra-column refusal. Added **3 frontend tests** cover every extended bound, correction unions/payload retention, derived-only ratio, zero-inclusive sorted trend data, lazy chart import and table presence. The first TypeScript check caught missing chart callback annotations; these were corrected before the passing rerun.

Phase-2 results: **165 Rust passed, 0 failed, 1 ignored benchmark; 109 frontend passed, 0 failed/skipped; TypeScript passed; lint 0 errors, same 5 existing warnings**. No application screen was opened for this phase; chart rendering, actual desktop focus behavior, Arabic/RTL/dark appearance and restore restart still need disposable-runtime manual verification. No build, dependency installation, version bump, real application-data access or remote Git write occurred. Fields, units and Arabic terminology still require specialty-doctor review; no reference ranges or medical recommendations were introduced. Structured data and backups remain unencrypted.

## 18. Record engine — phase 3

Phase 2 is `90fcc6c`. Phase-3 commit: `feat: add transactional clinical records and generic specialty forms` (this report's commit). Current schema **13** adds only `0013_clinical_records.sql`. Courses and entries retain their template/version, author, revision and times. A composite course/patient foreign key prevents cross-patient links; appointment deletion clears its link, patient deletion cascades both tables, and a normal course deletion refuses existing entries. Restore checks all required new tables/columns by schema version, never through `REQUIRED_TABLES`.

`src-tauri/src/data/clinical.rs` provides the five narrow commands. Every write starts an IMMEDIATE transaction and resolves fresh clinical authorization, selection, patient, original author/admin, revision, ownership and all submitted values. Inactive forms refuse create/update/delete. Native catalogue validation covers unknown/retired fields, strict types, Unicode text lengths, NUL, numeric limits, integer values, choices, unique multi selections, nested row keys/required fields/limits, real dates, a JSON object of at most 65,536 bytes, non-note content, pregnancy LMP/EDD and nonzero-cylinder axis requirements. Existing template versions are not upgraded on correction. A stored field offered only by another specialty is displayed read-only and preserved if omitted; attempts to change it while unoffered are refused. Open shared forms remain active when one contributing specialty is removed. A closed course refuses entry changes. Entries referencing an unchanged open course remain correctable when their own shared form stays active, without rewriting the now-inactive parent course.

An entry form with measurement fields requires one normal, same-timestamp measurement on creation. Entry insertion, measurement insertion and both audits commit together or all roll back. Updating a form creates no extra measurement; corrections use the ordinary measurement history. Deleting a record retains its normal measurements, explicitly stated in the confirmation. Clinical audits contain record/actor IDs plus patient/form IDs only.

Typed APIs and pure value helpers are under `src/features/clinical/`; the patient-scoped, role-keyed refresh hook is `useClinicalRecords.ts`. `src/components/clinical/` contains one generic editor/field renderer, recursive readable values, record cards, open courses, paged active history and a read-only Earlier records section. Long forms are divided into collapsible groups; repeatable groups use the catalogue row limit. Suggestions are optional text completions, never required values. Refused/stale saves retain the draft and original revision. Native reloads cannot silently replace the draft. Psychiatry explicitly links to encrypted confidential notes and explains that these new records are unencrypted. Patient clinical order is allergies → open courses/forms → measurements → profile → attachments → earlier records. The existing TextArea gains only an optional ID for accessible labels. English/Arabic labels/errors use existing primitives, theme/dark styling and logical alignment; no dependency/provider was added.

Added **10 native tests** exercise all 35 catalogue forms through the real write core, inactive create/update/delete, role/session/author/revision/confirmation controls, a shared form and omitted `homeProgramme`, malformed JSON and values/rows/types/choices/limits/retirement, another patient's course/appointment, closed courses and deletion with entries, the composite FK and patient cleanup, both sides of entry/measurement failure and final-audit rollback, paging/earlier records/corrupt stored JSON, actual CSV/search/notification isolation, and interrupted/retried migration 13 preserving real schema-12 extended rows. The original selection-preview fixture now uses real schema-13 tables. Added **4 frontend tests** cover generic nested value/zero/precision handling, preserved restricted/retired fields, explicit service projections, bilingual errors and patient section order. The initial added notification-isolation fixture used an obsolete argument signature; it was corrected before the passing full rerun.

Phase-3 results: **175 Rust passed, 0 failed, 1 ignored benchmark; 113 frontend passed, 0 failed/skipped; TypeScript passed; lint 0 errors, same 5 warnings**. The special pregnancy/child/eye/dental views remain phases 4–5, and the full switch/restore proof remains phase 6. No runtime screen was opened for this phase; modal behavior, long-form usability, accessibility, visual RTL/dark and native restart still need manual verification. Schema 4–10 upgrades continue to run through the existing full preservation tests. No build, real-data access, new dependency or release operation occurred.

## 19. Mothers, children and eyes — phase 4

Phase 3 is `19424a3`. Phase-4 commit: `feat: add pregnancy child and fixed-eye clinical views` (this report's commit). Schema remains **13**, and the frozen catalogue and migrations are unchanged.

`src/features/clinical/calculations.ts` uses validated civil dates and UTC calendar-day arithmetic, including years 0001–0099. EDD follows LMP + 280 + cycle adjustment, or the doctor's override, and its displayed basis is explicit. A visit uses its own local record date. An open pregnancy summary uses today's local date; a closed pregnancy summary uses its outcome date exclusively, never silently substituting today when it is missing. Gestational age is derived from the chosen EDD minus 280 days, with a check-dates message before the LMP/derived start or after 45 weeks. No result is persisted. Child age is calculated on the record date in years/months/days, with clamped month anniversaries for month-end/leap birthdays; no age is shown without a recorded birth date. Patient sex is neither guessed nor required.

The generic antenatal/ultrasound, growth, vaccination and developmental forms use the same record engine. `PregnancySummary.tsx` adds the allowed summary view to pregnancy courses and linked visits. Native lists return the same-patient related courses for the current page, including a historical closed course, so a visit does not depend on the current date or the parent appearing on the same history page. Vaccination editor/history explicitly says it records doses already given and is not a due-dose reminder. Ordinary measurement history/trends supply child growth values without curves or percentiles.

`EyeTable.tsx` reuses the generic field controls but fixes the patient's right/left columns with LTR table direction and explicit bilingual labels. Signed refraction values use an LTR isolated signed representation, including `+1.25` and `-0.50`. Other/shared eye fields remain generic. Native cylinder/axis rules and catalogue bounds are tested. Clinician-only native history supplies full patient IOP R/L points independently of the current 25-row page; either eye can be selected in the existing lazy trend/table. Earlier records use the same readable special views without edit/delete controls.

Changed areas: native `data/clinical.rs`/tests, typed clinical page DTO, calculation helpers/tests, pregnancy/eye components, generic editor/card/panels, medical trend integration, patient props and English/Arabic dictionaries. Added **2 native tests** for pregnancy rules/links/unchanged parent data and separate signed-eye/axis/IOP behavior after switching. Added **4 frontend tests** for leap day/year end, 21/28/35-day cycles, override/closed outcome/missing/impossible/out-of-window dates, record-date child ages, and signed fixed eye columns. A new Fast Refresh warning from a helper exported beside the eye component was removed by moving it into the pure feature helper.

Phase-4 results: **177 Rust passed, 0 failed, 1 ignored benchmark; 117 frontend passed, 0 failed/skipped; TypeScript passed; lint 0 errors, same 5 known warnings**. No medical inference, normal range, vaccine schedule, questionnaire or device/dose suggestion was added. Actual eye-table layout, chart rendering, Arabic signed inputs, long ultrasound rows and keyboard/desktop interaction were not opened or manually exercised. Specialty doctors should review dating/birthday conventions, fields/units and Arabic terms before release. No build or real-data access occurred.

## 20. Dentistry — phase 5

Phase 4 is `7f09738`. Phase-5 commit: `feat: add fixed FDI chart with paged tooth history` (this report's commit). Schema remains **13**; no catalogue or migration changed.

`src/features/clinical/dental.ts` defines the fixed visual ordering of all 32 permanent and 20 primary FDI teeth and keyboard focus navigation. `ToothChart.tsx` shows the patient's right/left explicitly in a fixed LTR container in both languages. Every tooth is a labelled native button with its number, latest status and condition in text; colour is used only for selection. Tab/Enter work normally, with left/right/Home/End focus navigation inside an arch. Adding a record preselects the tooth in the same generic editor, and creates a new dated record rather than replacing an earlier finding.

Native `clinical_records_list` gains optional validated form/tooth filters with bound SQL parameters. Latest-tooth state uses the recorded date, creation time, then ID as a deterministic tie-breaker. A maximum of 52 latest records supplies the chart, while a selected tooth's complete history is paged independently of the main history. Rapidly changing teeth ignores obsolete responses. Only active dental forms offer the chart/new-record action; inactive dental records remain in Earlier records. Author/admin correction and confirmed deletion reuse the original native checks.

Treatment-plan stages, planned session count, sessions linked to a plan, permanent/primary tooth selections and repeatable laboratory rows remain in the single generic renderer. Recorded session counts stay real when above the plan; remaining is derived and clamped to zero, with no billing or blocking. Lab item/laboratory/shade/sent/received fields retain typed values and validate real dates. Entry deletion retains ordinary measurements as documented in phase 3.

Files: native clinical list/DTO/tests, typed clinical repository/service/filter, editor seed and current panel, the dental helper/chart, English/Arabic labels and this report. Added **2 native tests** prove finding → planned → done gives three history rows and one latest state, same-date creation ordering, every FDI choice, full paged per-tooth history, invalid positions, stage/session/lab persistence, real over-plan counts and cross-patient plan refusal. Added **3 frontend tests** cover fixed catalogue-matched positions, keyboard boundaries, text state cues and generic dental row round trips/counts. The service projection test was updated for its optional filter argument.

Phase-5 results: **179 Rust passed, 0 failed, 1 ignored benchmark; 120 frontend passed, 0 failed/skipped; TypeScript passed; lint 0 errors and the same 5 known warnings**. Actual chart positioning, horizontal scrolling, focus/keyboard behavior, small screens, Arabic and dark/light visuals were not opened in a running app. A dentist must review the chart orientation, terms and treatment/lab fields. No new artwork, dependency, provider, build, real-data access or release operation was added.

## 21. Switching proof and review — phase 6

Phase 5 is `54577a8`. The proof tests are committed as `4874e08`; the review fixes below follow in their own commit. Schema remains **13**; the catalogue and migrations did not change.

`data/clinical/compatibility_tests.rs` adds **5 native tests**:

- All 240 ordered A → B → A switches with every form and measurement field populated: courses, entries and measurements stay identical, including revision and update time. Forms absent from B refuse create, update and delete.
- Schema 4–13 databases and their snapshots validate, restore and upgrade with every old column unchanged and the right selection.
- Missing schema-13 tables or columns are refused.
- Every Danger Zone cleanup keeps the selection; a forced failure changes nothing.
- The factory-reset safety copy holds all records.

### Fixed in review of phases 2–5

- Entries with measurement fields could not be saved without a measurement (an echocardiogram needed a blood pressure), and a weight-only nutrition visit was refused. Measurements are now optional, and a measurement-only visit is accepted and stays correctable.
- An entry dated more than five minutes in the future is refused, as for measurements. A mistyped year would have stayed the tooth's latest state.
- An eye record repeated its right/left values below the table under raw field names.
- The tooth chart was cut off at normal window width, hiding the patient's left side. All 16 positions now fit, and primary teeth line up on the midline.
- History listed fields alphabetically by key; it now follows the form.
- Suggestions of one specialty replaced those of another when both were selected; they are now merged.
- A required course is marked and preselected when there is only one; when there is none the form says what to add first.
- Arabic used the word for a university course; corrected. Weeks and ages use the same digits as the dates around them. Short forms have no numbered group heading.

### Verification

Rust: 186 passed, 0 failed, 1 ignored benchmark. Frontend: 122 passed. Type checking passed; lint 0 errors and the 5 known warnings. The patient page was opened in a browser with simulated native commands, in Arabic, for dentistry, obstetrics, ophthalmology and nutrition (nutrition also in dark mode), including saving and a refused save.

Not tried: the real desktop application with a real database, the other twelve specialties' screens, small windows, and review by doctors (section 14).

## Trial in the desktop application

All 16 specialties were selected in Settings in the real application with an isolated identifier and invented data. Every form was opened and saved, and the earlier dental records stayed visible after each switch. The trial led to these changes:

- A refused form names each field and its limit, next to the Save button. The native validation is unchanged and stays the authority.
- A required list, such as laboratory results, opens with one row.
- The end date appears only for a closed plan or one that already has an end date.
