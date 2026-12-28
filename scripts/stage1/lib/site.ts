// 어느 주소를 보고, 어떤 응답을 "열린다"고 할지 정한다(10-3). 뜻은 docs/stage1/03-rules.md 9장에 있다.

import { byText } from "./world.ts";

export interface Domain { name: string; verified: boolean; redirect: string | null }

const isWildcard = ({ name }: Domain): boolean => name.startsWith("*.");
const isVercelName = ({ name }: Domain): boolean => name.endsWith(".vercel.app");

/** 확인할 수 있는 도메인. 와일드카드는 열어 볼 주소가 없고, 리다이렉트는 도착한 곳을 따로 본다. */
export function watchable(domains: Domain[]): Domain[] {
  return domains.filter((one) => one.verified && !one.redirect && !isWildcard(one));
}

/** 운영 도메인: 사용자가 고른 것, 없으면 직접 산 도메인 가운데 가장 짧은 것. 목록의 순서와 상관없이 늘 같은 답이다. */
export function mainDomain(domains: Domain[], chosen: string | null = null): string | null {
  const all = watchable(domains);
  if (chosen && all.some((one) => one.name === chosen)) return chosen;
  return all.toSorted((a, b) => Number(isVercelName(a)) - Number(isVercelName(b)) || a.name.length - b.name.length || byText(a.name, b.name))[0]?.name ?? null;
}

/** 마지막으로 받은 응답. 사용자의 도메인 안에서 넘겨 준 곳은 따라가 보고, 밖으로 넘기면 따라가지 않아 넘긴 응답이 마지막이다. */
export interface Answer { status: number; /** 응답 머리말. 이름은 소문자 */ headers?: Record<string, string>; hasKeyword?: boolean | null }
export type Opening = { ok: 1 } | { ok: 0; failure: "status" | "keyword" } | { ok: null; reason: "site_blocks_probe" };

/**
 * 막힌 것과 고장 난 것을 가른다. 로그인 벽(401)이나 봇 차단(403, 429)은 손님에게는 열려 있을 수 있어 고장이라고 하지 않고,
 * 열린다고도 하지 않는다. "확인 불가"로 적고 까닭을 보여 준다. 다른 곳으로 넘기기만 한 응답도 같다. 넘어간 화면은 아무도 보지 못했다.
 */
export function openingOf({ status, headers = {}, hasKeyword = null }: Answer): Opening {
  const isRiddle = ["x-vercel-mitigated", "cf-mitigated", "x-amzn-waf-action"].some((name) => headers[name]);
  if ([401, 403, 407, 429, 301, 302, 303, 307, 308].includes(status) || isRiddle) return { ok: null, reason: "site_blocks_probe" };
  if (status < 200 || status >= 400) return { ok: 0, failure: "status" };
  return hasKeyword === false ? { ok: 0, failure: "keyword" } : { ok: 1 };
}
