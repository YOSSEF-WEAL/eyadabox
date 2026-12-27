import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import { useAuth } from "@/features/auth/AuthProvider";
import { backupService, type AutoBackupStatus } from "@/features/backups";
import { isTauriRuntime } from "@/lib/runtime/isTauriRuntime";

/** Administrators rarely open Settings, so a failed automatic backup is also shown on the dashboard. */
export default function BackupWarning() {
  const { t } = useTranslation();
  const { user } = useAuth();
  const isAdmin = user?.role === "admin";
  const [status, setStatus] = useState<AutoBackupStatus | null>(null);
  useEffect(() => {
    if (!isAdmin || !isTauriRuntime()) return;
    let current = true;
    const load = () => { void backupService.autoStatus().then((next) => { if (current) setStatus(next); }).catch(() => {}); };
    load();
    // The first attempt happens after the dashboard opens; later attempts are minutes apart.
    const timer = window.setInterval(load, 120_000);
    return () => { current = false; window.clearInterval(timer); };
  }, [isAdmin]);
  if (!isAdmin || !status || (!status.failed && !status.upgradeFailed)) return null;
  return <div role="alert" className="mb-6 rounded-lg bg-warning-50 p-3 text-theme-sm text-warning-700 dark:bg-warning-500/15 dark:text-warning-400">
    <p>{t(status.failed ? "clinic.backups.autoFailed" : "clinic.backups.upgradeFailed")}</p>
    <Link to="/settings" className="mt-1 inline-block font-medium underline">{t("clinic.backups.openSettings")}</Link>
  </div>;
}
