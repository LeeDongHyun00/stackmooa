// 데모에서 접거나 "의도했어요"라고 답했을 때의 화면을 미리 계산한다. 앱은 누른 것에 맞는 화면을 고르기만 한다.
// "아니요"와 "잘 모르겠어요"는 그 대상의 답만 바꾸고 화면은 그대로라 적지 않는다(selftest.ts가 본다).

import type { DemoTouched } from "../../../docs/stage1/contracts/demo.ts";
import type { Answer, Finding } from "../../../docs/stage1/contracts/screen.ts";
import { objectsDef, type Answers } from "./conditions.ts";
import { fold, tick, visibleFindings } from "./engine.ts";
import { advanceTo, engineOf, momentsOf, shownAt, type GivenStep, type Moment, type Shown } from "./replay.ts";
import type { Design } from "./load.ts";

/** 한 단계에서 누를 수 있는 것은 이만큼까지다. 넘으면 조합이 너무 많아진다. */
const MOST_UNITS = 3;

/** 따로 누를 수 있는 가장 작은 단위. 접을 수 있는 문제 하나, 하나씩 묻는 대상 하나, 묶어서 묻는 대상 전체 */
export interface Pressed { folded: string[]; intended: string[] }

function canFold(moment: Moment, { id }: Finding): boolean {
  try {
    fold(moment.state, id, true, moment.now);
    return true;
  } catch {
    return false; // 접을 수 있는지는 엔진이 정한다. 접을 수 없으면 오류를 낸다.
  }
}

export function unitsOf(moment: Moment): Pressed[] {
  const units = visibleFindings(engineOf(moment), moment.state).filter((finding) => finding.status === "open").flatMap((finding): Pressed[] => {
    if (!finding.question) return canFold(moment, finding) ? [{ folded: [finding.id], intended: [] }] : [];
    const keys = finding.question.subjects.map((subject) => subject.key);
    return (finding.question.mode === "group" ? [keys] : keys.map((key) => [key])).map((intended) => ({ folded: [], intended }));
  });
  if (units.length > MOST_UNITS) throw new Error(`한 단계에서 누를 수 있는 것이 ${units.length}개다. ${MOST_UNITS}개까지만 둔다`);
  return units;
}

const merge = (all: Pressed[]): Pressed => ({ folded: all.flatMap((one) => one.folded).sort(), intended: all.flatMap((one) => one.intended).sort() });

/** 빈 것을 뺀 모든 조합. 화면이 같아도 줄이지 않는다. 앱이 "없는 조합"을 만나지 않게 한다. */
export function combinationsOf(units: Pressed[]): Pressed[] {
  return Array.from({ length: 2 ** units.length - 1 }, (_, i) => merge(units.filter((_unit, bit) => (i + 1) & (1 << bit))));
}

/** 답은 "목록 이름|대상 키"로 기억하고, 답할 때의 등급을 함께 적는다. */
function answersFor({ design, world, state, now }: Moment, keys: string[], answer: Answer): Answers {
  const at = new Date(now * 1000).toISOString().replace(".000Z", "Z");
  const asked = Object.values(state).flatMap(({ finding }) => (finding?.question ? [finding] : []));
  return Object.fromEntries(keys.map((key) => {
    const finding = asked.find((one) => one.question!.subjects.some((subject) => subject.key === key));
    const set = finding && objectsDef(design.rules.find((rule) => rule.id === finding.ruleId)!)?.objects;
    const item = world.objects.filter((one) => one.set === set).flatMap((one) => one.objects).findLast((one) => one.key === key);
    if (!set || !item) throw new Error(`묻지 않은 대상에 답했다: ${key}`);
    return [`${set}|${key}`, { answer, level: item.level, at }];
  }));
}

/** 누르고 같은 시각으로 한 번 더 돌린다. */
export function press(moment: Moment, { folded, intended }: Pressed, answer: Answer = "intended"): Moment {
  const { now } = moment;
  const after = {
    ...moment, answers: { ...moment.answers, ...answersFor(moment, intended, answer) },
    state: folded.reduce((state, id) => fold(state, id, true, now), moment.state),
  };
  return { ...after, state: tick(engineOf(after), after.state, now) };
}

export function touchedOf(moment: Moment): DemoTouched[] {
  return combinationsOf(unitsOf(moment)).map((pressed) => ({ ...pressed, ...shownAt(press(moment, pressed)) }));
}

const TIMES = ["answeredAt", "foldedAt", "updatedAt", "resolvedAt"];
const withoutTimes = (shown: Shown): string => JSON.stringify(shown, (name, value: unknown) => (TIMES.includes(name) && value !== null ? "때" : value));

/** 앞 단계에서 누르고 이어 온 화면과 지금 누른 화면이 시각 말고도 다르면 알려 준다. 다르면 파일에 적은 답 하나로는 모자란다. */
export function carriedDifferences(steps: GivenStep[], design: Design): string[] {
  const moments = momentsOf(steps, design);
  return moments.flatMap((start, i) => combinationsOf(unitsOf(start)).flatMap((pressed) => {
    let carried = press(start, pressed);
    return steps.slice(i + 1).flatMap((step, ahead) => {
      carried = advanceTo(carried, step);
      const here = moments[i + 1 + ahead]!;
      const left = merge(unitsOf(here).filter((unit) => [...unit.folded, ...unit.intended].every((one) => [...pressed.folded, ...pressed.intended].includes(one))));
      const isSame = withoutTimes(shownAt(carried)) === withoutTimes(shownAt(press(here, left)));
      return isSame ? [] : [`단계 ${i + 1}에서 누른 화면이 단계 ${i + 2 + ahead}에서 누른 화면과 다르다: ${[...pressed.folded, ...pressed.intended].join(", ")}`];
    });
  }));
}
