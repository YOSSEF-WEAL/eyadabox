import { useCallback, useEffect, useRef, useState } from "react";
import { useAuth } from "@/features/auth/AuthProvider";
import { medicalService, type MedicalRecord } from "@/features/medical";
import { LatestRequest } from "@/features/appointments/domain/latestRequest";
export function useMedicalRecord(patientId: string | undefined) {
  const { user } = useAuth();
  const allowed = user?.role === "admin" || user?.role === "doctor";
  const key = JSON.stringify([patientId, user?.id, user?.role]);
  const [result, setResult] = useState<{
    key: string;
    data: MedicalRecord | null;
    failed: boolean;
  } | null>(null);
  const requests = useRef(new LatestRequest());
  const reload = useCallback(() => {
    if (!allowed || !patientId) return Promise.resolve();
    return requests.current.run(
      () => medicalService.load(patientId),
      (data) => setResult({ key, data, failed: false }),
      () => setResult({ key, data: null, failed: true }),
      () => {},
    );
  }, [allowed, patientId, key]);
  useEffect(() => {
    void reload();
    const onFocus = () => { void reload(); };
    window.addEventListener("focus", onFocus);
    const guard = requests.current;
    return () => { window.removeEventListener("focus", onFocus); guard.cancel(); };
  }, [reload]);
  return {
    allowed,
    data: allowed && result?.key === key ? result.data : null,
    loading: allowed && !!patientId && result?.key !== key,
    failed: allowed && result?.key === key && result.failed,
    reload,
  };
}
