import type { TextKey } from "../../i18n/texts.ts";

interface Permission {
  /** As it is written on the page of Supabase. It is never translated. */
  name: string;
  /** What the app can't see without it */
  without: TextKey;
  isOfOrganization?: boolean;
}

/** What a Supabase token has to be allowed to read. The names are the ones in docs/stage1/collectors, and a test keeps the two together. */
export const PERMISSIONS: readonly Permission[] = [
  { name: "Organizations", without: "connect.without.plan", isOfOrganization: true },
  { name: "Organization settings", without: "connect.without.plan", isOfOrganization: true },
  { name: "Projects", without: "connect.without.projects" },
  { name: "Project settings", without: "connect.without.project" },
  { name: "Logs", without: "connect.without.logs" },
  { name: "Usage analytics", without: "connect.without.usage" },
  { name: "Advisors", without: "connect.without.advisors" },
  { name: "Edge Functions", without: "connect.without.functions" },
  { name: "Disk config", without: "connect.without.disk" },
  { name: "Read-only mode", without: "connect.without.readonly" },
  { name: "Backups", without: "connect.without.backups" },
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
