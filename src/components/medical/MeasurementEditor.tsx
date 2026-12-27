import { useState } from "react";
import { useTranslation } from "react-i18next";
import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import Button from "@/components/ui/button/Button";
import {
  medicalService,
  type Measurement,
  type MeasurementInput,
} from "@/features/medical";
import { catalogue } from "@/features/specialties/catalogue";
import { correctionFields, measurementValue, measurementPayload } from "@/features/medical/domain/extended";
import {
  localMeasurementTime,
  measurementInstant,
} from "@/features/medical/domain/dates";
export default function MeasurementEditor({
  patientId,
  existing,
  offeredFields,
  onSaved,
  onClose,
}: {
  patientId: string;
  existing?: Measurement;
  offeredFields: string[];
  onSaved: () => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const [initialInstant] = useState(
    () => existing?.measuredAt ?? new Date().toISOString(),
  );
  const [time, setTime] = useState(() =>
    // Minutes are enough on screen; an unchanged time keeps its exact instant.
    localMeasurementTime(initialInstant).slice(0, 16),
  );
  const [values, setValues] = useState<Record<string, string>>(
    () =>
      Object.fromEntries(
        catalogue.measurements.map(({ key }) => [
          key,
          !existing || measurementValue(existing, key) === null ? "" : String(measurementValue(existing, key)),
        ]),
      ),
  );
  const [busy, setBusy] = useState(false),
    [error, setError] = useState<string | null>(null);
  const save = async () => {
    setBusy(true);
    setError(null);
    try {
      // A hidden stored field is shown for correction; clearing it is explicit
      // refusal rather than silently dropping it from an older full-row payload.
      if (existing && catalogue.measurements.some(({ key }) => !offeredFields.includes(key) && measurementValue(existing, key) !== null && !values[key]?.trim())) throw new Error("MEDICAL_INVALID");
      const input: MeasurementInput = measurementPayload(measurementInstant(time, initialInstant), values);
      await medicalService.saveMeasurement(patientId, input, existing);
      onSaved();
    } catch (error) {
      setError(
        t(
          error instanceof Error && error.message === "MEDICAL_STALE"
            ? "clinic.medical.stale"
            : error instanceof Error && error.message === "CLINICAL_FORM_INACTIVE"
              ? "clinic.specialties.measurementUi.selectionChanged" : "clinic.medical.measurementError",
        ),
      );
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="space-y-4 p-6">
      <h2 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">
        {t(
          existing
            ? "clinic.medical.correctMeasurement"
            : "clinic.medical.addMeasurement",
        )}
      </h2>
      {error && (
        <p
          role="alert"
          className="text-theme-sm text-error-600 dark:text-error-400"
        >
          {error}
        </p>
      )}
      <div>
        <Label htmlFor="measurement-time">
          {t("clinic.medical.measuredAt")}
        </Label>
        <Input
          id="measurement-time"
          type="datetime-local"
          value={time}
          onChange={(e) => setTime(e.target.value)}
          disabled={busy}
          required
        />
      </div>
      <p className="text-theme-sm text-gray-500 dark:text-gray-400">
        {t("clinic.medical.measurementHint")}
      </p>
      <div className="grid gap-4 sm:grid-cols-2">
        {catalogue.measurements.filter(({ key }) => correctionFields(offeredFields, existing).includes(key) || values[key]?.trim()).map(({ key, label, unit }) => (
          <div key={key}>
            <Label htmlFor={`measurement-${key}`}>
              {t(label)} ({t(unit)})
            </Label>
            <Input
              id={`measurement-${key}`}
              type="number"
              step={0.01}
              value={values[key]}
              onChange={(e) => setValues({ ...values, [key]: e.target.value })}
              disabled={busy}
            />
          </div>
        ))}
      </div>
      <div className="flex justify-end gap-3">
        <Button variant="outline" disabled={busy} onClick={onClose}>
          {t("clinic.actions.cancel")}
        </Button>
        <Button disabled={busy} onClick={() => void save()}>
          {t("clinic.actions.save")}
        </Button>
      </div>
    </div>
  );
}
