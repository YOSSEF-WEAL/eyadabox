import { useTranslation } from "react-i18next";
import Label from "@/components/form/Label";
import { catalogue } from "@/features/specialties/catalogue";

interface Props { id: string; value: string; onChange: (value: string) => void; disabled?: boolean }
export default function SpecialtySelect({ id, value, onChange, disabled }: Props) {
  const { t } = useTranslation();
  // Controlled native select keeps the required empty setup choice and supports
  // explicit reloads after optimistic conflicts (the template Select is uncontrolled).
  return <div>
    <Label htmlFor={id}>{t("clinic.specialties.ui.primary")}</Label>
    <select id={id} required value={value} onChange={(e) => onChange(e.target.value)} disabled={disabled}
      className="h-11 w-full rounded-lg border border-gray-300 bg-white px-3 text-theme-sm text-gray-800 shadow-theme-xs focus:border-brand-300 focus:outline-hidden disabled:opacity-50 dark:border-gray-700 dark:bg-gray-900 dark:text-white/90">
      <option value="" disabled>{t("clinic.specialties.ui.choose")}</option>
      {catalogue.specialties.map((item) => <option key={item.id} value={item.id}>{t(item.label)}</option>)}
    </select>
  </div>;
}
