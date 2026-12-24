import type { FindingRef } from "../../../docs/stage1/contracts/ipc.ts";
import type { Finding, Headline, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";

/** 같은 문제가 끝났다가 다시 열리면 id가 같다. 처음 열린 때까지 보아야 하나로 정해진다. */
export const keyOf = ({ id, startedAt }: Pick<Finding, "id" | "startedAt">): string => `${id} ${startedAt}`;

export const refOf = (serviceId: string, { id, startedAt }: Finding): FindingRef => ({ serviceId, findingId: id, openedAt: startedAt });

/** 접어 두기는 미리 챙길 일에만 있다(A-15). 위험과 질문은 Rust도 거절한다. */
export const canFold = ({ nature, severity, question }: Finding): boolean => nature === "preventive" && severity !== "critical" && question === null;

/** Supabase가 스스로 점검한 결과를 옮긴 문제 */
export const isOfficial = ({ source }: Finding): boolean => source === "SB-3" || source === "PC-10";

export interface Sorted {
  /** 문장이 가리키는 문제. 없으면 null */
  lead: Finding | null;
  open: Finding[];
  resolved: Finding[];
  /** 접어 두었거나 모두 의도했다고 답한 문제 */
  away: Finding[];
}

const isLinked = ({ link }: Headline, { id, startedAt }: Finding): boolean => link?.kind === "finding" && link.id === id && link.openedAt === startedAt;

/** 문장이 가리키는 문제가 맨 앞이고, 지금 생긴 일과 위험이 미리 챙길 일보다 앞선다. */
export function sortFindings({ headline, findings }: HomeSnapshot): Sorted {
  const rank = (one: Finding): number => {
    if (isLinked(headline, one)) return 0;
    return one.nature === "incident" || one.severity === "critical" ? 1 : 2;
  };
  const open = findings.filter((one) => one.status === "open" && one.foldedAt === null).toSorted((a, b) => rank(a) - rank(b));
  return {
    lead: open.find((one) => isLinked(headline, one)) ?? null,
    open,
    resolved: findings.filter((one) => one.status === "resolved"),
    away: findings.filter((one) => one.status === "accepted" || (one.status === "open" && one.foldedAt !== null)),
  };
}
