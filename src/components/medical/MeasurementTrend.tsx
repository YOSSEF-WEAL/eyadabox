import { lazy, Suspense, useState } from "react";
import { useTranslation } from "react-i18next";
import { useTheme } from "@/context/ThemeContext";
import { catalogue } from "@/features/specialties/catalogue";
import { trendPoints, type TrendPoint } from "@/features/medical/domain/extended";
import type { Measurement } from "@/features/medical";
import Label from "@/components/form/Label";
const Chart = lazy(() => import("react-apexcharts"));

interface Props { measurements: Measurement[]; extraSeries?: Array<{ key: string; label: string; unit: string; points: TrendPoint[] }> }
export default function MeasurementTrend({ measurements, extraSeries = [] }: Props) {
  const { t, i18n } = useTranslation(), { theme } = useTheme();
  const [selected, setSelected] = useState("weightKg");
  const series = [...catalogue.measurements.map((field) => ({ ...field, points: trendPoints(measurements, field.key) })), ...extraSeries].filter((s) => s.points.length >= 2);
  const item = series.find((s) => s.key === selected) ?? series[0];
  if (!item) return <p className="text-theme-sm text-gray-500 dark:text-gray-400">{t("clinic.specialties.measurementUi.twoValues")}</p>;
  const locale = i18n.language === "ar" ? "ar-EG" : "en-GB";
  const date = new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" });
  const day = new Intl.DateTimeFormat(locale, { dateStyle: "medium" });
  const number = new Intl.NumberFormat(locale, { maximumFractionDigits: 6 });
  return <section className="space-y-3 rounded-xl border border-gray-200 p-4 dark:border-gray-700">
    <Label htmlFor="measurement-trend">{t("clinic.specialties.measurementUi.trend")}</Label>
    <select id="measurement-trend" value={item.key} onChange={(e) => setSelected(e.target.value)} className="w-full rounded-lg border border-gray-300 bg-white p-3 text-theme-sm text-gray-800 dark:border-gray-700 dark:bg-gray-900 dark:text-gray-200">
      {series.map((s) => <option key={s.key} value={s.key}>{t(s.label)} ({t(s.unit)})</option>)}
    </select>
    <div dir="ltr" aria-hidden="true">
      <Suspense fallback={<p>{t("clinic.actions.loading")}</p>}>
        <Chart type="line" height={280} series={[{ name: t(item.label), data: item.points.map((p) => ({ x: new Date(p.at).getTime(), y: p.value })) }]} options={{
          chart: { toolbar: { show: false }, animations: { enabled: false }, background: "transparent" },
          theme: { mode: theme }, colors: ["#465fff"], stroke: { curve: "straight", width: 2 },
          markers: { size: 4 }, xaxis: { type: "datetime", labels: { formatter: (value: string, timestamp?: number) => timestamp === undefined ? value : day.format(new Date(timestamp)) } },
          yaxis: { labels: { formatter: (value: number) => number.format(value) } }, tooltip: { x: { formatter: (value: number) => date.format(new Date(value)) } },
          noData: { text: t("clinic.specialties.measurementUi.twoValues") },
        }} />
      </Suspense>
    </div>
    <div className="overflow-x-auto">
      <table className="w-full text-start text-theme-sm text-gray-700 dark:text-gray-200">
        <caption className="text-start">{t(item.label)} ({t(item.unit)})</caption>
        <thead><tr><th scope="col" className="p-2 text-start">{t("clinic.medical.measuredAt")}</th><th scope="col" className="p-2 text-start">{t("clinic.specialties.fields.value")}</th></tr></thead>
        <tbody>{item.points.map((p, index) => <tr key={`${p.at}:${index}`}><td className="p-2">{date.format(new Date(p.at))}</td><td className="p-2"><bdi>{number.format(p.value)}</bdi></td></tr>)}</tbody>
      </table>
    </div>
  </section>;
}
