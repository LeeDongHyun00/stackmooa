import type { TextKey } from "../../i18n/texts.ts";

/** The parts of the page, from the top. The last one is easily missed. */
export const GROUPS = ["Project", "Database", "Application services", "Infrastructure and delivery", "Account and organization"] as const;

interface Permission {
  /** As it is written on the page of Supabase. It is never translated. */
  name: string;
  /** What the app can't see without it */
  without: TextKey;
  /** The part of the page it is in */
  group: (typeof GROUPS)[number];
}


/** What a Supabase token has to be allowed to read, in the order of the page. The names are the ones in docs/stage1/collectors, and a test keeps the two together. */
export const PERMISSIONS: readonly Permission[] = [
  { name: "Project settings", without: "connect.without.project", group: "Project" },
  { name: "Advisors", without: "connect.without.advisors", group: "Project" },
  { name: "Logs", without: "connect.without.logs", group: "Project" },
  { name: "Usage analytics", without: "connect.without.usage", group: "Project" },
  { name: "Backups", without: "connect.without.backups", group: "Database" },
  { name: "Read-only mode", without: "connect.without.readonly", group: "Database" },
  { name: "Edge Functions", without: "connect.without.functions", group: "Application services" },
  { name: "Disk config", without: "connect.without.disk", group: "Infrastructure and delivery" },
  { name: "Organizations", without: "connect.without.plan", group: "Account and organization" },
  { name: "Projects", without: "connect.without.projects", group: "Account and organization" },
  { name: "Organization settings", without: "connect.without.plan", group: "Account and organization" },
];

export interface Gap {
  names: string[];
  without: TextKey | null;
}

/** The two of the organization close the same door, so they are said together. A name nobody knows is still said. */
export function gapsOf(names: readonly string[]): Gap[] {
  const gaps = new Map<string, Gap>();
  for (const name of names) {
    const without = PERMISSIONS.find((one) => one.name === name)?.without ?? null;
    const key = without ?? name;
    gaps.set(key, { names: [...(gaps.get(key)?.names ?? []), name], without });
  }
  return [...gaps.values()];
}
