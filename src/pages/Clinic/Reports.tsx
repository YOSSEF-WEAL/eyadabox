import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import PageMeta from "@/components/common/PageMeta";
import PageBreadCrumb from "@/components/common/PageBreadCrumb";
import Input from "@/components/form/input/InputField";
import Label from "@/components/form/Label";
import Button from "@/components/ui/button/Button";
import ReportContent from "@/components/reports/ReportContent";
import {
  reportService,
  type ClinicReport,
  type RangePreset,
} from "@/features/reports";
import { presetRange } from "@/features/reports/domain/dateRange";
import { printingService } from "@/features/printing";
import { useClinicPrint } from "@/hooks/useClinicPrint";

export default function Reports() {
  const { t } = useTranslation();
  const [filters, setFilters] = useState(() => ({
    ...presetRange("today"),
    preset: "today" as RangePreset,
    practitionerId: "",
  }));
  const [revision, setRevision] = useState(0);
  const [result, setResult] = useState<{
    key: string;
    report: ClinicReport | null;
    error: string | null;
  } | null>(null);
  const [practitioners, setPractitioners] = useState<
    ClinicReport["practitioners"]
  >([]);
  const [printing, setPrinting] = useState(false);
  const [printError, setPrintError] = useState(false);
  const { print, portal } = useClinicPrint();
  const key = JSON.stringify([
    filters.from,
    filters.through,
    filters.practitionerId,
    revision,
  ]);
  const loading = result?.key !== key;
  const report = !loading ? result?.report : null;
  useEffect(() => {
    let active = true;
    const timer = window.setTimeout(() => {
      void Promise.resolve()
        .then(() =>
          reportService.load(
            filters.from,
            filters.through,
            filters.practitionerId || null,
          ),
        )
        .then((report) => {
          if (active) {
            setResult({ key, report, error: null });
            setPractitioners(report.practitioners);
          }
        })
        .catch((error: unknown) => {
          if (active)
            setResult({
              key,
              report: null,
              error: t(
                error instanceof Error && error.message === "DATA_INVALID"
                  ? "clinic.reports.invalidRange"
                  : "clinic.reports.loadError",
              ),
            });
        });
    }, 0);
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [key, filters.from, filters.through, filters.practitionerId, t]);
  const selectPreset = (preset: RangePreset) => {
    setFilters((previous) => ({
      ...previous,
      preset,
      ...(preset === "custom" ? {} : presetRange(preset)),
    }));
  };
  const printReport = async () => {
    if (!report) return;
    setPrinting(true);
    setPrintError(false);
    try {
      await print(await printingService.report(report));
    } catch {
      setPrintError(true);
    } finally {
      setPrinting(false);
    }
  };
  return (
    <>
      <PageMeta
        title={`${t("clinic.reports.title")} | Clinic Desk`}
        description={t("clinic.reports.description")}
      />
      <PageBreadCrumb pageTitle={t("clinic.reports.title")} />
      <section className="mb-6 space-y-4 rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-gray-900">
        <h1 className="text-title-sm font-semibold text-gray-900 dark:text-white">
          {t("clinic.reports.title")}
        </h1>
        <p className="text-theme-sm text-gray-500 dark:text-gray-400">
          {t("clinic.reports.description")}
        </p>
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
          <label className="text-theme-sm text-gray-700 dark:text-gray-300">
            {t("clinic.reports.period")}
            <select
              value={filters.preset}
              disabled={printing}
              onChange={(e) => selectPreset(e.target.value as RangePreset)}
              className="mt-2 h-11 w-full rounded-lg border border-gray-300 bg-white px-3 dark:border-gray-700 dark:bg-gray-900 dark:text-white"
            >
              {(["today", "week", "month", "custom"] as const).map((p) => (
                <option key={p} value={p}>
                  {t(`clinic.reports.presets.${p}`)}
                </option>
              ))}
            </select>
          </label>
          <div>
            <Label htmlFor="reports-from">{t("clinic.reports.from")}</Label>
            <Input
              id="reports-from"
              type="date"
              value={filters.from}
              disabled={printing || filters.preset !== "custom"}
              onChange={(e) =>
                setFilters((p) => ({ ...p, from: e.target.value }))
              }
            />
          </div>
          <div>
            <Label htmlFor="reports-through">
              {t("clinic.reports.through")}
            </Label>
            <Input
              id="reports-through"
              type="date"
              value={filters.through}
              disabled={printing || filters.preset !== "custom"}
              onChange={(e) =>
                setFilters((p) => ({ ...p, through: e.target.value }))
              }
            />
          </div>
          <label className="text-theme-sm text-gray-700 dark:text-gray-300">
            {t("clinic.reports.practitioner")}
            <select
              value={filters.practitionerId}
              disabled={printing}
              onChange={(e) =>
                setFilters((p) => ({ ...p, practitionerId: e.target.value }))
              }
              className="mt-2 h-11 w-full rounded-lg border border-gray-300 bg-white px-3 dark:border-gray-700 dark:bg-gray-900 dark:text-white"
            >
              <option value="">{t("clinic.reports.allPractitioners")}</option>
              {practitioners.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.displayName}
                  {p.isActive ? "" : ` (${t("clinic.reports.inactive")})`}
                </option>
              ))}
            </select>
          </label>
        </div>
        <p className="text-theme-xs text-gray-500 dark:text-gray-400">
          {t("clinic.reports.rangeHelp")}
        </p>
        <div className="flex flex-wrap gap-3">
          <Button
            size="sm"
            variant="outline"
            disabled={printing}
            onClick={() => {
              // Recompute "today" and similar presets in case the date has changed.
              selectPreset(filters.preset);
              setRevision((r) => r + 1);
            }}
          >
            {t("clinic.reports.refresh")}
          </Button>
          <Button
            size="sm"
            disabled={!report || printing}
            onClick={() => void printReport()}
          >
            {t(printing ? "clinic.print.preparing" : "clinic.print.report")}
          </Button>
        </div>
      </section>
      {printError && (
        <p role="alert" className="mb-4 text-error-600 dark:text-error-400">
          {t("clinic.print.error")}
        </p>
      )}
      <section
        aria-busy={loading}
        className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-gray-900"
      >
        {loading ? (
          <p role="status" className="text-gray-500 dark:text-gray-400">
            {t("clinic.actions.loading")}
          </p>
        ) : result?.error ? (
          <p role="alert" className="text-error-600 dark:text-error-400">
            {result.error}
          </p>
        ) : (
          report && <ReportContent report={report} />
        )}
      </section>
      {portal}
    </>
  );
}
