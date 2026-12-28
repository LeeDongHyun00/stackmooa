// The rows beside a headline that is about no problem: what could not be read, and what a calm day rests on.

import type { SignsOfLife } from "../../../docs/stage1/contracts/life.ts";
import type { HomeSnapshot, UnreadPlace } from "../../../docs/stage1/contracts/screen.ts";
import type { Speech } from "../../i18n/texts.ts";
import type { ProblemContent } from "../lead/answer.ts";
import { ago } from "../node/stamp.ts";
import { lifeRows } from "../pages/life.ts";
import type { Row } from "./Rows.tsx";

/** A time of the day alone would be misread after that long. */
const HALF_A_DAY_MS = 12 * 3_600_000;

/** Null where nobody can tell since when */
function sinceWords(since: string | null, asOf: string, { t, show }: Speech): string | null {
  if (since === null) return null;
  const duration = ago(Date.parse(since), asOf);
  if (duration && Date.parse(asOf) - Date.parse(since) > HALF_A_DAY_MS) return t("words.last_read", { duration });
  return t("words.unread_since", { when: { type: "text", value: show({ type: "time", value: since }) } });
}

/** Places that say the same share a row. Whether something is broken there is as unknown as that all is well. */
export function unreadRows({ glance: { unread }, asOf }: HomeSnapshot, speech: Speech): Row[] {
  if (unread.length === 0) return [];
  const { t, nameOf } = speech;
  const said = ({ reason, since }: UnreadPlace): string => [t(`reason.${reason}`), sinceWords(since, asOf, speech)].filter(Boolean).join(". ");
  const groups = Map.groupBy(unread, said);
  return [
    ...[...groups].map(([text, places]) => ({ name: t("words.unread"), text: `${places.map(({ place }) => nameOf(place)).join(", ")}. ${text}` })),
    { name: t("words.meaning"), text: t("words.maybe_broken") },
  ];
}

/** When each provider last answered */
export function answeredRow({ monitor: { providers }, asOf }: HomeSnapshot, { t }: Speech): Row[] {
  if (providers.length === 0) return [];
  const text = providers.map(({ provider, lastCheckedAt }) => {
    const duration = lastCheckedAt === null ? null : ago(Date.parse(lastCheckedAt), asOf);
    const when = lastCheckedAt === null ? t("words.never_whole") : duration ? t("life.ago", { duration }) : t("words.just_now");
    return `${t(`node.group.${provider}`)} ${when}`;
  });
  return [{ name: t("words.last_answer"), text: text.join(" · ") }];
}

/** What a calm day rests on: what people did, and the last deployment. Nothing is said about what came after it. */
export function calmRows({ timeline, asOf }: HomeSnapshot, life: SignsOfLife | null, speech: Speech): Row[] {
  const { t, show } = speech;
  const deploys = timeline.filter((one) => one.kind === "deployment.live").map((one) => one.at);
  const last = deploys.toSorted((one, other) => Date.parse(other) - Date.parse(one))[0];
  return [
    ...(life ? lifeRows(life, asOf, speech) : []),
    ...(last ? [{ name: t("words.deploy"), text: t("words.deployed", { when: { type: "text", value: show({ type: "time", value: last }) } }) }] : []),
  ];
}

/** A further problem in a row. When a token ends, the watching ends: that belongs to it. */
export const furtherRow = ({ word, title, harm, finding }: ProblemContent): Row => ({ name: word, text: finding.ruleId === "a-6.token-expiring" ? `${title}. ${harm}` : title });
