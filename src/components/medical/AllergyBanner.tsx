import { useTranslation } from "react-i18next";
import type { MedicalProfile } from "@/features/medical";
export default function AllergyBanner({
  profile,
  loading,
  failed,
}: {
  profile?: MedicalProfile;
  loading: boolean;
  failed: boolean;
}) {
  const { t } = useTranslation();
  const recorded = profile?.allergyState === "recorded";
  return (
    <aside
      role={recorded ? "note" : undefined}
      className={`m-5 rounded-xl border p-4 text-theme-sm ${recorded ? "border-error-200 bg-error-50 text-error-700 dark:border-error-500/30 dark:bg-error-500/10 dark:text-error-400" : "border-gray-200 bg-gray-50 text-gray-700 dark:border-gray-700 dark:bg-gray-800 dark:text-gray-200"}`}
    >
      <h2 className="font-semibold">{t("clinic.medical.allergies")}</h2>
      {loading ? (
        <p>{t("clinic.actions.loading")}</p>
      ) : failed || !profile ? (
        <p>{t("clinic.medical.loadError")}</p>
      ) : (
        <>
          <p className="mt-1">
            {t(`clinic.medical.allergyStates.${profile.allergyState}`)}
          </p>
          {recorded && (
            <ul className="mt-2 list-inside list-disc">
              {profile.allergies.map((item, index) => (
                <li key={index}>{item}</li>
              ))}
            </ul>
          )}
        </>
      )}
    </aside>
  );
}
