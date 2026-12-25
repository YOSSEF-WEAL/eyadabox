import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import Input from "@/components/form/input/InputField";
import Label from "@/components/form/Label";
import Button from "@/components/ui/button/Button";
import {
  practitionerService,
  type Practitioner,
} from "@/features/practitioners";
import { localDate } from "@/features/reports/domain/dateRange";
import { printingService } from "@/features/printing";
import { useClinicPrint } from "@/hooks/useClinicPrint";

export default function PrintScheduleControls() {
  const { t } = useTranslation();
  const { print, portal } = useClinicPrint();
  const [date, setDate] = useState(localDate);
  const [practitioner, setPractitioner] = useState("");
  const [options, setOptions] = useState<Practitioner[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(false);
  const [revision, setRevision] = useState(0);
  useEffect(() => {
    let active = true;
    const timer = window.setTimeout(() => {
      void practitionerService
        .listIncludingInactive()
        .then((items) => {
          if (active) {
            setOptions(items);
            setError(false);
          }
        })
        .catch(() => {
          if (active) setError(true);
        })
        .finally(() => {
          if (active) setLoading(false);
        });
    }, 0);
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [revision]);
  const run = async () => {
    setBusy(true);
    setError(false);
    try {
      await print(await printingService.schedule(date, practitioner || null));
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  };
  return (
    <section className="mb-6 rounded-2xl border border-gray-200 bg-white p-4 dark:border-gray-800 dark:bg-gray-900">
      <h2 className="mb-3 font-semibold text-gray-800 dark:text-white">
        {t("clinic.print.scheduleTitle")}
      </h2>
      <div className="flex flex-wrap items-end gap-4">
        <div>
          <Label htmlFor="print-schedule-date">{t("clinic.reports.day")}</Label>
          <Input
            id="print-schedule-date"
            type="date"
            value={date}
            disabled={busy}
            onChange={(e) => setDate(e.target.value)}
          />
        </div>
        <label className="text-theme-sm text-gray-700 dark:text-gray-300">
          {t("clinic.reports.practitioner")}
          <select
            value={practitioner}
            disabled={busy || loading}
            onChange={(e) => setPractitioner(e.target.value)}
            className="mt-2 block h-11 rounded-lg border border-gray-300 bg-white px-3 dark:border-gray-700 dark:bg-gray-900 dark:text-white"
          >
            <option value="">{t("clinic.reports.allPractitioners")}</option>
            {options.map((p) => (
              <option key={p.id} value={p.id}>
                {p.displayName}
                {p.isActive ? "" : ` (${t("clinic.reports.inactive")})`}
              </option>
            ))}
          </select>
        </label>
        <Button
          size="sm"
          variant="outline"
          disabled={busy || loading || !date}
          onClick={() => void run()}
        >
          {t(
            busy || loading
              ? "clinic.print.preparing"
              : "clinic.print.schedule",
          )}
        </Button>
      </div>
      {error && (
        <div className="mt-3 flex items-center gap-3">
          <p
            role="alert"
            className="text-theme-sm text-error-600 dark:text-error-400"
          >
            {t("clinic.print.error")}
          </p>
          <Button
            size="sm"
            variant="outline"
            onClick={() => {
              setLoading(true);
              setRevision((r) => r + 1);
            }}
          >
            {t("clinic.reports.refresh")}
          </Button>
        </div>
      )}
      {portal}
    </section>
  );
}
