import PatientFormModal from "@/components/patients/PatientFormModal";
import PatientTable from "@/components/patients/PatientTable";
import PageBreadCrumb from "@/components/common/PageBreadCrumb";
import PageMeta from "@/components/common/PageMeta";
import PatientSearchControls from "@/components/patients/PatientSearchControls";
import { patientService, DUPLICATE_PHONE_CODE, type CreatePatientInput, type Patient, type PatientSaveOptions, type PatientSearchMode } from "@/features/patients";
import { useModal } from "@/hooks/useModal";
import { PlusIcon } from "@/icons";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";

export default function Patients() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { isOpen, openModal, closeModal } = useModal();
  const [patients, setPatients] = useState<Patient[]>([]);
  const [query, setQuery] = useState("");
  const [searchMode, setSearchMode] = useState<PatientSearchMode>("name");
  const [selectedPatient, setSelectedPatient] = useState<Patient | null>(null);
  const [isLoading, setIsLoading] = useState(true);
  const [isSaving, setIsSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const requestIdRef = useRef(0);
  const loadPatients = useCallback((searchQuery: string) => {
    const requestId = ++requestIdRef.current;
    return patientService.search(searchQuery, searchMode)
      .then((result) => {
        if (requestId !== requestIdRef.current) return;
        setError(null);
        setPatients(result);
      })
      .catch(() => {
        if (requestId === requestIdRef.current) setError(t("clinic.patients.loadError"));
      })
      .finally(() => {
        if (requestId === requestIdRef.current) setIsLoading(false);
      });
  }, [searchMode, t]);

  useEffect(() => { void loadPatients(query); }, [loadPatients, query]);

  const handleAdd = () => { setSelectedPatient(null); setError(null); openModal(); };
  const handleEdit = (patient: Patient) => { setSelectedPatient(patient); setError(null); openModal(); };
  const handleClose = () => { setError(null); closeModal(); };

  const handleSave = async (input: CreatePatientInput, options?: PatientSaveOptions) => {
    setIsSaving(true);
    setError(null);
    try {
      if (selectedPatient) await patientService.update(selectedPatient.id, input, options);
      else await patientService.create(input, options);
      setIsLoading(true);
      await loadPatients(query);
      closeModal();
    } catch (saveError) {
      const message = saveError instanceof Error ? saveError.message : "";
      setError(message === DUPLICATE_PHONE_CODE ? t("clinic.patients.duplicatePhoneError") : message === "PATIENT_PHONE_INVALID" ? t("clinic.patients.phoneInvalid") : saveError instanceof Error ? saveError.message : t("clinic.patients.saveError"));
    } finally {
      setIsSaving(false);
    }
  };

  const handleView = (patient: Patient) => navigate(`/patients/${patient.id}`);

  return (
    <>
      <PageMeta title={`${t("clinic.modules.patients.title")} | Clinic Desk`} description={t("clinic.modules.patients.description")} />
      <PageBreadCrumb pageTitle={t("clinic.modules.patients.title")} />
      <section className="rounded-2xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-white/3">
        <div className="flex flex-col gap-4 border-b border-gray-100 p-5 sm:flex-row sm:items-center sm:justify-between dark:border-gray-800">
          <div><h1 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">{t("clinic.modules.patients.title")}</h1><p className="mt-1 text-theme-sm text-gray-500 dark:text-gray-400">{t("clinic.modules.patients.description")}</p></div>
          <button type="button" onClick={handleAdd} className="inline-flex items-center justify-center gap-2 rounded-lg bg-brand-500 px-4 py-3 text-theme-sm font-medium text-white hover:bg-brand-600"><PlusIcon className="size-4" />{t("clinic.patients.addPatient")}</button>
        </div>
        <div className="p-5">
          <div className="max-w-md"><PatientSearchControls query={query} mode={searchMode} onQueryChange={(value) => { if (value === query) return; setIsLoading(true); setQuery(value); }} onModeChange={(mode) => { if (mode === searchMode && !query) return; setIsLoading(true); setSearchMode(mode); setQuery(""); }} /></div>
        </div>
        {isLoading ? <div className="py-14 text-center text-theme-sm text-gray-500 dark:text-gray-400">{t("clinic.actions.loading")}</div> : <PatientTable patients={patients} onEdit={handleEdit} onView={handleView} />}
      </section>
      <PatientFormModal isOpen={isOpen} patient={selectedPatient} error={error} isSaving={isSaving} onClose={handleClose} onSave={handleSave} />
    </>
  );
}
