// The rows beside a headline that is about no problem: what could not be read, and what a calm day rests on.

import type { SignsOfLife } from "../../../docs/stage1/contracts/life.ts";
import type { HomeSnapshot, UnreadPlace } from "../../../docs/stage1/contracts/screen.ts";
import type { Speech } from "../../i18n/texts.ts";
import type { ProblemContent } from "../lead/answer.ts";
import { ago } from "../node/stamp.ts";
import { whenWords } from "./day.ts";
import { lifeRows } from "../pages/life.ts";
import type { Row } from "./Rows.tsx";

/** Places that say the same share a row. Whether something is broken there is as unknown as that all is well. */
export function unreadRows({ glance: { unread }, asOf }: HomeSnapshot, speech: Speech): Row[] {
  if (unread.length === 0) return [];
  const { t, nameOf } = speech;
  const said = ({ reason, since }: UnreadPlace): string => {
    // Nobody can always tell since when.
    const when = since && t("words.unread_since", { when: { type: "text", value: whenWords(since, asOf, speech) } });
    return [t(`reason.${reason}`), when].filter(Boolean).join(". ");
  };
  const groups = [...new Set(unread.map(said))];
  return [
    ...groups.map((text) => ({ name: t("words.unread"), text: `${unread.filter((one) => said(one) === text).map(({ place }) => nameOf(place)).join(", ")}. ${text}` })),
    { name: t("words.meaning"), text: t("words.maybe_broken") },
  ];
}

/** Since when everything that is read from a provider is known. One silent item is enough to make it old. */
export function readRow({ monitor: { providers }, asOf }: HomeSnapshot, { t }: Speech): Row[] {
  if (providers.length === 0) return [];
  const text = providers.map(({ provider, lastCheckedAt }) => {
    const duration = lastCheckedAt === null ? null : ago(Date.parse(lastCheckedAt), asOf);
    const when = lastCheckedAt === null ? t("words.never_whole") : duration ? t("life.ago", { duration }) : t("words.just_now");
    return `${t(`node.group.${provider}`)} ${when}`;
  });
  return [{ name: t("words.last_whole"), text: text.join(" · ") }];
}

/** What a calm day rests on: what people did, and the last deployment, which may also be an earlier one again. Nothing is said about what came after it. */
export function calmRows({ timeline, asOf, monitor: { learningDaysLeft } }: HomeSnapshot, life: SignsOfLife | null, speech: Speech): Row[] {
  const { t, say } = speech;
  const [last] = timeline.filter((one) => one.kind === "deployment.live").toSorted((one, other) => Date.parse(other.at) - Date.parse(one.at));
  return [
    ...(life ? lifeRows(life, asOf, speech) : []),
    ...(last ? [{ name: t("words.deploy"), text: `${whenWords(last.at, asOf, speech)} · ${say(last.message)}` }] : []),
    ...(learningDaysLeft ? [{ name: t("words.usual"), text: t("words.learning", { days: { type: "days", value: learningDaysLeft } }) }] : []),
  ];
}

/** A further problem in a row. When a token ends, the watching ends: that belongs to it. */
export const furtherRow = ({ word, title, harm, finding }: ProblemContent): Row => ({ name: word, text: finding.ruleId === "a-6.token-expiring" ? `${title}. ${harm}` : title });
