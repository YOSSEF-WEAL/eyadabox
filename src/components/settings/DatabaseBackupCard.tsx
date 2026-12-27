import { attachmentService } from "@/features/attachments";
import DangerConfirmDialog from "@/components/settings/DangerConfirmDialog";
import { backupLabel, backupService, backupTime, type AutoBackupStatus, type BackupInfo } from "@/features/backups";
import { isTauriRuntime } from "@/lib/runtime/isTauriRuntime";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

type Busy =
  "loading" | "creating" | "restoring" | "exporting" | "importing" | null;
type Notice = { tone: "success" | "error" | "info"; text: string };

// Native error codes shared by export and import, mapped to localized messages.
const FILE_ERROR_KEYS: Record<string, string> = {
  RESTORE_INVALID_BACKUP: "invalid",
  RESTORE_INTEGRITY_FAILED: "integrity",
  RESTORE_FOREIGN_KEY_FAILED: "foreignKey",
  RESTORE_INCOMPATIBLE_SCHEMA: "schema",
  RESTORE_SCHEMA_TOO_NEW: "schemaTooNew",
  RESTORE_CHECKSUM_MISMATCH: "checksum",
  RESTORE_UNAVAILABLE: "unavailable",
  BACKUP_UNAVAILABLE: "unavailable",
  BACKUP_DESTINATION_PROTECTED: "protected",
  DANGER_ZONE_FORBIDDEN: "forbidden",
};

function errorCode(error: unknown): string {
  if (typeof error === "string") return error;
  return error instanceof Error ? error.message : "";
}

export default function DatabaseBackupCard() {
  const { t, i18n } = useTranslation();
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [attachmentBytes, setAttachmentBytes] = useState<number | null>(null);
  const [auto, setAuto] = useState<AutoBackupStatus | null>(null);
  const [selected, setSelected] = useState("");
  const [busy, setBusy] = useState<Busy>("loading");
  const [notice, setNotice] = useState<Notice | null>(null);
  const [isConfirmOpen, setIsConfirmOpen] = useState(false);

  // Guards against stale asynchronous responses: a later load, or a mutation that changes the list,
  // invalidates an earlier in-flight load so it can no longer overwrite newer state.
  const loadRequestIdRef = useRef(0);
  const invalidateLoads = useCallback(() => {
    loadRequestIdRef.current += 1;
  }, []);

  const failureText = useCallback(
    (error: unknown) => {
      const key = FILE_ERROR_KEYS[errorCode(error)];
      return t(
        key
          ? `clinic.backups.fileErrors.${key}`
          : "clinic.backups.fileErrors.unavailable",
      );
    },
    [t],
  );

  const load = useCallback((keepNotice = false) => {
    const requestId = ++loadRequestIdRef.current;
    return Promise.all([backupService.listBackups(), attachmentService.total(), backupService.autoStatus()])
      .then(([items, bytes, status]) => {
        if (requestId !== loadRequestIdRef.current) return;
        setBackups(items);
        setAttachmentBytes(bytes);
        setAuto(status);
        setSelected((current) =>
          items.some((item) => item.name === current)
            ? current
            : (items[0]?.name ?? ""),
        );
        if (!keepNotice) setNotice(null);
      })
      .catch(() => {
        if (requestId === loadRequestIdRef.current && !keepNotice)
          setNotice({ tone: "error", text: t("clinic.backups.error") });
      })
      .finally(() => {
        if (requestId === loadRequestIdRef.current)
          setBusy((current) => (current === "loading" ? null : current));
      });
  }, [t]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    void load();
    const focus = () => {
      // Native dialogs return focus too; a refresh must not erase their result.
      void load(true);
    };
    window.addEventListener("focus", focus);
    return () => {
      window.removeEventListener("focus", focus);
      invalidateLoads();
    };
  }, [load, invalidateLoads]);

  const createBackup = async () => {
    invalidateLoads();
    setBusy("creating");
    setNotice(null);
    try {
      const backup = await backupService.createBackup();
      setBackups((current) => [
        backup,
        ...current.filter((item) => item.name !== backup.name),
      ]);
      setSelected(backup.name);
      setNotice({ tone: "success", text: t("clinic.backups.created") });
    } catch {
      setNotice({ tone: "error", text: t("clinic.backups.error") });
    } finally {
      invalidateLoads();
      setBusy(null);
    }
  };

  const exportBackup = async () => {
    if (!selected) return;
    // A language change can start a list refresh while the native dialog is open.
    invalidateLoads();
    setBusy("exporting");
    setNotice(null);
    try {
      const file = await backupService.exportBackup(selected);
      if (file === null)
        setNotice({ tone: "info", text: t("clinic.backups.exportCancelled") });
      else
        setNotice({
          tone: "success",
          text: t("clinic.backups.exported", { file }),
        });
    } catch (error) {
      setNotice({ tone: "error", text: failureText(error) });
    } finally {
      invalidateLoads();
      setBusy(null);
    }
  };

  const importBackup = async () => {
    invalidateLoads();
    setBusy("importing");
    setNotice(null);
    try {
      const backup = await backupService.importBackup();
      if (backup === null) {
        setNotice({ tone: "info", text: t("clinic.backups.importCancelled") });
      } else {
        setBackups((current) => [
          backup,
          ...current.filter((item) => item.name !== backup.name),
        ]);
        setSelected(backup.name);
        setNotice({
          tone: "success",
          text: t("clinic.backups.imported", { name: backupLabel(backup, t, i18n.language) }),
        });
      }
    } catch (error) {
      setNotice({ tone: "error", text: failureText(error) });
    } finally {
      invalidateLoads();
      setBusy(null);
    }
  };

  const restore = async () => {
    if (!selected) return;
    invalidateLoads();
    setBusy("restoring");
    try {
      await backupService.scheduleRestore(selected);
    } catch {
      invalidateLoads();
      setIsConfirmOpen(false);
      setNotice({ tone: "error", text: t("clinic.backups.error") });
      setBusy(null);
    }
  };

  if (!isTauriRuntime()) return null;

  const disabled = busy !== null;
  const selectedBackup = backups.find((backup) => backup.name === selected);
  const selectedLabel = selectedBackup ? backupLabel(selectedBackup, t, i18n.language) : "";
  const locale = i18n.language === "ar" ? "ar-EG" : "en-GB";
  const number = new Intl.NumberFormat(locale);
  const messageClass =
    notice?.tone === "error"
      ? "text-error-600 dark:text-error-400"
      : notice?.tone === "success"
        ? "text-success-600 dark:text-success-400"
        : "text-gray-500 dark:text-gray-400";

  return (
    <section className="mt-6 rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/3">
      <h2 className="text-theme-lg font-semibold text-gray-800 dark:text-white/90">
        {t("clinic.backups.title")}
      </h2>
      <p
        aria-live="polite"
        role="status"
        className={`mt-1 text-theme-sm ${messageClass}`}
      >
        {notice ? notice.text : t("clinic.backups.description")}
      </p>
      {auto && (
        <div className="mt-4 rounded-lg border border-gray-200 p-4 text-theme-sm text-gray-600 dark:border-gray-700 dark:text-gray-300">
          <h3 className="font-semibold text-gray-800 dark:text-white/90">{t("clinic.backups.autoTitle")}</h3>
          <p className="mt-1">{t("clinic.backups.autoDescription", { hours: number.format(auto.intervalHours), days: number.format(auto.keepDays) })}</p>
          <p className="mt-1">{auto.lastBackupAt === null ? t("clinic.backups.autoNone") : t("clinic.backups.autoLast", { date: backupTime(auto.lastBackupAt, locale) })}</p>
          <p className="mt-1">{t("clinic.backups.sameDevice")}</p>
          {(auto.failed || auto.upgradeFailed) && <p role="alert" className="mt-2 text-error-600 dark:text-error-400">{t(auto.failed ? "clinic.backups.autoFailed" : "clinic.backups.upgradeFailed")}</p>}
        </div>
      )}
      <p className="mt-2 text-theme-sm text-gray-600 dark:text-gray-300">
        {attachmentBytes === null
          ? t("clinic.attachments.backupSizeUnavailable")
          : t("clinic.attachments.backupSize", {
              size: new Intl.NumberFormat(
                i18n.language === "ar" ? "ar-EG" : "en-GB",
                { maximumFractionDigits: 2 },
              ).format(attachmentBytes / 1_000_000),
            })}
      </p>
      <div className="mt-4 flex flex-col gap-3 sm:flex-row sm:items-end">
        <label className="min-w-0 flex-1 text-theme-sm font-medium text-gray-700 dark:text-gray-300">
          <span className="mb-2 block">{t("clinic.backups.available")}</span>
          <select
            value={selected}
            onChange={(event) => setSelected(event.target.value)}
            disabled={disabled || backups.length === 0}
            className="h-11 w-full rounded-lg border border-gray-300 bg-transparent px-4 text-theme-sm text-gray-800 shadow-theme-xs disabled:opacity-50 dark:border-gray-700 dark:bg-gray-900 dark:text-white/90"
          >
            {backups.length === 0 ? (
              <option value="">{t("clinic.backups.empty")}</option>
            ) : (
              backups.map((backup) => (
                <option key={backup.name} value={backup.name}>
                  {backupLabel(backup, t, i18n.language)}
                </option>
              ))
            )}
          </select>
        </label>
        <div className="flex flex-wrap gap-3">
          <button
            type="button"
            onClick={() => void createBackup()}
            disabled={disabled}
            className="rounded-lg border border-gray-300 px-4 py-2.5 text-theme-sm font-medium text-gray-700 hover:bg-gray-100 disabled:opacity-50 dark:border-gray-700 dark:text-gray-300 dark:hover:bg-white/5"
          >
            {t("clinic.backups.create")}
          </button>
          <button
            type="button"
            onClick={() => void exportBackup()}
            disabled={!selected || disabled}
            className="rounded-lg border border-gray-300 px-4 py-2.5 text-theme-sm font-medium text-gray-700 hover:bg-gray-100 disabled:opacity-50 dark:border-gray-700 dark:text-gray-300 dark:hover:bg-white/5"
          >
            {t("clinic.backups.export")}
          </button>
          <button
            type="button"
            onClick={() => void importBackup()}
            disabled={disabled}
            className="rounded-lg border border-gray-300 px-4 py-2.5 text-theme-sm font-medium text-gray-700 hover:bg-gray-100 disabled:opacity-50 dark:border-gray-700 dark:text-gray-300 dark:hover:bg-white/5"
          >
            {t("clinic.backups.import")}
          </button>
          <button
            type="button"
            onClick={() => setIsConfirmOpen(true)}
            disabled={!selected || disabled}
            className="rounded-lg bg-error-500 px-4 py-2.5 text-theme-sm font-medium text-white hover:bg-error-600 disabled:opacity-50"
          >
            {t("clinic.backups.restore")}
          </button>
        </div>
      </div>
      <DangerConfirmDialog
        isOpen={isConfirmOpen}
        title={t("clinic.backups.restore")}
        description={t("clinic.backups.restoreDescription")}
        sentence={t("clinic.backups.restoreSentence", { name: selectedLabel })}
        confirmAction={t("clinic.backups.restore")}
        busy={busy === "restoring"}
        onCancel={() => {
          if (busy !== "restoring") setIsConfirmOpen(false);
        }}
        onConfirm={() => void restore()}
      />
    </section>
  );
}
