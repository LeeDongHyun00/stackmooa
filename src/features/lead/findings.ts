import type { FindingRef } from "../../../docs/stage1/contracts/ipc.ts";
import type { Finding, Headline, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";

/** A problem that ended and came back has the same id. Only with the time it was opened it is one problem. */
export const keyOf = ({ id, startedAt }: Pick<Finding, "id" | "startedAt">): string => `${id} ${startedAt}`;

export const refOf = (serviceId: string, { id, startedAt }: Finding): FindingRef => ({ serviceId, findingId: id, openedAt: startedAt });

/** Only what can wait may be put away (A-15). Rust refuses dangers and questions, too. */
export const canFold = ({ nature, severity, question }: Finding): boolean => nature === "preventive" && severity !== "critical" && question === null;

/** Taken over from Supabase's own check */
export const isOfficial = ({ source }: Finding): boolean => source === "SB-3" || source === "PC-10";

export interface Sorted {
  /** The problem that the headline is about */
  lead: Finding | null;
  open: Finding[];
  /** Put away, or answered as intended */
  away: Finding[];
}

const isLinked = ({ link }: Headline, { id, startedAt }: Finding): boolean => link?.kind === "finding" && link.id === id && link.openedAt === startedAt;

/** The problem of the headline comes first, then dangers and what happens now, then what can wait. */
export function sortFindings({ headline, findings }: HomeSnapshot): Sorted {
  const rank = (one: Finding): number => {
    if (isLinked(headline, one)) return 0;
    if (one.severity === "critical") return 1;
    return one.nature === "incident" ? 2 : 3;
  };
  const open = findings.filter((one) => one.status === "open" && one.foldedAt === null).toSorted((a, b) => rank(a) - rank(b));
  return {
    lead: open.find((one) => isLinked(headline, one)) ?? null,
    open,
    away: findings.filter((one) => one.status === "accepted" || (one.status === "open" && one.foldedAt !== null)),
  };
}
