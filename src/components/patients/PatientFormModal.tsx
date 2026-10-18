import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import { Modal } from "@/components/ui/modal";
import {
  patientService,
  validatePhone,
  type CreatePatientInput,
  type Patient,
  type PatientSaveOptions,
} from "@/features/patients";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";

type PatientFormModalProps = {
  isOpen: boolean;
  patient: Patient | null;
  error: string | null;
  isSaving: boolean;
  onClose: () => void;
  onSave: (
    input: CreatePatientInput,
    options?: PatientSaveOptions,
  ) => Promise<void>;
};

function PatientForm({
  patient,
  error,
  isSaving,
  onClose,
  onSave,
}: Omit<PatientFormModalProps, "isOpen">) {
  const { t } = useTranslation();
  const [form, setForm] = useState<CreatePatientInput>({
    fullName: patient?.fullName ?? "",
    phone: patient?.phone ?? "",
    dateOfBirth: patient?.dateOfBirth ?? "",
    sex: patient?.sex ?? undefined,
    address: patient?.address ?? "",
    notes: patient?.notes ?? "",
  });
  const [phoneError, setPhoneError] = useState<string | null>(null);
  const [duplicatePatients, setDuplicatePatients] = useState<Patient[]>([]);
  const [acknowledgeDuplicate, setAcknowledgeDuplicate] = useState(false);
  const [isChecking, setIsChecking] = useState(false);
  const lookupRequestId = useRef(0);

  const setValue = <Key extends keyof CreatePatientInput>(
    key: Key,
    value: CreatePatientInput[Key],
  ) => {
    if (key === "phone") {
      // Invalidate any in-flight duplicate lookup so a stale result cannot be
      // applied to the new phone value.
      lookupRequestId.current += 1;
      setPhoneError(null);
      setDuplicatePatients([]);
      setAcknowledgeDuplicate(false);
      setIsChecking(false);
    }
    setForm((current) => ({ ...current, [key]: value }));
  };

  const handleSubmit = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const phone = validatePhone(form.phone);
    if (!phone.ok) {
      setPhoneError(t("clinic.patients.phoneInvalid"));
      return;
    }

    if (duplicatePatients.length > 0) {
      // Explicit guard: the disabled button is only a visual hint and must not
      // be the sole protection against saving an unacknowledged duplicate.
      if (!acknowledgeDuplicate) return;
      await onSave(
        { ...form, phone: phone.value ?? "" },
        { acknowledgeDuplicatePhone: true },
      );
      return;
    }

    const requestId = (lookupRequestId.current += 1);
    setIsChecking(true);
    let duplicates: Patient[];
    try {
      duplicates = await patientService.findDuplicatesByPhone(
        phone.value,
        patient?.id,
      );
    } catch {
      if (lookupRequestId.current === requestId) {
        setPhoneError(t("clinic.patients.duplicateCheckFailed"));
      }
      return;
    } finally {
      if (lookupRequestId.current === requestId) setIsChecking(false);
    }

    // The phone changed while the lookup was running: discard the stale result.
    if (lookupRequestId.current !== requestId) return;

    if (duplicates.length > 0) {
      setDuplicatePatients(duplicates);
      return;
    }

    await onSave({ ...form, phone: phone.value ?? "" });
  };

  return (
    <form onSubmit={handleSubmit} className="p-6 sm:p-8">
      <h2 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">
        {t(patient ? "clinic.patients.editTitle" : "clinic.patients.addTitle")}
      </h2>
      <p className="mt-1 text-theme-sm text-gray-500 dark:text-gray-400">
        {t("clinic.patients.formDescription")}
      </p>
      {error && (
        <p className="mt-4 rounded-lg bg-error-50 p-3 text-theme-sm text-error-600 dark:bg-error-500/15 dark:text-error-400">
          {error}
        </p>
      )}
      <div className="mt-6 grid gap-5 sm:grid-cols-2">
        <div className="sm:col-span-2">
          <Label htmlFor="patient-name">
            {t("clinic.patients.fields.fullName")}
          </Label>
          <Input
            id="patient-name"
            value={form.fullName}
            onChange={(event) => setValue("fullName", event.target.value)}
            required
          />
        </div>
        <div>
          <Label htmlFor="patient-phone">
            {t("clinic.patients.fields.phone")}
          </Label>
          <Input
            id="patient-phone"
            inputMode="tel"
            value={form.phone}
            onChange={(event) => setValue("phone", event.target.value)}
          />
          {phoneError && (
            <p className="mt-2 text-theme-xs text-error-600 dark:text-error-400">
              {phoneError}
            </p>
          )}
        </div>
        <div>
          <Label htmlFor="patient-birth-date">
            {t("clinic.patients.fields.dateOfBirth")}
          </Label>
          <Input
            id="patient-birth-date"
            type="date"
            value={form.dateOfBirth}
            onChange={(event) => setValue("dateOfBirth", event.target.value)}
          />
        </div>
        <div>
          <Label htmlFor="patient-sex">{t("clinic.patients.fields.sex")}</Label>
          <select
            id="patient-sex"
            value={form.sex ?? ""}
            onChange={(event) =>
              setValue(
                "sex",
                event.target.value
                  ? (event.target.value as CreatePatientInput["sex"])
                  : undefined,
              )
            }
            className="h-11 w-full rounded-lg border border-gray-300 bg-transparent px-4 text-sm text-gray-800 shadow-theme-xs focus:border-brand-300 focus:ring-3 focus:ring-brand-500/20 focus:outline-hidden dark:border-gray-700 dark:bg-gray-900 dark:text-white/90 dark:focus:border-brand-800"
          >
            <option value="">
              {t("clinic.patients.sexOptions.unspecified")}
            </option>
            <option value="female">
              {t("clinic.patients.sexOptions.female")}
            </option>
            <option value="male">{t("clinic.patients.sexOptions.male")}</option>
          </select>
        </div>
        <div>
          <Label htmlFor="patient-address">
            {t("clinic.patients.fields.address")}
          </Label>
          <Input
            id="patient-address"
            value={form.address}
            onChange={(event) => setValue("address", event.target.value)}
          />
        </div>
        <div className="sm:col-span-2">
          <Label htmlFor="patient-notes">
            {t("clinic.patients.fields.notes")}
          </Label>
          <textarea
            id="patient-notes"
            value={form.notes}
            onChange={(event) => setValue("notes", event.target.value)}
            rows={3}
            className="w-full rounded-lg border border-gray-300 bg-transparent px-4 py-3 text-sm text-gray-800 shadow-theme-xs focus:border-brand-300 focus:ring-3 focus:ring-brand-500/20 focus:outline-hidden dark:border-gray-700 dark:bg-gray-900 dark:text-white/90 dark:focus:border-brand-800"
          />
        </div>
      </div>
      {duplicatePatients.length > 0 && (
        <div className="mt-5 rounded-xl border border-warning-200 bg-warning-50 p-4 dark:border-warning-500/30 dark:bg-warning-500/10">
          <p className="text-theme-sm font-semibold text-warning-700 dark:text-orange-400">
            {t("clinic.patients.duplicatePhoneTitle")}
          </p>
          <p className="mt-1 text-theme-sm text-gray-600 dark:text-gray-300">
            {t("clinic.patients.duplicatePhoneWarning", {
              names: duplicatePatients.map((item) => item.fullName).join(", "),
            })}
          </p>
          <label className="mt-3 flex items-start gap-3 text-theme-sm font-medium text-gray-700 dark:text-gray-200">
            <input
              type="checkbox"
              checked={acknowledgeDuplicate}
              onChange={(event) =>
                setAcknowledgeDuplicate(event.target.checked)
              }
              className="mt-0.5 size-4 rounded border-warning-300 text-warning-500 focus:ring-warning-500 dark:border-warning-500/50"
            />
            {t("clinic.patients.duplicatePhoneAcknowledge")}
          </label>
        </div>
      )}
      <div className="mt-7 flex justify-end gap-3">
        <button
          type="button"
          onClick={onClose}
          className="rounded-lg px-4 py-3 text-theme-sm font-medium text-gray-700 hover:bg-gray-100 dark:text-gray-300 dark:hover:bg-white/5"
        >
          {t("clinic.actions.cancel")}
        </button>
        <button
          type="submit"
          disabled={
            isSaving ||
            isChecking ||
            (duplicatePatients.length > 0 && !acknowledgeDuplicate)
          }
          className="rounded-lg bg-brand-500 px-4 py-3 text-theme-sm font-medium text-white hover:bg-brand-600 disabled:cursor-not-allowed disabled:opacity-50"
        >
          {t(isSaving ? "clinic.actions.saving" : "clinic.actions.save")}
        </button>
      </div>
    </form>
  );
}

export default function PatientFormModal({
  isOpen,
  patient,
  error,
  isSaving,
  onClose,
  onSave,
}: PatientFormModalProps) {
  const { t } = useTranslation();
  return (
    <Modal
      isOpen={isOpen}
      onClose={onClose}
      closeLabel={t("common.close")}
      className="max-w-2xl"
    >
      <PatientForm
        key={patient?.id ?? "new"}
        patient={patient}
        error={error}
        isSaving={isSaving}
        onClose={onClose}
        onSave={onSave}
      />
    </Modal>
  );
}
