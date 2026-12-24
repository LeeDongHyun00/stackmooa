// 요청 경로를 꼬리표로 쓸 모양으로 바꾼다(6-1). ID를 묶고, 경로 수가 상한을 넘으면 "그 밖"에 모은다.

/** 대상 하나가 갖는 경로의 상한. 넘으면 그 밖에 모은다. 가정 */
export const MAX_ROUTES = 50;
export const OTHER_ROUTE = "(other)";

/** 남겨도 되는 모양: 소문자 낱말(하이픈·밑줄로 셋까지 이은 것), 끝에 숫자 두 자리, v1, createOrder처럼 이은 이름 */
const WORDS = /^[a-z]{1,16}([-_][a-z]{1,16}){0,2}\d{0,2}$/;
const CAMEL = /^[a-z]{2,16}([A-Z][a-z]{1,15}){1,4}$/;
const MAX_NAME = 32;
/** 바로 뒤에 사람이나 비밀이 오는 자리. 낱말처럼 보여도 묶는다. */
const PRIVATE_AFTER = new Set(["users", "user", "u", "profile", "profiles", "members", "customers", "accounts", "reset", "reset-password", "verify", "confirm", "invite", "invites", "token", "tokens", "unsubscribe", "share"]);

const isName = (part: string): boolean => part.length <= MAX_NAME && (WORDS.test(part) || CAMEL.test(part));

/**
 * 쿼리와 조각은 버린다. 아는 모양의 이름만 남기고 나머지는 모두 [id]로 묶는다. 비밀의 모양을 하나씩 막는 것으로는 다 막을 수 없다.
 * 사람 이름이 소문자 낱말로 다른 자리에 오면(/blog/kim) 가릴 수 없다. 그래서 경로는 PC 밖으로 보내지 않는다(9-4).
 */
export function routeOf(path: string): string {
  const parts = path.split(/[?#]/)[0]!.replace(/\/{2,}/g, "/").replace(/(.)\/$/, "$1").split("/");
  return parts.map((part, i) => (part === "" || (isName(part) && !PRIVATE_AFTER.has(parts[i - 1] ?? "")) ? part : "[id]")).join("/") || "/";
}

/** 이미 쓰는 경로는 그대로 두고, 자리가 남았을 때만 새 경로를 받는다. 그래야 같은 경로가 날마다 다른 이름이 되지 않는다. */
export function routeLabel(path: string, known: ReadonlySet<string>, limit = MAX_ROUTES): string {
  const route = routeOf(path);
  return known.has(route) || known.size < limit ? route : OTHER_ROUTE;
}
