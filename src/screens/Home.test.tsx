import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, test } from "vitest";
import { DEMO_SERVICE_ID } from "../../docs/stage1/contracts/demo.ts";
import type { Commands, Locale } from "../../docs/stage1/contracts/ipc.ts";
import type { Finding, HomeSnapshot, MonitorStatus } from "../../docs/stage1/contracts/screen.ts";
import { SpeechContext, speechFor, withNames } from "../i18n/texts.ts";
import { placeState } from "../features/state/placeState.ts";
import { detailOf, homeOf, TESTED, stepOf } from "../test/home.ts";
import { answer, later, refusal } from "../test/rust.ts";
import { Home } from "./Home.tsx";

const page = (snapshot: HomeSnapshot, locale: Locale = "ko") => <SpeechContext value={speechFor(locale)}><Home serviceId={DEMO_SERVICE_ID} snapshot={snapshot} /></SpeechContext>;
const at = (id: string, step: number): HomeSnapshot => homeOf(stepOf(id, step));
const calm = at("normal", 0);
const details = (id: string, step: number) => ({ target_detail: ({ target }: Commands["target_detail"]["args"]) => { const found = detailOf(stepOf(id, step), target); if (!found) throw refusal("error.not_found"); return found; } });
const press = async (name: RegExp | string): Promise<void> => userEvent.click(screen.getByRole("button", { name }));
const sheet = (): HTMLElement => screen.getByRole("complementary");
const isShut = (): boolean => screen.queryByRole("complementary") === null;
const title = (): string => screen.getByRole("heading", { level: 1 }).textContent!;
const spoken = (): string => document.querySelector("main > [aria-live='polite'].for-ears")!.textContent!;

beforeEach(() => { sessionStorage.clear(); answer(details("normal", 0)); });

describe("every scene", () => {
  const steps = TESTED.flatMap((scene) => scene.steps.map((step, i) => ({ name: `${scene.id} ${i + 1}`, step })));

  test.each(steps)("$name is shown in both languages, with every place and road, and no id of the inside", ({ step }) => {
    const snapshot = homeOf(step);
    const { rerender } = render(page(snapshot));
    for (const locale of ["ko", "en"] as const) {
      rerender(page(snapshot, locale));
      const { nameOf, say } = withNames(speechFor(locale), [...snapshot.groups, ...snapshot.nodes]);
      expect(title()).toBe(say(snapshot.headline.message));
      expect(document.body.textContent).not.toMatch(/@r\d|\{\w+\}/);
      const shown = [...document.querySelectorAll<HTMLElement>(".flow-place")];
      const there = snapshot.nodes.filter((one) => one.presence !== "absent");
      expect(shown.map((one) => one.dataset["focus"]).toSorted()).toEqual(there.map((one) => `place ${one.id}`).toSorted());
      for (const { id, kind, presence } of there) {
        const place = shown.find((one) => one.dataset["focus"] === `place ${id}`)!;
        const { mark } = placeState(kind, snapshot.states.find((one) => one.target === id));
        expect(place.getAttribute("aria-label")).toContain(nameOf(id));
        expect([id, place.querySelector("[data-mark='ok']") !== null]).toEqual([id, mark === "ok"]);
        expect([id, place.dataset["unsure"]]).toEqual([id, String(presence === "unknown")]);
      }
    }
  });

  test.each(steps)("$name counts every event that has no room, and calls only judged places fine", ({ step }) => {
    const snapshot = homeOf(step);
    render(page(snapshot));
    expect(document.querySelectorAll(".event")).toHaveLength(Math.min(10, snapshot.timeline.length));
    const { fine, watched } = snapshot.glance;
    for (const id of fine) expect(snapshot.states.find((one) => one.target === id)).toMatchObject({ verdict: "clear" });
    expect(document.body.textContent!.includes(`살펴보는 ${watched}곳 모두`)).toBe(snapshot.headline.tone === "calm" && watched > 0 && fine.length === watched);
  });

  test.each(steps)("$name gives every number of a road, in an opened place, the period it was counted over", ({ step }) => {
    const snapshot = homeOf(step);
    const { show, t } = speechFor("ko");
    const over = (sec: number): string => t("home.value_over", { value: { type: "text", value: "" }, duration: { type: "duration", value: sec } }).trim();
    render(page(snapshot));
    const lines = new Set<string>();
    for (const { id } of snapshot.nodes.filter((one) => one.presence !== "absent")) {
      fireEvent.click(document.querySelector(`[data-focus="place ${id}"]`)!);
      const period = [...sheet().querySelectorAll("h3")].find((one) => one.textContent!.startsWith(t("home.requests_in")))?.textContent;
      for (const line of sheet().querySelectorAll<HTMLElement>(".road-line")) {
        const flow = snapshot.flows.find((one) => one.edge === line.dataset["road"]);
        const isIn = snapshot.edges.find((one) => one.id === line.dataset["road"])!.to === id;
        if (isIn && flow) expect(period).toContain(show({ type: "duration", value: flow.windowSec }));
        // Nothing can be read any more: the old number is not said at all.
        const problem = flow && (flow.failing || flow.slow) && line.querySelector("b")!.textContent !== t("home.road_unknown") ? flow.problem : null;
        if (!problem) { expect(line.textContent).not.toContain("동안)"); continue; }
        lines.add(line.dataset["road"]!);
        expect([line.dataset["road"], line.textContent]).toEqual([line.dataset["road"], expect.stringContaining(show(problem.value))]);
        if (problem.windowSec !== null) expect(line.textContent).toContain(over(problem.windowSec));
      }
    }
    const isUnread = snapshot.states.every((one) => placeState(snapshot.nodes.find((node) => node.id === one.target)?.kind ?? "client", one).mark === "unknown");
    if (!isUnread) for (const { edge, problem, failing, slow } of snapshot.flows) if (problem && (failing || slow)) expect(lines).toContain(edge);
  });
});

describe("the frame", () => {
  test("demo data is called that, and a real service is not", () => {
    const { rerender } = render(page(calm));
    expect(screen.getByText("데모 데이터")).toBeTruthy();
    rerender(page({ ...calm, mode: "live" }));
    expect(screen.queryByText("데모 데이터")).toBeNull();
  });

  test("the background says how grave it is", () => {
    const tones = [["normal", 0, "calm"], ["deploy-regression", 1, "change"], ["deploy-regression", 3, "critical"], ["traffic-surge", 2, "warning"], ["pause-risk", 1, "unknown"], ["lost-connection", 2, "blind"]] as const;
    for (const [id, step, tone] of tones) {
      const { container, unmount } = render(page(at(id, step)));
      expect([id, container.querySelector<HTMLElement>(".band")!.dataset["tone"]]).toEqual([id, tone]);
      unmount();
    }
  });

  test("what the app says about itself stands in the main part", () => {
    render(<Home serviceId={DEMO_SERVICE_ID} snapshot={calm} notices={<p>still open</p>} />);
    expect(within(screen.getByRole("main")).getByText("still open")).toBeTruthy();
  });
});

describe("with the keyboard alone", () => {
  test("a place opens, takes the focus, closes with Escape and gives the focus back", async () => {
    const user = userEvent.setup();
    render(page(calm));
    const place = screen.getByRole("button", { name: /^데이터베이스, / });
    act(() => place.focus());
    await user.keyboard("{Enter}");
    expect(document.activeElement).toBe(within(sheet()).getByRole("heading", { level: 2 }));
    expect(place.getAttribute("aria-expanded")).toBe("true");
    await user.keyboard("{Escape}");
    expect(isShut()).toBe(true);
    expect(document.activeElement).toBe(place);
  });

  test("a road opens with Enter and with the space bar, and says whose values it reads", async () => {
    const user = userEvent.setup();
    render(page(calm));
    const road = screen.getAllByRole("button").find((one) => one.dataset["focus"]?.startsWith("road "))!;
    for (const key of ["{Enter}", " "]) {
      act(() => road.focus());
      await user.keyboard(key);
      expect(sheet().textContent).toContain("분당");
      await user.click(within(sheet()).getByRole("button", { name: "닫기" }));
      expect(document.activeElement).toBe(road);
    }
  });

  test("places come before roads", () => {
    render(page(calm));
    const stops = [...document.querySelectorAll<HTMLElement>("[data-focus^='place '], [data-focus^='road ']")].map((one) => one.dataset["focus"]!.split(" ")[0]);
    expect(stops.lastIndexOf("place")).toBeLessThan(stops.indexOf("road"));
  });

  test("the guide and the list of today open and close, and the table takes the place of the map", async () => {
    render(page(at("deploy-regression", 3)));
    await press("그림 읽는 법");
    expect(sheet().textContent).toContain("요청이 가고, 돌아서 답이 와요");
    await press("그림 읽는 법");
    expect(isShut()).toBe(true);
    await press("표로 보기");
    expect(document.querySelector(".flow")).toBeNull();
    expect(screen.getAllByRole("table")).toHaveLength(2);
    await press("표로 보기");
    expect(screen.queryByRole("table")).toBeNull();
  });
});

describe("a new picture", () => {
  test("keeps the focus, what is open, where it was scrolled, and every photo", async () => {
    const { rerender, container } = render(page(at("deploy-regression", 0)));
    await press(/^서버 함수, /);
    const scroll = container.querySelector<HTMLElement>(".sheet-scroll")!;
    scroll.scrollTop = 40;
    const place = container.querySelector<HTMLElement>("[data-focus^='place auth']")!;
    act(() => place.focus());
    const photos = [...container.querySelectorAll("img.clay")];
    rerender(page({ ...at("deploy-regression", 0), asOf: "2026-12-15T06:00:11Z" }));
    expect(document.activeElement).toBe(place);
    expect(container.querySelector(".sheet-scroll")).toBe(scroll);
    expect(scroll.scrollTop).toBe(40);
    expect([...container.querySelectorAll("img.clay")]).toEqual(photos);
  });

  test("without the place that is open closes it, and the focus goes to something that is there", async () => {
    const without = { ...calm, nodes: calm.nodes.filter((one) => one.kind !== "supabase.database"), edges: calm.edges.filter((one) => !one.to.startsWith("database")) };
    const { rerender } = render(page(calm));
    await press(/^데이터베이스, /);
    rerender(page(without));
    expect(isShut()).toBe(true);
    expect(document.activeElement).not.toBe(document.body);
    rerender(page(calm));
    expect(isShut()).toBe(true);
  });

  test("is read out only when the sentence changes or a further problem comes", async () => {
    const { rerender } = render(page(at("open-table", 0)));
    expect(spoken()).toBe("");
    rerender(page({ ...at("open-table", 0), asOf: "2026-12-15T06:00:01Z" }));
    await press(/^데이터베이스, /);
    expect(spoken()).toBe("");
    rerender(page(at("open-table", 1)));
    expect(spoken()).toBe(title());
    rerender(page(at("open-table", 2)));
    expect(spoken()).toMatch(/함수 \d+개를 실행할 수 있어요$/);
  });
});

describe("the answer", () => {
  test("a problem keeps its counts, its doubt, its number with the time it covers, and what still works", async () => {
    answer(details("deploy-regression", 3));
    render(page(at("deploy-regression", 3)));
    const band = document.querySelector<HTMLElement>(".band")!;
    for (const words of ["요청 124건 중 30건이 실패했어요", "배포 때문인지는 아직 몰라요", "10분 동안", "24%", "사이트 자체는 열려요"]) expect(band.textContent).toContain(words);
    await waitFor(() => expect(band.querySelectorAll("[data-bar='failed']").length).toBeGreaterThan(0));
    const heightOf = (bar: Element): number => Number(bar.getAttribute("height"));
    for (const bar of band.querySelectorAll("[data-bar='failed']")) expect(heightOf(bar)).toBeGreaterThanOrEqual(2);
  });

  test("the value of a problem is the same in the answer and in the opened place", async () => {
    answer(details("deploy-regression", 3));
    render(page(at("deploy-regression", 3)));
    await userEvent.click(document.querySelector<HTMLElement>(".flow-place[data-focus^='place functions']")!);
    const told = sheet().querySelector<HTMLElement>(".its-number")!;
    expect(told.textContent).toContain(document.querySelector(".proof strong")!.textContent!);
    expect(told.textContent).toContain(document.querySelector(".proof .label")!.textContent!);
    expect(sheet().textContent).toContain("배포 때문인지는 아직 몰라요");
  });

  test("a further problem has a field of its own that leads to its place", async () => {
    answer(details("traffic-surge", 2));
    const snapshot = at("traffic-surge", 2);
    render(page(snapshot));
    const fields = document.querySelectorAll<HTMLElement>(".beside-field");
    expect(fields).toHaveLength(snapshot.findings.filter((one) => one.status === "open").length - 1);
    await userEvent.click(fields[0]!);
    expect(within(sheet()).getByRole("heading", { level: 2 }).textContent).toContain("Data API");
  });

  test("more problems than fields are counted and all of them can be read", async () => {
    const snapshot = at("traffic-surge", 2);
    const [first] = snapshot.findings;
    const many = Array.from({ length: 6 }, (_, i): Finding => ({ ...first!, id: `${first!.id} ${i}` }));
    render(page({ ...snapshot, findings: [first!, ...many] }));
    expect(document.querySelectorAll(".beside-field")).toHaveLength(3);
    await press("4개 더");
    expect(sheet().querySelectorAll(".told")).toHaveLength(7);
  });

  test("without a problem the hour of the busiest place leads to that place", async () => {
    render(page(calm));
    await userEvent.click(document.querySelector<HTMLElement>(".hour-proof")!);
    expect(within(sheet()).getByRole("heading", { level: 2 }).textContent).toBe("Data API(데이터 창구)");
    expect(sheet().querySelector(".chart")).not.toBeNull();
  });
});

describe("the question whether it is meant that way", () => {
  const open = at("open-table", 1);

  test("is asked for every table, and the answer goes out with the problem it belongs to", async () => {
    const asked = answer({ ...details("open-table", 1), intent_answer: () => null as never });
    render(page(open));
    const question = document.querySelector<HTMLElement>(".band .question")!;
    expect(question.querySelectorAll("li")).toHaveLength(open.findings[0]!.question!.subjects.length);
    await userEvent.click(within(question).getAllByRole("button", { name: "네, 일부러 열어 뒀어요" })[0]!);
    const { id, startedAt, question: is } = open.findings[0]!;
    expect(asked.find((one) => one.name === "intent_answer")?.args).toEqual({ serviceId: DEMO_SERVICE_ID, findingId: id, openedAt: startedAt, subjectKeys: [is!.subjects[0]!.key], answer: "intended" });
  });

  test("says why an answer was not taken, and does nothing twice while it waits", async () => {
    const wait = later<never>();
    const asked = answer({ ...details("open-table", 1), intent_answer: () => wait.promise });
    render(page(open));
    const no = within(document.querySelector<HTMLElement>(".band .question")!).getAllByRole("button", { name: "아니요" })[0]!;
    await userEvent.click(no);
    await userEvent.click(no);
    expect(asked.filter((one) => one.name === "intent_answer")).toHaveLength(1);
    await act(async () => { wait.reject(refusal("error.storage_full")); await Promise.resolve(); });
    await waitFor(() => expect(document.querySelector(".band .refused")?.textContent).toBe(speechFor("ko").t("error.storage_full")));
  });

  test("beside the answer one table is asked after the other", async () => {
    render(page(open));
    const isNow = (): string => document.querySelector(".band .subjects [data-now='true']")!.textContent!;
    const first = isNow();
    const turn = document.querySelector<HTMLElement>(".band .subject-turn")!;
    await userEvent.click(turn);
    expect(isNow()).not.toBe(first);
    for (let i = 1; i < open.findings[0]!.question!.subjects.length; i += 1) await userEvent.click(turn);
    expect(isNow()).toBe(first);
  });

  test("what was answered as intended is listed and can be taken back one by one", async () => {
    const step = stepOf("open-table", 1);
    const { folded: _, intended, ...shown } = step.expected.touched.find((one) => one.intended.length === 1 && one.folded.length === 0)!;
    const asked = answer({ target_detail: ({ target }) => { const found = detailOf(step, target)!; return { ...found, findings: shown.findings }; }, intent_answer: () => null as never });
    render(page({ ...open, ...shown }));
    await userEvent.click(document.querySelector("[data-focus^='place database']")!);
    await userEvent.click((await within(sheet()).findAllByRole("button", { name: /되돌리기$/ }))[0]!);
    expect(asked.find((one) => one.name === "intent_answer")?.args).toMatchObject({ subjectKeys: intended, answer: null });
  });
});

describe("a way out of the app", () => {
  test("official documents and the dashboard open by their address, and a refusal is told", async () => {
    let isRefused = false;
    // The demo has no dashboard of its own.
    const target_detail = ({ target }: Commands["target_detail"]["args"]) => ({ ...detailOf(stepOf("deploy-regression", 3), target)!, consoleUrl: "https://vercel.com/dashboard" });
    const asked = answer({ target_detail, link_open: () => { if (isRefused) throw refusal("error.internal"); return null; } });
    const trouble = at("deploy-regression", 3);
    render(page(trouble));
    await userEvent.click(document.querySelector(".band .action-docs")!);
    expect(asked.find((one) => one.name === "link_open")?.args).toEqual({ url: trouble.findings[0]!.docs[0]!.url });
    isRefused = true;
    await userEvent.click(document.querySelector("[data-focus^='place functions']")!);
    await userEvent.click(await within(sheet()).findByRole("button", { name: "대시보드 열기" }));
    expect(sheet().textContent).toContain(speechFor("ko").say({ key: "error.internal" }));
  });
});

describe("the watching itself", () => {
  const gap = { from: "2026-12-14T20:00:00Z", to: "2026-12-15T05:00:00Z", backfill: "partial", findings: [], unseen: ["functions@r1"] } satisfies MonitorStatus["offGap"];
  const withMonitor = (change: Partial<MonitorStatus>): HomeSnapshot => ({ ...calm, monitor: { ...calm.monitor, ...change } });
  const pill = (): HTMLElement => document.querySelector<HTMLElement>(".last-checked")!;

  test("says when it last looked, and how much it cannot see", async () => {
    const { rerender } = render(page(calm));
    expect(pill().textContent).toBe("마지막 확인 10초 전");
    const lost = at("lost-connection", 1);
    rerender(page(lost));
    expect(pill().textContent).toContain(`${lost.monitor.counts.unavailable}가지 확인 불가`);
    await userEvent.click(pill());
    expect(sheet().textContent).toContain("지금 볼 수 없는 곳");
    expect(sheet().textContent).not.toContain("모두 읽고 있어요");
    await userEvent.click(within(sheet()).getByRole("button", { name: /^확인 불가.*데이터베이스|데이터베이스/ }));
    expect(within(sheet()).getByRole("heading", { level: 2 }).textContent).toBe("데이터베이스");
  });

  test("old values are never called complete", async () => {
    render(page(withMonitor({ lastCheckedAt: "2026-12-15T05:49:59Z" })));
    expect(pill().querySelector("[data-mark='unknown']")).not.toBeNull();
    await userEvent.click(pill());
    expect(sheet().textContent).not.toContain("모두 읽고 있어요");
  });

  test("the time while the app was off is told, and only what was read counts as seen", async () => {
    const asked = answer({ ...details("normal", 0), off_gap_seen: () => null });
    render(page(withMonitor({ offGap: gap })));
    await userEvent.click(pill());
    expect(sheet().textContent).toContain("되짚어 보지 못한 곳: 서버 함수");
    expect(asked.some((one) => one.name === "off_gap_seen")).toBe(false);
    await userEvent.click(pill());
    expect(asked.filter((one) => one.name === "off_gap_seen")).toEqual([{ name: "off_gap_seen", args: { serviceId: DEMO_SERVICE_ID } }]);
  });

  test("while the gap is still being filled it does not count as seen", async () => {
    const asked = answer({ ...details("normal", 0), off_gap_seen: () => null });
    render(page(withMonitor({ offGap: { ...gap, backfill: "running" } })));
    await userEvent.click(pill());
    await userEvent.click(pill());
    expect(asked.some((one) => one.name === "off_gap_seen")).toBe(false);
  });

  test("clock, broken channels and the days of learning are told", async () => {
    render(page(withMonitor({ clockSkewSec: -180, learningDaysLeft: 3, brokenChannels: [{ kind: "slack", problem: { key: "error.not_found" } }] })));
    await userEvent.click(pill());
    for (const words of ["시계가 3분 느려요", "3일 남았어요", "Slack에 알림을 보낼 수 없어요"]) expect(sheet().textContent).toContain(words);
  });
});

describe("an opened thing", () => {
  test("every place of every scene opens, also without its details", async () => {
    answer({ target_detail: () => { throw refusal("error.internal"); } });
    for (const [id, step] of [["all-places", 0], ["places-unknown", 0], ["lost-connection", 2], ["duplicate-requests", 3]] as const) {
      const snapshot = at(id, step);
      const { container, unmount } = render(page(snapshot));
      for (const one of container.querySelectorAll<HTMLElement>(".flow-place, .flow-group")) {
        fireEvent.click(one);
        expect(sheet().querySelector("h2")!.textContent).not.toBe("");
        expect(sheet().textContent).not.toMatch(/@r\d|\{\w+\}/);
      }
      await waitFor(() => expect(container.querySelector(".sheet")).not.toBeNull());
      unmount();
    }
  });

  test("details that cannot be read say so, and can be asked for again", async () => {
    let isBroken = true;
    answer({ target_detail: ({ target }) => { if (isBroken) throw refusal("error.internal"); return detailOf(stepOf("normal", 0), target)!; } });
    render(page(calm));
    await press(/^서버 함수, /);
    await waitFor(() => expect(sheet().textContent).toContain(speechFor("ko").t("node_card.unread_details")));
    isBroken = false;
    await userEvent.click(within(sheet()).getByRole("button", { name: speechFor("ko").t("action.retry") }));
    await waitFor(() => expect(sheet().querySelectorAll(".trend").length).toBeGreaterThan(0));
    expect(sheet().textContent).not.toContain(speechFor("ko").t("node_card.unread_details"));
  });

  test("the errors of a place are drawn on the scale of its requests", async () => {
    answer(details("deploy-regression", 3));
    render(page(at("deploy-regression", 3)));
    await press(/^서버 함수, /);
    const chart = await waitFor(() => { const found = [...sheet().querySelectorAll(".trend")].find((one) => one.querySelector("[data-bar='failed']")); expect(found).toBeTruthy(); return found!; });
    expect(chart.querySelectorAll("[data-bar='all']").length).toBeGreaterThan(chart.querySelectorAll("[data-bar='failed']").length);
  });

  test("errors of the database have bars of their own, and a minute without them stays empty beside its requests", async () => {
    const chart = (name: string): { all: number; failed: number[] } => {
      const figure = [...sheet().querySelectorAll("figure")].find((one) => one.getAttribute("aria-label")!.startsWith(`${name}.`))!;
      return { all: figure.querySelectorAll("[data-bar='all']").length, failed: [...figure.querySelectorAll("[data-bar='failed']")].map((one) => Number(one.getAttribute("x"))) };
    };
    const step = stepOf("duplicate-requests", 4);
    answer(details("duplicate-requests", 4));
    const { unmount } = render(page(homeOf(step)));
    await userEvent.click(document.querySelector("[data-focus^='place database']")!);
    const label = detailOf(step, homeOf(step).nodes.find((one) => one.kind === "supabase.database")!.id)!.trends.find((one) => one.metric === "db.errors")!.label;
    await within(sheet()).findAllByText(speechFor("ko").say(label));
    const { failed } = chart(speechFor("ko").say(label));
    expect(failed.length).toBeGreaterThan(0);
    expect(failed.every(Number.isFinite)).toBe(true);
    unmount();

    const trouble = stepOf("deploy-regression", 3);
    const functions = homeOf(trouble).nodes.find((one) => one.kind === "vercel.functions")!.id;
    const found = detailOf(trouble, functions)!;
    const requests = found.trends.find((one) => one.metric === "http.requests")!;
    const errors = found.trends.find((one) => one.metric === "http.server_errors")!;
    const read = requests.values.filter((one, i) => one && i >= 5).length;
    answer({ target_detail: () => ({ ...found, trends: found.trends.map((one) => (one === errors ? { ...one, values: one.values.map((value, i) => (i < 5 ? null : value)) } : one)) }) });
    render(page(homeOf(trouble)));
    await userEvent.click(document.querySelector("[data-focus^='place functions']")!);
    await within(sheet()).findByText(speechFor("ko").say(errors.label));
    expect(chart(speechFor("ko").say(errors.label)).all).toBe(read);
  });

  test("a provider lists its places, and leads to them", async () => {
    render(page(calm));
    await press("Supabase");
    await userEvent.click(within(sheet()).getByRole("button", { name: /로그인/ }));
    expect(within(sheet()).getByRole("heading", { level: 2 }).textContent).toBe("로그인");
  });

  test("an event of today leads to the place where it happened, and the whole day can be read", async () => {
    const snapshot = at("deploy-regression", 4);
    render(page(snapshot));
    await userEvent.click(document.querySelector<HTMLElement>(".event")!);
    expect(sheet().querySelector("h2")!.textContent).toBe("서버 함수");
    await userEvent.click(document.querySelector<HTMLElement>(".rest")!);
    expect(sheet().querySelectorAll(".past")).toHaveLength(snapshot.timeline.length);
  });

  test("something that can wait can be put away and brought back", async () => {
    const snapshot = at("pause-risk", 1);
    const asked = answer({ ...details("pause-risk", 1), finding_fold: () => null as never });
    const { rerender } = render(page(snapshot));
    await press("Supabase, 미리 챙길 일");
    await userEvent.click(within(sheet()).getAllByRole("button", { name: "접어 두기" })[0]!);
    expect(asked.find((one) => one.name === "finding_fold")?.args).toMatchObject({ folded: true });
    rerender(page({ ...snapshot, findings: snapshot.findings.map((one) => ({ ...one, foldedAt: snapshot.asOf })) }));
    expect(sheet().querySelector(".away")).not.toBeNull();
    await userEvent.click(within(sheet()).getAllByRole("button", { name: speechFor("ko").t("action.unfold"), hidden: true })[0]!);
    expect(asked.findLast((one) => one.name === "finding_fold")?.args).toMatchObject({ folded: false });
  });
});

test("the arrows can be stopped and stay stopped on the next visit", async () => {
  const first = render(page(calm));
  await press("화살표 멈춤");
  first.unmount();
  render(page(calm));
  expect(screen.getByRole("button", { name: "화살표 재생" })).toBeTruthy();
});

test("the text for an AI stays with its problem when a graver one comes, and when it ends", async () => {
  const trouble = at("deploy-regression", 3);
  const [first] = trouble.findings;
  const asked = answer({ ...details("deploy-regression", 3), ai_preview: ({ findingId }) => ({ previewId: "p", text: `about ${findingId}`, masked: [] }) });
  const { rerender } = render(page(trouble));
  await userEvent.click(document.querySelector(".band .action-copy")!);
  expect(await screen.findByText(`about ${first!.id}`)).toBeTruthy();
  const graver: Finding = { ...first!, id: "graver", severity: "critical", startedAt: "2026-12-15T05:00:00Z" };
  for (const findings of [[graver, { ...first!, severity: "warning" as const }], []]) {
    rerender(page({ ...trouble, findings }));
    expect(screen.getByText(`about ${first!.id}`)).toBeTruthy();
  }
  expect(asked.filter((one) => one.name === "ai_preview")).toHaveLength(1);
});
