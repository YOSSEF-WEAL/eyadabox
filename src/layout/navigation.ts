import type { AuthRole } from "../features/auth/domain/types";

export const navigation = [
  { key: "clinicDashboard", path: "/" },
  { key: "appointments", path: "/appointments" },
  { key: "waiting", path: "/waiting" },
  { key: "patients", path: "/patients" },
  { key: "billing", path: "/billing", cashier: true },
  { key: "practitioners", path: "/practitioners" },
  { key: "staff", path: "/staff", admin: true },
  { key: "clinicSettings", path: "/settings", admin: true },
  { key: "reports", path: "/reports", admin: true },
] as const;
export function navigationForRole(role: AuthRole | undefined) {
  return navigation.filter(
    (item) =>
      role &&
      (!("admin" in item) || role === "admin") &&
      (!("cashier" in item) || role !== "doctor"),
  );
}
