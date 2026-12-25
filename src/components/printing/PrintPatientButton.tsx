import { useState } from "react";
import { useTranslation } from "react-i18next";
import Button from "@/components/ui/button/Button";
import { printingService } from "@/features/printing";
import { useClinicPrint } from "@/hooks/useClinicPrint";

export default function PrintPatientButton({
  patientId,
}: {
  patientId: string;
}) {
  const { t } = useTranslation();
  const { print, portal } = useClinicPrint();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(false);
  const run = async () => {
    setBusy(true);
    setError(false);
    try {
      await print(await printingService.patient(patientId));
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  };
  return (
    <div>
      <Button
        size="sm"
        variant="outline"
        disabled={busy}
        onClick={() => void run()}
      >
        {t(busy ? "clinic.print.preparing" : "clinic.print.patient")}
      </Button>
      {error && (
        <p
          role="alert"
          className="mt-2 text-theme-sm text-error-600 dark:text-error-400"
        >
          {t("clinic.print.error")}
        </p>
      )}
      {portal}
    </div>
  );
}
