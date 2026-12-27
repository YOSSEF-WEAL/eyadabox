import { useTranslation } from "react-i18next";
import Label from "@/components/form/Label";
import { paymentMethods, type PaymentMethod } from "@/features/billing";

const selectClass = "h-11 w-full rounded-lg border border-gray-300 bg-white px-3 text-theme-sm text-gray-800 disabled:opacity-50 dark:border-gray-700 dark:bg-gray-900 dark:text-white/90";
export function SelectField({ id, label, value, disabled, onChange, options }: { id: string; label: string; value: string; disabled?: boolean; onChange: (value: string) => void; options: { value: string; label: string }[] }) {
  return <div><Label htmlFor={id}>{label}</Label><select id={id} className={selectClass} value={value} disabled={disabled} onChange={(event) => onChange(event.target.value)}>{options.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}</select></div>;
}
export function MethodField({ id, label, value, disabled, onChange }: { id: string; label?: string; value: PaymentMethod; disabled?: boolean; onChange: (value: PaymentMethod) => void }) {
  const { t } = useTranslation();
  return <SelectField id={id} label={label ?? t("clinic.billing.method")} value={value} disabled={disabled} onChange={(next) => onChange(next as PaymentMethod)} options={paymentMethods.map((method) => ({ value: method, label: t(`clinic.billing.methods.${method}`) }))} />;
}
export function ErrorText({ children }: { children?: string }) {
  return children ? <p role="alert" className="rounded-lg bg-error-50 p-3 text-theme-sm text-error-700 dark:bg-error-500/10 dark:text-error-300">{children}</p> : null;
}
