import { useState } from "react";
import { useTranslation } from "react-i18next";
import Label from "@/components/form/Label";
import TextArea from "@/components/form/input/TextArea";
import Button from "@/components/ui/button/Button";
import {
  medicalService,
  type MedicalProfile,
  type MedicalProfileInput,
} from "@/features/medical";
export default function MedicalProfileEditor({
  patientId,
  profile,
  onSaved,
  onClose,
}: {
  patientId: string;
  profile: MedicalProfile;
  onSaved: () => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const [state, setState] = useState<MedicalProfileInput>({
      allergyState: profile.allergyState,
      allergies: profile.allergies,
      chronicConditions: profile.chronicConditions,
      currentMedications: profile.currentMedications,
    }),
    [allergies, setAllergies] = useState(profile.allergies.join("\n")),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<string | null>(null);
  const save = async () => {
    setBusy(true);
    setError(null);
    try {
      await medicalService.saveProfile(patientId, profile.revision, {
        ...state,
        allergies:
          state.allergyState === "recorded"
            ? allergies
                .split(/\r?\n/)
                .map((a) => a.trim())
                .filter(Boolean)
            : [],
      });
      onSaved();
    } catch (error) {
      setError(
        t(
          error instanceof Error && error.message === "MEDICAL_STALE"
            ? "clinic.medical.stale"
            : "clinic.medical.saveError",
        ),
      );
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="space-y-4 p-6">
      <h2 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">
        {t("clinic.medical.editProfile")}
      </h2>
      {error && (
        <p
          role="alert"
          className="text-theme-sm text-error-600 dark:text-error-400"
        >
          {error}
        </p>
      )}
      <div>
        <Label htmlFor="allergy-state">{t("clinic.medical.allergies")}</Label>
        <select
          id="allergy-state"
          value={state.allergyState}
          disabled={busy}
          onChange={(e) =>
            setState({
              ...state,
              allergyState: e.target
                .value as MedicalProfileInput["allergyState"],
            })
          }
          className="h-11 w-full rounded-lg border border-gray-300 bg-white px-4 text-theme-sm text-gray-800 dark:border-gray-700 dark:bg-gray-900 dark:text-white/90"
        >
          {["not_recorded", "none_known", "recorded"].map((value) => (
            <option key={value} value={value}>
              {t(`clinic.medical.allergyStates.${value}`)}
            </option>
          ))}
        </select>
      </div>
      {state.allergyState === "recorded" && (
        <div>
          <Label>{t("clinic.medical.allergyItems")}</Label>
          <TextArea
            value={allergies}
            onChange={setAllergies}
            placeholder={t("clinic.medical.allergyPlaceholder")}
            disabled={busy}
          />
        </div>
      )}
      <div>
        <Label>{t("clinic.medical.chronicConditions")}</Label>
        <TextArea
          value={state.chronicConditions}
          onChange={(chronicConditions) =>
            setState({ ...state, chronicConditions })
          }
          placeholder=""
          disabled={busy}
        />
      </div>
      <div>
        <Label>{t("clinic.medical.currentMedications")}</Label>
        <TextArea
          value={state.currentMedications}
          onChange={(currentMedications) =>
            setState({ ...state, currentMedications })
          }
          placeholder=""
          disabled={busy}
        />
      </div>
      <div className="flex justify-end gap-3">
        <Button variant="outline" disabled={busy} onClick={onClose}>
          {t("clinic.actions.cancel")}
        </Button>
        <Button disabled={busy} onClick={() => void save()}>
          {t("clinic.actions.save")}
        </Button>
      </div>
    </div>
  );
}
