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
import {
  measurementFields,
  type MeasurementField,
} from "@/features/medical/domain/types";
import {
  localMeasurementTime,
  measurementInstant,
} from "@/features/medical/domain/dates";
export default function MeasurementEditor({
  patientId,
  existing,
  onSaved,
  onClose,
}: {
  patientId: string;
  existing?: Measurement;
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
  const [values, setValues] = useState<Record<MeasurementField, string>>(
    () =>
      Object.fromEntries(
        measurementFields.map((key) => [
          key,
          existing?.[key] == null ? "" : String(existing[key]),
        ]),
      ) as Record<MeasurementField, string>,
  );
  const [busy, setBusy] = useState(false),
    [error, setError] = useState<string | null>(null);
  const save = async () => {
    setBusy(true);
    setError(null);
    try {
      const input = {
        measuredAt: measurementInstant(time, initialInstant),
        ...Object.fromEntries(
          measurementFields.map((key) => [
            key,
            String(values[key]).trim() === "" ? null : Number(values[key]),
          ]),
        ),
      } as MeasurementInput;
      await medicalService.saveMeasurement(patientId, input, existing);
      onSaved();
    } catch (error) {
      setError(
        t(
          error instanceof Error && error.message === "MEDICAL_STALE"
            ? "clinic.medical.stale"
            : "clinic.medical.measurementError",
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
        {measurementFields.map((key) => (
          <div key={key}>
            <Label htmlFor={`measurement-${key}`}>
              {t(`clinic.medical.fields.${key}`)}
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
