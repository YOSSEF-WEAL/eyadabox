import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useAuth } from "@/features/auth/AuthProvider";
import {
  medicalService,
  type MedicalRecord,
  type Measurement,
} from "@/features/medical";
import { catalogue } from "@/features/specialties/catalogue";
import { measurementValue, waistHipRatio } from "@/features/medical/domain/extended";
import MeasurementTrend from "./MeasurementTrend";
import type { EyePoint } from "@/features/clinical/types";
import { bmi } from "@/features/medical/domain/validation";
import { useModal } from "@/hooks/useModal";
import { Modal } from "@/components/ui/modal";
import Button from "@/components/ui/button/Button";
import MedicalProfileEditor from "./MedicalProfileEditor";
import MeasurementEditor from "./MeasurementEditor";
interface Props {
  patientId: string;
  data: MedicalRecord | null;
  loading: boolean;
  failed: boolean;
  reload: () => Promise<void>;
  eyeTrend?: EyePoint[];
}
export default function MedicalProfilePanel({
  patientId,
  data,
  loading,
  failed,
  reload,
  eyeTrend = [],
}: Props) {
  const { t, i18n } = useTranslation(),
    { user } = useAuth();
  const profile = useModal(),
    measurement = useModal(),
    deletion = useModal();
  const [selected, setSelected] = useState<Measurement | undefined>(),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<string | null>(null);
  const locale = i18n.language === "ar" ? "ar-EG" : "en-GB",
    number = new Intl.NumberFormat(locale, { maximumFractionDigits: 6 }),
    date = new Intl.DateTimeFormat(locale, {
      dateStyle: "medium",
      timeStyle: "short",
    });
  const remove = async () => {
    if (!selected) return;
    setBusy(true);
    setError(null);
    try {
      await medicalService.deleteMeasurement(selected);
      deletion.closeModal();
      await reload();
    } catch (error) {
      setError(
        t(
          error instanceof Error && error.message === "MEDICAL_STALE"
            ? "clinic.medical.stale"
            : "clinic.medical.saveError",
        ),
      );
      await reload();
    } finally {
      setBusy(false);
    }
  };
  return (
    <section className="my-7 space-y-4 rounded-xl border border-gray-200 p-4 dark:border-gray-800">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="text-theme-lg font-semibold text-gray-800 dark:text-white/90">
          {t("clinic.medical.title")}
        </h2>
        <Button variant="outline" size="sm" onClick={() => void reload()}>
          {t("clinic.medical.refresh")}
        </Button>
      </div>
      {loading ? (
        <p className="text-theme-sm text-gray-500 dark:text-gray-400">
          {t("clinic.actions.loading")}
        </p>
      ) : failed || !data ? (
        <p className="text-theme-sm text-error-600 dark:text-error-400">
          {t("clinic.medical.loadError")}
        </p>
      ) : (
        <>
          {error && (
            <p
              role="alert"
              className="text-theme-sm text-error-600 dark:text-error-400"
            >
              {error}
            </p>
          )}
          <div className="flex flex-wrap gap-3">
            <Button
              size="sm"
              onClick={() => {
                setSelected(undefined);
                measurement.openModal();
              }}
            >
              {t("clinic.medical.addMeasurement")}
            </Button>
          </div>
          <h3 className="font-semibold text-gray-800 dark:text-white/90">
            {t("clinic.medical.history")}
          </h3>
          <ul className="max-h-120 space-y-4 overflow-auto">
            {data.measurements.map((row) => {
              const value = bmi(row),
                canChange =
                  user?.role === "admin" || row.authorStaffUserId === user?.id;
              return (
                <li
                  key={row.id}
                  className="rounded-lg border border-gray-200 p-4 dark:border-gray-700"
                >
                  <p className="font-medium text-gray-800 dark:text-white/90">
                    {date.format(new Date(row.measuredAt))}
                  </p>
                  <p className="mt-1 text-theme-xs text-gray-500 dark:text-gray-400">
                    {t("clinic.medical.author", {
                      name: row.authorName ?? t("clinic.medical.formerStaff"),
                    })}
                  </p>
                  <dl className="mt-3 grid gap-3 text-theme-sm sm:grid-cols-2">
                    {catalogue.measurements
                      .filter(({ key }) => measurementValue(row, key) !== null)
                      .map(({ key, label, unit }) => (
                        <div key={key}>
                          <dt className="text-gray-500 dark:text-gray-400">
                            {t(label)} ({t(unit)})
                          </dt>
                          <dd className="text-gray-700 dark:text-gray-200">
                            <bdi>{number.format(measurementValue(row, key)!)}</bdi>
                          </dd>
                        </div>
                      ))}
                    {value !== null && (
                      <div>
                        <dt className="text-gray-500 dark:text-gray-400">
                          {t("clinic.medical.bmi")}
                        </dt>
                        <dd className="text-gray-700 dark:text-gray-200">
                          {number.format(value)}
                        </dd>
                      </div>
                    )}
                    {waistHipRatio(row) !== null && <div><dt className="text-gray-500 dark:text-gray-400">{t("clinic.specialties.measurementUi.ratio")}</dt><dd className="text-gray-700 dark:text-gray-200"><bdi>{number.format(waistHipRatio(row)!)}</bdi></dd></div>}
                  </dl>
                  {canChange && (
                    <div className="mt-3 flex gap-3">
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => {
                          setSelected(row);
                          measurement.openModal();
                        }}
                      >
                        {t("clinic.medical.correctMeasurement")}
                      </Button>
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => {
                          setSelected(row);
                          deletion.openModal();
                        }}
                      >
                        {t("clinic.medical.deleteMeasurement")}
                      </Button>
                    </div>
                  )}
                </li>
              );
            })}
            {!data.measurements.length && (
              <li className="text-theme-sm text-gray-500 dark:text-gray-400">
                {t("clinic.medical.emptyMeasurements")}
              </li>
            )}
          </ul>
          <MeasurementTrend measurements={data.measurements} extraSeries={(["right", "left"] as const).map((side) => ({ key: `eye-${side}`, label: `clinic.specialties.fields.iopMmHg${side === "right" ? "Right" : "Left"}`, unit: "clinic.specialties.units.mmHg", points: eyeTrend.flatMap((point) => point[side] === null ? [] : [{ at: point.at, value: point[side]! }]) }))} />
          <h3 className="font-semibold text-gray-800 dark:text-gray-200">{t("clinic.medical.title")}</h3>
          <dl className="grid gap-4 text-theme-sm sm:grid-cols-2">
            <div>
              <dt className="font-medium text-gray-700 dark:text-gray-200">
                {t("clinic.medical.chronicConditions")}
              </dt>
              <dd className="mt-1 whitespace-pre-wrap text-gray-600 dark:text-gray-300">
                {data.profile.chronicConditions ||
                  t("clinic.medical.notRecorded")}
              </dd>
            </div>
            <div>
              <dt className="font-medium text-gray-700 dark:text-gray-200">
                {t("clinic.medical.currentMedications")}
              </dt>
              <dd className="mt-1 whitespace-pre-wrap text-gray-600 dark:text-gray-300">
                {data.profile.currentMedications ||
                  t("clinic.medical.notRecorded")}
              </dd>
            </div>
          </dl>
          <div>            <Button size="sm" variant="outline" onClick={profile.openModal}>
              {t("clinic.medical.editProfile")}
            </Button>
</div>
          <Modal
            isOpen={profile.isOpen}
            onClose={profile.closeModal}
            closeLabel={t("common.close")}
            className="max-w-2xl"
          >
            <MedicalProfileEditor
              key={data.profile.revision}
              patientId={patientId}
              profile={data.profile}
              onClose={profile.closeModal}
              onSaved={() => {
                profile.closeModal();
                void reload();
              }}
            />
          </Modal>
          <Modal
            isOpen={measurement.isOpen}
            onClose={measurement.closeModal}
            closeLabel={t("common.close")}
            className="max-w-2xl"
          >
            <MeasurementEditor
              key={selected ? `${selected.id}:${selected.revision}` : "new"}
              patientId={patientId}
              existing={selected}
              offeredFields={data.offeredFields}
              onClose={measurement.closeModal}
              onSaved={() => {
                measurement.closeModal();
                void reload();
              }}
            />
          </Modal>
          <Modal
            isOpen={deletion.isOpen}
            onClose={() => {
              if (!busy) deletion.closeModal();
            }}
            closeLabel={t("common.close")}
            className="max-w-lg"
          >
            <div className="p-6">
              <h3 className="font-semibold text-gray-800 dark:text-white/90">
                {t("clinic.medical.deleteConfirmation")}
              </h3>
              <div className="mt-5 flex justify-end gap-3">
                <Button
                  variant="outline"
                  disabled={busy}
                  onClick={deletion.closeModal}
                >
                  {t("clinic.actions.cancel")}
                </Button>
                <Button disabled={busy} onClick={() => void remove()}>
                  {t("clinic.medical.deleteMeasurement")}
                </Button>
              </div>
            </div>
          </Modal>
        </>
      )}
    </section>
  );
}
