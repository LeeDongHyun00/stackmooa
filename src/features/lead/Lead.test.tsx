import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { DEMO_SERVICE_ID } from "../../../docs/stage1/contracts/demo.ts";
import type { Finding, HomeSnapshot, TargetState } from "../../../docs/stage1/contracts/screen.ts";
import { SpeechContext, speechFor, withNames } from "../../i18n/texts.ts";
import { DEMOS, homeOf, stepOf } from "../../test/home.ts";
import { answer, later, refusal } from "../../test/rust.ts";
import { FoldedCard } from "./FindingCard.tsx";
import { Lead } from "./Lead.tsx";

const OPEN_TABLE = homeOf(stepOf("open-table", 2));
const REGRESSION = homeOf(stepOf("deploy-regression", 3));
const TWO = homeOf(stepOf("duplicate-requests", 3));
const PAUSE = homeOf(stepOf("pause-risk", 1));
const CALM = homeOf(stepOf("normal", 0));
const steps = DEMOS.flatMap((demo) => demo.steps.map((step, index) => ({ name: `${demo.id} ${index + 1}`, snapshot: homeOf(step) })));

const page = (snapshot: HomeSnapshot, onPick: (target: string) => void = () => undefined, locale: "ko" | "en" = "ko") => (
  <SpeechContext value={withNames(speechFor(locale), [...snapshot.groups, ...snapshot.nodes])}>
    <main tabIndex={-1}><Lead serviceId={DEMO_SERVICE_ID} snapshot={snapshot} onPick={onPick} /></main>
  </SpeechContext>
);
const refTo = ({ id, startedAt }: Finding) => ({ serviceId: DEMO_SERVICE_ID, findingId: id, openedAt: startedAt });
const withFinding = (snapshot: HomeSnapshot, index: number, change: Partial<Finding>): HomeSnapshot =>
  ({ ...snapshot, findings: snapshot.findings.map((one, i) => (i === index ? { ...one, ...change } : one)) });
const saying = (key: string, tone: HomeSnapshot["headline"]["tone"] = "unknown"): HomeSnapshot => ({ ...CALM, headline: { tone, message: { key }, detail: null, link: null } });
const markOf = (container: HTMLElement): string | null | undefined => container.querySelector(".lead-sentence svg")?.getAttribute("class");
const card = (name: RegExp): HTMLElement => screen.getByRole("article", { name });
const button = (name: string | RegExp): HTMLElement => screen.getByRole("button", { name });

beforeEach(() => { answer(); });

describe("한 문장", () => {
  test("괜찮다, 판단하지 못한다, 확인하지 못한다, 확인하는 중이다의 표시가 서로 다르다", () => {
    const marks = [saying("headline.calm", "calm"), saying("headline.undecided"), saying("headline.offline"), saying("headline.starting", "starting"), saying("headline.deployed", "change")]
      .map((snapshot) => markOf(render(page(snapshot)).container));
    expect(new Set(marks).size).toBe(5);
    expect(marks.every(Boolean)).toBe(true);
  });

  test.each([["headline.site_only", "undecided"], ["headline.unknown", "unknown"], ["headline.unconfirmed", "unknown"], ["headline.처음_보는_말", "unknown"]])("%s의 표시는 %s다", (key, mark) => {
    expect(markOf(render(page(saying(key))).container)).toContain(mark);
  });

  test("정상 표시는 괜찮다고 말할 때에만 붙는다", () => {
    for (const { snapshot } of steps) {
      const { container, unmount } = render(page(snapshot));
      expect(container.querySelector(".lead-sentence .mark-ok") !== null).toBe(snapshot.headline.tone === "calm");
      unmount();
    }
  });

  test.each(["headline.off_gap", "headline.off_gap_found"])("일부를 확인하지 못했다는 %s 옆에는 정상 표시가 없다", (key) => {
    const params = { duration: { type: "duration" as const, value: 3600 }, count: { type: "count" as const, value: 1 } };
    const { container } = render(page({ ...CALM, headline: { ...CALM.headline, detail: { key, params } } }));
    expect(container.querySelector(".lead-sentence")?.textContent).toContain("1시간");
    expect(markOf(container)).toBeUndefined();
  });

  test("챙길 일이 남았거나 접어 두었으면 챙길 일이 없다고 하지 않는다", () => {
    const { rerender } = render(page(CALM));
    expect(screen.getByText(/챙길 일이 없어요/)).toBeTruthy();
    rerender(page({ ...PAUSE, headline: CALM.headline, findings: PAUSE.findings.map((one) => ({ ...one, foldedAt: PAUSE.asOf })) }));
    expect(screen.queryByText(/챙길 일이 없어요/)).toBeNull();
  });

  test("문장이 바뀔 때만 화면 읽기 프로그램에 알린다", () => {
    const { rerender } = render(page(CALM));
    const status = screen.getByRole("status");
    expect(status.textContent).toBe("");
    rerender(page({ ...CALM, asOf: "2026-12-15T06:01:00Z" }));
    expect(status.textContent).toBe("");
    rerender(page(REGRESSION));
    expect(status.textContent).toBe("방금 배포한 뒤부터 에러가 늘었어요");
    const said = status.firstChild;
    rerender(page({ ...REGRESSION, asOf: "2026-12-15T06:59:00Z" }));
    expect(status.firstChild).toBe(said);
    expect(status.textContent).toBe("방금 배포한 뒤부터 에러가 늘었어요");
  });

  test.each([
    ["headline.site_only", "headline.few_requests_rest", "unknown", "사이트는 잘 열려요. 요청이 적어서 나머지도 괜찮은지는 아직 몰라요"],
    ["headline.calm", "headline.off_gap", "calm", "지금은 괜찮아요. 앱이 꺼져 있던 1시간 가운데 일부는 확인하지 못했어요"],
  ] as const)("%s에 붙은 %s까지 함께 알린다", (key, detail, tone, text) => {
    const { rerender } = render(page(REGRESSION));
    const params = { duration: { type: "duration" as const, value: 3600 } };
    rerender(page({ ...CALM, headline: { tone, message: { key }, detail: { key: detail, params }, link: null } }));
    expect(screen.getByRole("status").textContent).toBe(text);
  });

  describe("알릴 만큼 뜻이 바뀌었는가", () => {
    const surge = (times: number, change: Partial<HomeSnapshot["headline"]> = {}, target = "functions@r1"): HomeSnapshot => ({
      ...CALM,
      headline: {
        tone: "warning", link: null, detail: { key: "headline.more", params: { count: { type: "count", value: Math.round(times) } } },
        message: { key: "rule.sb-4.traffic-up.title", params: { node: { type: "node", value: target }, times: { type: "times", value: times } } }, ...change,
      },
    });
    const said = (): string | null => screen.getByRole("status").textContent;

    test("숫자만 바뀐 것은 알리지 않고, 옛 숫자를 남기지도 않는다", () => {
      const { rerender } = render(page(CALM));
      rerender(page(surge(2.5)));
      expect(said()).toContain("2.5배");
      rerender(page(surge(7.6)));
      expect(said()).toBe("");
    });

    test.each([
      ["곳", surge(2.5, {}, "data_api@r2")],
      ["덧붙임", surge(2.5, { detail: { key: "headline.off_gap", params: { duration: { type: "duration", value: 3600 } } } })],
      ["덧붙임이 사라진 것", surge(2.5, { detail: null })],
      ["위험도", surge(2.5, { tone: "critical" })],
    ])("%s이 바뀌면 한 번 알린다", (_, next) => {
      const { rerender } = render(page(CALM));
      rerender(page(surge(2.5)));
      const before = screen.getByRole("status").firstChild;
      rerender(page(next));
      const after = screen.getByRole("status").firstChild;
      expect(said()).toContain("2.5배");
      expect(after).not.toBe(before);
      rerender(page({ ...next, asOf: "2026-12-15T06:59:00Z" }));
      expect(screen.getByRole("status").firstChild).toBe(after);
    });

    test("덧붙임에만 적힌 곳이 바뀌어도 알린다", () => {
      const unread = (target: string): HomeSnapshot =>
        ({ ...CALM, headline: { tone: "unknown", link: null, message: { key: "headline.unknown" }, detail: { key: "headline.unknown_where", params: { node: { type: "node", value: target } } } } });
      const { rerender } = render(page(CALM));
      rerender(page(unread("functions@r1")));
      expect(said()).toContain("서버 함수의 값을 읽지 못했어요");
      rerender(page(unread("data_api@r2")));
      expect(said()).toContain("Data API의 값을 읽지 못했어요");
    });

    test("언어를 바꾼 것은 알리지 않고, 다른 언어의 글을 남기지도 않는다", () => {
      const { rerender } = render(page(CALM));
      rerender(page(CALM, undefined, "en"));
      expect(said()).toBe("");
      rerender(page(REGRESSION, undefined, "en"));
      expect(said()).not.toBe("");
      rerender(page(REGRESSION));
      expect(said()).toBe("");
    });
  });
});

describe("문제 카드", () => {
  test.each(steps)("$name: 가장 급한 카드가 문장을 겸하고, 큰 제목은 하나다", ({ snapshot }) => {
    const { container } = render(page(snapshot));
    expect(screen.getAllByRole("heading", { level: 1 })).toHaveLength(1);
    const isInCard = snapshot.headline.link?.kind === "finding";
    expect(container.querySelector("article h1") !== null).toBe(isInCard);
  });

  test("위험도를 배경, 표시, 글로 함께 말한다", () => {
    render(page(TWO));
    const warning = card(/같은 요청이 두 번/);
    expect(warning.dataset["tone"]).toBe("warning");
    expect(warning.querySelector(".mark-warning")).toBeTruthy();
    expect(within(warning).getByText("주의")).toBeTruthy();
    expect(within(warning).getByText("의심")).toBeTruthy();
  });

  test.each(steps)("$name: 구간이 있는 숫자에는 모두 몇 분 동안의 값인지 보인다", async ({ snapshot }) => {
    const { container } = render(page(snapshot));
    for (const finding of snapshot.findings.filter((one) => one.status === "open" && !one.question)) {
      const opener = [...container.querySelectorAll<HTMLElement>("button[aria-expanded=false]")].find((one) => one.closest<HTMLElement>("[data-finding]")?.dataset["finding"]?.startsWith(finding.id));
      if (opener) await userEvent.click(opener);
      const shown = [...container.querySelectorAll<HTMLElement>("article [data-window]")].map((one) => Number(one.dataset["window"]));
      const wanted = finding.evidence.flatMap((one) => [one.windowSec, one.compare?.windowSec]).filter((one) => typeof one === "number");
      for (const windowSec of wanted) expect(shown).toContain(windowSec);
    }
  });

  test("비교할 값이 있으면 두 값과 구간을 나란히 보인다", () => {
    render(page(REGRESSION));
    const { show } = speechFor("ko");
    const { value, windowSec, compare } = REGRESSION.findings[0]!.evidence[0]!;
    const over = (seconds: number | null): string => `${show({ type: "duration", value: seconds! })} 동안`;
    const proof = screen.getByRole("group", { name: "이렇게 판단했어요" });
    expect(proof.textContent).toContain(`배포 전${show(compare!.value)}${over(compare!.windowSec)}`);
    expect(proof.textContent).toContain(`지금${show(value)}${over(windowSec)}`);
    expect(proof.querySelectorAll(".lead-track")).toHaveLength(2);
  });

  test("구간이 다른 건수는 막대로 견주지 않는다", () => {
    const [top, ...rest] = homeOf(stepOf("traffic-surge", 2)).findings[0]!.evidence;
    const evidence = [{ ...top!, compare: { ...top!.compare!, windowSec: 3600 } }, ...rest];
    const { container } = render(page(withFinding(homeOf(stepOf("traffic-surge", 2)), 0, { evidence })));
    expect(container.querySelector(".lead-track")).toBeNull();
    expect(screen.getByText("1시간 동안")).toBeTruthy();
  });

  test("다시 확인하지 못한 문제에는 지금이라고 하지 않는다", () => {
    const old = withFinding(REGRESSION, 0, { unconfirmedSince: REGRESSION.asOf });
    render(page({ ...old, headline: { tone: "unknown", message: { key: "headline.unconfirmed" }, detail: old.findings[0]!.title, link: REGRESSION.headline.link } }));
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("전에 있던 문제가 남아 있는지 확인하고 있어요");
    const shown = card(/방금 배포한 뒤부터/);
    expect(within(shown).getByText("아직 이런지 다시 확인하고 있어요")).toBeTruthy();
    expect(shown.dataset["tone"]).toBe("unknown");
    expect(shown.textContent).not.toContain("지금");
    expect(shown.textContent).toContain("마지막으로 봤을 때");
  });

  test("하루가 넘은 문제는 시각이 아니라 지난 시간을 적는다", () => {
    const { rerender } = render(page(REGRESSION));
    expect(card(/방금 배포한/).querySelector("time")?.textContent).toMatch(/^(오전|오후) .*부터$/);
    rerender(page(withFinding({ ...REGRESSION, headline: { ...REGRESSION.headline, link: { kind: "finding", id: REGRESSION.findings[0]!.id, openedAt: "2026-12-12T06:00:00Z" } } }, 0, { startedAt: "2026-12-12T06:00:00Z" })));
    expect(card(/방금 배포한/).querySelector("time")?.textContent).toMatch(/^3일.*전부터$/);
  });

  test("정상을 확인하고 끝난 문제에만 정상 표시가 붙는다", () => {
    const ended = homeOf(stepOf("deploy-regression", 4));
    const { container, rerender } = render(page(ended));
    expect(container.querySelector(".lead-resolved .mark-ok")).toBeTruthy();
    rerender(page(withFinding(ended, 0, { recovery: null })));
    expect(container.querySelector(".lead-resolved .mark-ok")).toBeNull();
    expect(container.querySelector(".lead-resolved")?.textContent).toContain("알림을 닫았어요");
  });

  test("모르는 문장의 문제가 끝나도 화면이 멈추지 않는다", () => {
    const ended = withFinding(homeOf(stepOf("deploy-regression", 4)), 0, { recovery: null, title: { key: "rule.나중에_생긴_말" } });
    render(page(ended));
    expect(screen.getByText(/rule\.나중에_생긴_말/)).toBeTruthy();
  });

  test("해결 방법, 확인했어요 단추, 가린다는 말을 넣지 않는다", () => {
    for (const { snapshot } of steps) {
      const { container, unmount } = render(page(snapshot));
      expect(container.textContent).not.toMatch(/확인했어요|가려요/);
      unmount();
    }
  });
});

describe("펼치고 줄이기", () => {
  test("다른 카드를 펼치면 급한 카드는 맨 위에 접혀 남고, 초점은 펼친 카드로 간다", async () => {
    const { container } = render(page(TWO));
    await userEvent.click(button(/시간 안에 끝나지|시간 초과|제때/));
    expect(document.activeElement?.tagName).toBe("ARTICLE");
    expect(screen.getAllByRole("article")).toHaveLength(1);
    expect(container.querySelector("[data-finding]")?.querySelector("h1")).toBeTruthy();
    await userEvent.click(button("카드 줄이기"));
    expect(card(/같은 요청이 두 번/)).toBeTruthy();
  });

  test("새 화면이 와도 펼친 카드와 초점이 그대로다", async () => {
    const { rerender } = render(page(TWO));
    await userEvent.click(button(/시간 안에 끝나지|시간 초과|제때/));
    const copy = button("AI용으로 복사");
    copy.focus();
    rerender(page({ ...TWO, asOf: "2026-12-16T10:15:00Z", findings: TWO.findings.map((one) => ({ ...one })) }));
    expect(document.activeElement).toBe(copy);
  });

  test("쓰고 있던 급한 카드는 더 급한 문제가 와도 접히지 않는다", async () => {
    const { rerender } = render(page(homeOf(stepOf("duplicate-requests", 2))));
    const ask = button("AI에게 물어보기");
    act(() => ask.focus());
    rerender(page(TWO));
    expect(document.activeElement).toBe(ask);
    expect(screen.getByRole("heading", { level: 1 }).textContent).toContain("같은 요청이 두 번");
  });

  test("AI 창을 띄워 둔 카드는 그대로 두지만, 다 쓴 뒤에는 새로 급한 문제를 가리지 않는다", async () => {
    answer({ ai_preview: () => ({ previewId: "p", text: "글", masked: [] }) });
    const before = homeOf(stepOf("duplicate-requests", 2));
    const { rerender } = render(page(before));
    await userEvent.click(button("AI용으로 복사"));
    rerender(page(TWO));
    expect(card(/제때|시간 안에/)).toBeTruthy();
    await userEvent.click(button("닫기"));
    act(() => (document.activeElement as HTMLElement).blur());
    rerender(page(before));
    rerender(page(TWO));
    expect(card(/같은 요청이 두 번/)).toBeTruthy();
  });

  test("모두 접어 두었어도 새로 급한 문제가 오면 펼친다", async () => {
    const asking = withFinding(REGRESSION, 0, { unconfirmedSince: REGRESSION.asOf });
    const { rerender } = render(page({ ...asking, headline: { ...REGRESSION.headline, tone: "unknown", message: { key: "headline.unconfirmed" } } }));
    await userEvent.click(button("카드 줄이기"));
    expect(screen.queryByRole("article")).toBeNull();
    expect(button(/아직 이런지 다시 확인하고 있어요/)).toBeTruthy();
    rerender(page(TWO));
    expect(card(/같은 요청이 두 번/)).toBeTruthy();
  });

  test("쓰던 카드가 사라지면 초점은 남은 자리로 가고, 같은 문제가 돌아와도 저절로 펼치지 않는다", () => {
    const calm = { ...CALM, findings: [] };
    const { rerender } = render(page(PAUSE));
    act(() => screen.getAllByRole("button", { expanded: false })[0]!.click());
    expect(document.activeElement?.tagName).toBe("ARTICLE");
    rerender(page(calm));
    expect(document.activeElement).toBe(screen.getByRole("main"));
    rerender(page(PAUSE));
    expect(screen.queryByRole("article")).toBeNull();
  });

  test("같은 이름의 문제가 다시 열려도 끝난 것과 헷갈리지 않는다", () => {
    const open = REGRESSION.findings[0]!;
    const ended = { ...open, status: "resolved" as const, startedAt: "2026-12-14T06:00:00Z", resolvedAt: "2026-12-14T07:00:00Z" };
    render(page({ ...REGRESSION, findings: [ended, open] }));
    expect(screen.getAllByRole("article").filter((one) => one.querySelector("h1"))).toHaveLength(1);
  });
});

describe("의도한 건가요?", () => {
  const [each, group] = OPEN_TABLE.findings as [Finding, Finding];

  test("위험한 것은 대상마다 하나씩 답하고, 화면은 다음 화면이 올 때까지 스스로 바꾸지 않는다", async () => {
    const reply = later<Finding>();
    const asked = answer({ intent_answer: () => reply.promise });
    const { rerender } = render(page(OPEN_TABLE));
    const [first] = each.question!.subjects;
    const mine = screen.getByRole("group", { name: new RegExp(first!.label) });
    const yes = within(mine).getByRole("button", { name: "네, 공개해도 돼요" });
    await userEvent.click(yes);
    await userEvent.click(yes);
    expect(asked).toEqual([{ name: "intent_answer", args: { ...refTo(each), subjectKeys: [first!.key], answer: "intended" } }]);
    expect(yes.getAttribute("aria-pressed")).toBe("false");
    await act(async () => reply.resolve(each));
    expect(screen.getByRole("heading", { level: 1 }).textContent).toContain("2개");
    const subjects = each.question!.subjects.map((one, i) => (i ? one : { ...one, answer: "intended" as const, answeredAt: OPEN_TABLE.asOf }));
    rerender(page(withFinding(OPEN_TABLE, 0, { question: { ...each.question!, subjects } })));
    expect(document.activeElement).toBe(card(/누구나/));
    await userEvent.click(button(new RegExp(`${first!.label}.*되돌리기|되돌리기.*${first!.label}`)));
    expect(asked.at(-1)).toEqual({ name: "intent_answer", args: { ...refTo(each), subjectKeys: [first!.key], answer: null } });
  });

  test("묶음은 남은 대상 전체에 한 번에 답하고, 같은 답을 다시 누르면 답을 거둔다", async () => {
    const asked = answer({ intent_answer: () => group });
    const subjects = group.question!.subjects.map((one, i) => ({ ...one, answer: i ? "unsure" as const : "intended" as const }));
    render(page(withFinding(OPEN_TABLE, 1, { question: { ...group.question!, subjects } })));
    await userEvent.click(screen.getByRole("button", { expanded: false }));
    const unsure = button("잘 모르겠어요");
    expect(unsure.getAttribute("aria-pressed")).toBe("true");
    await userEvent.click(unsure);
    expect(asked.at(-1)?.args).toEqual({ ...refTo(group), subjectKeys: subjects.slice(1).map((one) => one.key), answer: null });
    await userEvent.click(button("아니요"));
    expect(asked.at(-1)?.args).toMatchObject({ answer: "not_intended" });
    await userEvent.click(button("되돌리기"));
    expect(asked.at(-1)?.args).toEqual({ ...refTo(group), subjectKeys: [subjects[0]!.key], answer: null });
  });

  test("거절되면 까닭을 말하고 다시 누를 수 있다", async () => {
    answer({ intent_answer: () => { throw refusal("error.storage_full"); } });
    render(page(OPEN_TABLE));
    await userEvent.click(screen.getAllByRole("button", { name: "아니요" })[0]!);
    expect((await screen.findByRole("alert")).textContent).toContain("디스크가 가득 차서");
    expect(screen.getAllByRole("button", { name: "아니요" })[0]!.getAttribute("aria-disabled")).toBe("false");
  });

  test("모두 의도한 문제는 접어 둔 일에 남고 거기서 되돌린다", async () => {
    const asked = answer({ intent_answer: () => group });
    const subjects = group.question!.subjects.map((one) => ({ ...one, answer: "intended" as const }));
    render(page(withFinding(OPEN_TABLE, 1, { status: "accepted", resolvedAt: OPEN_TABLE.asOf, question: { ...group.question!, subjects } })));
    await userEvent.click(screen.getByText("접어 둔 일 1개"));
    await userEvent.click(button("되돌리기"));
    expect(asked.at(-1)?.args).toMatchObject({ findingId: group.id, subjectKeys: subjects.map((one) => one.key), answer: null });
  });
});

describe("미리 챙길 일이라는 말", () => {
  const kindOfFolded = (severity: "critical" | "warning" | "info") => {
    const { unmount } = render(<SpeechContext value={speechFor("ko")}><FoldedCard finding={{ ...PAUSE.findings[0]!, severity, nature: "preventive" }} isHeadline={false} onOpen={() => undefined} /></SpeechContext>);
    const { textContent } = button(/곧 프로젝트가 잠들/);
    unmount();
    return textContent;
  };

  test("위험이 아닐 때만 접힌 카드의 이름에 있다", () => {
    expect(kindOfFolded("critical")).toMatch(/^위험\. /);
    expect(kindOfFolded("warning")).toMatch(/^주의, 미리 챙길 일\. /);
    expect(kindOfFolded("info")).toMatch(/^정보, 미리 챙길 일\. /);
  });

  test.each([["critical", false], ["warning", true], ["info", true]] as const)("펼친 %s 카드의 윗줄에 있는지: %s", async (severity, isShown) => {
    const { container } = render(page(withFinding(PAUSE, 0, { severity, nature: "preventive" })));
    const title = screen.getAllByRole("button", { expanded: false }).find((one) => one.textContent!.includes("곧 프로젝트가 잠들"));
    if (title) await userEvent.click(title);
    const top = [...container.querySelectorAll("article")].find((one) => one.textContent!.includes("곧 프로젝트가 잠들"))!.querySelector(".lead-top")!;
    expect(top.textContent!.includes("미리 챙길 일")).toBe(isShown);
    // 앱이 처음 본 때를 문제가 시작한 때처럼 말하지 않는다.
    expect(top.querySelector("time")).toBeNull();
  });
});

describe("접어 두기", () => {
  test("미리 챙길 일만 접을 수 있다. 벌어진 일, 위험, 질문에는 단추가 없다", async () => {
    render(page(REGRESSION));
    expect(screen.queryByRole("button", { name: "접어 두기" })).toBeNull();
    render(page(OPEN_TABLE));
    for (const one of screen.getAllByRole("button", { expanded: false })) await userEvent.click(one);
    expect(screen.queryByRole("button", { name: "접어 두기" })).toBeNull();
  });

  test("접으면 명령을 부르고, 다음 화면에서 접어 둔 일로 옮긴다. 꺼내는 것도 같다", async () => {
    const target = PAUSE.findings[0]!;
    const asked = answer({ finding_fold: () => target });
    const { rerender } = render(page(PAUSE));
    await userEvent.click(screen.getAllByRole("button", { expanded: false })[0]!);
    await userEvent.click(button("접어 두기"));
    expect(asked.at(-1)).toEqual({ name: "finding_fold", args: { ...refTo(target), folded: true } });
    expect(card(/곧 프로젝트가 잠들/)).toBeTruthy();
    rerender(page(withFinding(PAUSE, 0, { foldedAt: PAUSE.asOf })));
    expect(screen.queryByRole("article")).toBeNull();
    const shelf = screen.getByText("접어 둔 일 1개");
    expect(document.activeElement).toBe(shelf);
    await userEvent.click(shelf);
    await userEvent.click(button("다시 꺼내기"));
    expect(asked.at(-1)).toEqual({ name: "finding_fold", args: { ...refTo(target), folded: false } });
  });
});

describe("접어 두기가 거절될 때", () => {
  beforeEach(() => { answer({ finding_fold: () => { throw refusal("error.storage_full"); } }); });

  test("접지 못하면 까닭을 말한다", async () => {
    render(page(PAUSE));
    await userEvent.click(screen.getAllByRole("button", { expanded: false })[0]!);
    await userEvent.click(button("접어 두기"));
    expect((await screen.findByRole("alert")).textContent).toContain("디스크가 가득 차서");
  });

  test("다시 꺼내지 못하면 까닭을 말한다", async () => {
    render(page(withFinding(PAUSE, 0, { foldedAt: PAUSE.asOf })));
    await userEvent.click(screen.getByText("접어 둔 일 1개"));
    await userEvent.click(button("다시 꺼내기"));
    expect((await screen.findByRole("alert")).textContent).toContain("디스크가 가득 차서");
  });
});

describe("공식 문서와 곳별 상태", () => {
  test("공식 문서는 명령으로 열고, 열지 못하면 말한다", async () => {
    const asked = answer({ link_open: () => { throw refusal("error.invalid_input"); } });
    const { container } = render(page(REGRESSION));
    await userEvent.click(button(/^공식 문서 열기/));
    expect(asked.at(-1)).toEqual({ name: "link_open", args: { url: REGRESSION.findings[0]!.docs[0]!.url } });
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(container.querySelector("a")).toBeNull();
  });

  test("펼친 카드가 없으면 곳별 상태를 보이고, 누르면 그 돌의 카드를 연다", async () => {
    const onPick = vi.fn();
    const { rerender } = render(page(CALM, onPick));
    const list = screen.getByRole("list", { name: "곳별 지금 상태" });
    await userEvent.click(within(list).getByRole("button", { name: /데이터베이스/ }));
    expect(onPick).toHaveBeenCalledWith(CALM.nodes.find((one) => one.kind === "supabase.database")!.id);
    rerender(page(REGRESSION, onPick));
    expect(screen.queryByRole("list", { name: "곳별 지금 상태" })).toBeNull();
  });

  test.each([
    [{ health: "ok", verdict: "clear" }, "정상", null],
    [{ health: "info", verdict: "clear", summary: { key: "summary.site_failing" } }, "정보", "mark-info"],
    [{ health: "unknown", verdict: "insufficient", reason: "low_traffic" }, "아직 판단하지 못함", "undecided"],
    [{ health: "unknown", verdict: "unavailable", reason: "timeout" }, "확인 불가", "mark-unknown"],
    [{ health: "info", verdict: "unavailable", reason: "timeout" }, "확인 불가", "mark-unknown"],
    [{ health: "ok", verdict: "insufficient", reason: "low_traffic" }, "아직 판단하지 못함", "undecided"],
    [{ health: "unknown", verdict: "unavailable", reason: "warming_up", summary: { key: "summary.warming_up" } }, "아직 판단하지 못함", "undecided"],
    [{ health: "ok", verdict: "clear", summary: { key: "summary.unavailable" } }, "확인 불가", "mark-unknown"],
    [{ health: "ok", verdict: "not_applicable", reason: "no_rule" }, speechFor("ko").t("reason.no_rule"), null],
  ] as [Partial<TargetState>, string, string | null][])("%o인 곳은 %s이라고 읽는다", (change, word, mark) => {
    const states = CALM.states.map((one) => (one.target.startsWith("database") ? { ...one, ...change } : one));
    const { container } = render(page({ ...CALM, states }));
    const row = [...container.querySelectorAll(".lead-parts li")].find((one) => one.textContent?.includes("데이터베이스"))!;
    expect(row.querySelector(".lead-hidden")?.textContent).toBe(`${word}. `);
    expect(row.querySelector("button")?.dataset.health).toBe(mark?.replace("mark-", "") ?? "ok");
    expect(row.querySelector(".mark")?.getAttribute("class") ?? null).toEqual(mark && expect.stringContaining(mark));
  });
});

test("영어로도 모든 단계가 열린다", async () => {
  for (const { snapshot } of steps) {
    const { container, unmount } = render(page(snapshot, undefined, "en"));
    expect(container.textContent).not.toMatch(/[가-힣]/);
    unmount();
  }
  await waitFor(() => undefined);
});
