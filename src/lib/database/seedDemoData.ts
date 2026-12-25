export interface DemoSeedEnvironment {
  DEV?: boolean;
  VITE_SEED_DEMO_DATA?: string;
}

/**
 * Demo clinic records are seeded only through an explicit development path.
 * Both conditions must hold: a Vite dev build and the opt-in
 * `VITE_SEED_DEMO_DATA=true` environment variable. Production installers and
 * plain `npm run dev` runs never create demo practitioners, patients, or
 * appointments.
 */
export function shouldSeedDemoData(
  env: DemoSeedEnvironment | undefined | null,
): boolean {
  return env?.DEV === true && env.VITE_SEED_DEMO_DATA === "true";
}
