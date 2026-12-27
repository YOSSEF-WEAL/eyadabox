import { Route, BrowserRouter as Router, Routes } from "react-router";
import { ScrollToTop } from "./components/common/ScrollToTop";
import AppLayout from "./layout/AppLayout";
import ClinicAuth from "./pages/AuthPages/ClinicAuth";
import { RequireAdmin, RequireAuth, RequireCashier } from "./features/auth/RequireAuth";
import Dashboard from "./pages/Clinic/Dashboard";
import Appointments from "./pages/Clinic/Appointments";
import Waiting from "./pages/Clinic/Waiting";
import Patients from "./pages/Clinic/Patients";
import PatientDetails from "./pages/Clinic/PatientDetails";
import Practitioners from "./pages/Clinic/Practitioners";
import PractitionerDetails from "./pages/Clinic/PractitionerDetails";
import PractitionerEditor from "./pages/Clinic/PractitionerEditor";
import Settings from "./pages/Clinic/Settings";
import Billing from "./pages/Clinic/Billing";
import Reports from "./pages/Clinic/Reports";
import Staff from "./pages/Clinic/Staff";
import NotFound from "./pages/OtherPage/NotFound";
import UserProfiles from "./pages/UserProfiles";

export default function App() {
  return (
    <>
      <Router>
        <ScrollToTop />
        <Routes>
          {/* Dashboard Layout */}
          <Route element={<RequireAuth />}>
          <Route element={<AppLayout />}>
            <Route index path="/" element={<Dashboard />} />
            <Route path="/appointments" element={<Appointments />} />
            <Route path="/waiting" element={<Waiting />} />
            <Route path="/patients" element={<Patients />} />
            <Route path="/patients/:patientId" element={<PatientDetails />} />
            <Route path="/practitioners" element={<Practitioners />} />
            <Route path="/practitioners/new" element={<PractitionerEditor />} />
            <Route
              path="/practitioners/:practitionerId"
              element={<PractitionerDetails />}
            />
            <Route
              path="/practitioners/:practitionerId/edit"
              element={<PractitionerEditor />}
            />
            <Route element={<RequireCashier />}>
              <Route path="/billing" element={<Billing />} />
            </Route>
            <Route element={<RequireAdmin />}>
              <Route path="/settings" element={<Settings />} />
              <Route path="/staff" element={<Staff />} />
              <Route path="/reports" element={<Reports />} />
            </Route>

            {/* Others Page */}
            <Route path="/profile" element={<UserProfiles />} />
          </Route>
          </Route>

          {/* Auth Layout */}
          <Route path="/signin" element={<ClinicAuth />} />
          <Route path="/setup" element={<ClinicAuth setup />} />

          {/* Fallback Route */}
          <Route path="*" element={<NotFound />} />
        </Routes>
      </Router>
    </>
  );
}
