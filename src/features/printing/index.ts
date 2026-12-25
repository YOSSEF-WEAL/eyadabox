import { appointmentService } from "@/features/appointments";
import { patientService } from "@/features/patients";
import { practitionerService } from "@/features/practitioners";
import { clinicSettingsService } from "@/features/settings";
import { PrintingService } from "./services/printingService";
export const printingService = new PrintingService({
  appointments: appointmentService,
  patients: patientService,
  practitioners: practitionerService,
  settings: clinicSettingsService,
});
