import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, test, vi } from "vitest";
import logs from "../../../docs/stage1/collectors/supabase-logs.json";
import plain from "../../../docs/stage1/collectors/supabase.json";
import { SpeechContext, speechFor } from "../../i18n/texts.ts";
import { AnswerPage } from "./AnswerPage.tsx";
import { expiresAt } from "./Expiry.tsx";
import { gapsOf, PERMISSIONS } from "./permissions.ts";
import { PickPage } from "./PickPage.tsx";
import { CHECK, PAIR, STATES } from "./states.tsx";

const show = (state: string, locale: "ko" | "en" = "ko"): string => {
  const { container } = render(<SpeechContext value={speechFor(locale)}>{STATES[state]!({ tools: null })}</SpeechContext>);
  return container.textContent!;
};
const nothing = (): void => undefined;

test("the list of permissions is the one the collectors need", () => {
  const needed = [...plain.collectors, ...logs.collectors].flatMap((one) => ("permissions" in one ? one.permissions : []));
  expect(new Set(PERMISSIONS.map((one) => one.name))).toEqual(new Set(needed));
  expect(PERMISSIONS).toHaveLength(11);
});

describe.each(["ko", "en"] as const)("in %s", (locale) => {
  test.each(Object.keys(STATES))("%s has one headline and one main button", (state) => {
    const text = show(state, locale);
    expect(screen.getAllByRole("heading", { level: 1 })).toHaveLength(1);
    expect(document.querySelectorAll(".button.main")).toHaveLength(1);
    expect(text).not.toMatch(/[{}]|undefined|괜찮아요$/);
  });
});

test("the reader starts at the top of every page", () => {
  show("make-supabase");
  expect(document.activeElement?.tagName).toBe("MAIN");
});

test("the cursor stands in the field for the token, and a screen reader hears the title with it", () => {
  show("paste");
  expect(document.activeElement).toBe(screen.getByLabelText("Supabase 토큰"));
  // happy-dom and the browsers build the name from these elements, in this order.
  const named = document.activeElement!.getAttribute("aria-labelledby")!.split(" ").map((id) => document.getElementById(id)?.textContent);
  expect(named).toEqual(["복사한 토큰을 붙여 넣어 주세요", "Supabase 토큰"]);
});

test("different troubles have different words, and none but a refusal blames the token", () => {
  const troubles = ["paste-refused", "paste-no-list", "paste-offline", "paste-no-answer", "paste-limit", "paste-nobody-knows", "paste-other", "paste-secret", "answer-vault"];
  const titles = troubles.map((state) => {
    const { container, unmount } = render(<SpeechContext value={speechFor("ko")}>{STATES[state]!({ tools: null })}</SpeechContext>);
    const notice = container.querySelector(".notice")!;
    const words = { title: notice.querySelector("h2")!.textContent, body: notice.textContent };
    unmount();
    return words;
  });
  expect(new Set(titles.map((one) => one.title)).size).toBe(troubles.length);
  for (const one of [2, 3, 4, 5]) expect(titles[one]!.body).toContain("토큰이 틀렸다는 뜻은 아니에요");
  expect(titles[5]!.title).toMatch(/인터넷 때문인지 .* 때문인지는 몰라요/);
});

test("a Vercel token is not made before it was said that it can do more", () => {
  expect(show("make-vercel")).toContain("이 토큰은 바꾸는 일도 할 수 있어요");
});

test("all 11 permissions are there in the order of the page, and what is easily missed stands out", () => {
  show("make-supabase");
  const words = (selector: string) => [...document.querySelectorAll(selector)].map((one) => one.textContent);
  expect(words(".paper-names h2 span")).toEqual(["Project", "Database", "Application services", "Infrastructure and delivery", "Account and organization"]);
  expect(words(".paper-names li span")).toEqual([
    "Project settings", "Advisors", "Logs", "Usage analytics", "Backups", "Read-only mode", "Edge Functions", "Disk config", "Organizations", "Projects", "Organization settings",
  ]);
  expect([...document.querySelectorAll('[data-stands-out="true"] li span')].map((one) => one.textContent)).toEqual(["Organizations", "Projects", "Organization settings"]);
});

test("the choices on the page of Supabase that open too much or too little are named", () => {
  const text = show("make-supabase");
  expect(text).toContain("그 조직의 프로젝트를 모두 읽을 수 있는 토큰이 돼요. Project로는 권한을 다 고를 수 없어요");
  expect(text.split("Read on 11 capabilities, across 1 organization.")).toHaveLength(3);
  expect(text).toMatch(/Preset의 Read-only는 고르지 마세요.*비밀 키까지/s);
});

test("the drawing of Vercel has the words of its page", () => {
  show("make-vercel");
  expect([...document.querySelectorAll(".paper-label, .paper-press")].map((one) => one.textContent)).toEqual(["Token Name", "Scope", "Expiration", "", "Create Token"]);
});

test("missing and could not be checked are two things, each with what it means", () => {
  const text = show("answer-mixed");
  expect(text).toMatch(/빠진 권한이 있어요.*Logs.*있는지 확인하지 못한 권한이 있어요.*없다는 뜻은 아니에요.*Usage analytics/s);
  expect(gapsOf(["Organizations", "Backups", "Organization settings", "New one"])).toEqual([
    { names: ["Organizations", "Organization settings"], without: "connect.without.plan" },
    { names: ["Backups"], without: "connect.without.backups" },
    { names: ["New one"], without: null },
  ]);
});

test("a list that was not read to its end is not an empty one", () => {
  const page = (allProjects: boolean): string => {
    const { container, unmount } = render(<SpeechContext value={speechFor("ko")}><AnswerPage check={{ ...CHECK, projects: [], allProjects }} error={null} isBusy={false} tools={null} onSave={nothing} onAgain={nothing} /></SpeechContext>);
    const text = container.textContent!;
    unmount();
    return text;
  };
  expect(page(true)).toContain("볼 수 있는 프로젝트가 없어요");
  expect(page(false)).toMatch(/끝까지 읽지 못했어요.*아직 몰라요/);
  expect(page(false)).not.toContain("볼 수 있는 프로젝트가 없어요");
});

describe("the day a token runs out", () => {
  const now = new Date("2026-12-27T10:00:00").getTime();

  test("is counted from today, and an unknown or past one is never made up", () => {
    expect(expiresAt({ kind: null, date: "" }, now)).toBeUndefined();
    expect(expiresAt({ kind: "unknown", date: "" }, now)).toBeNull();
    expect(expiresAt({ kind: "7", date: "" }, now)).toBe(new Date(now + 7 * 86_400_000).toISOString());
    expect(expiresAt({ kind: "other", date: "2027-01-05" }, now)).toBe(new Date("2027-01-05T23:59:59").toISOString());
    for (const date of ["", "2026-12-26", "x"]) expect(expiresAt({ kind: "other", date }, now)).toBeUndefined();
  });

  test("is asked for before the token is saved, and not asked when the provider told it", async () => {
    const user = userEvent.setup();
    const onSave = vi.fn<(at: string | null) => void>();
    const page = (at: string | null) => <AnswerPage check={{ ...CHECK, expiresAt: at }} error={null} isBusy={false} tools={null} onSave={onSave} onAgain={nothing} />;
    const { rerender } = render(page(null));
    await user.click(screen.getByRole("button", { name: "저장하고 계속하기" }));
    expect(onSave).not.toHaveBeenCalled();
    expect(screen.getByText(/하나를 골라 주세요/)).toBeTruthy();
    await user.click(screen.getByRole("radio", { name: "모르겠어요" }));
    expect(screen.getByText(/미리 알려 주지 못해요/)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "저장하고 계속하기" }));
    expect(onSave).toHaveBeenLastCalledWith(null);
    rerender(page("2027-03-27T00:00:00Z"));
    expect(screen.queryByRole("radio")).toBeNull();
    expect(screen.getByText(/2027년 3월 27일에 끝나는 토큰/)).toBeTruthy();
  });
});

describe("choosing the project", () => {
  test("what fits is chosen already, but somebody says yes", async () => {
    const onPick = vi.fn<(picked: unknown) => void>();
    render(<PickPage candidates={PAIR} connected={["vercel", "supabase"]} error={null} isBusy={false} tools={null} renew={() => null} onPick={onPick} onAgain={nothing} onBack={nothing} />);
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("이 프로젝트를 지켜볼까요?");
    expect(onPick).not.toHaveBeenCalled();
    await userEvent.setup().click(screen.getByRole("button", { name: "네, 지켜봐 주세요" }));
    expect(onPick).toHaveBeenCalledWith({ name: "my-shop-web", vercel: "v1", supabase: "s1" });
  });

  test("with several, nothing is chosen and the missing one is named", async () => {
    const user = userEvent.setup();
    show("pick-many");
    expect(screen.getAllByRole("radio").every((one) => !(one as HTMLInputElement).checked)).toBe(true);
    await user.click(screen.getByRole("radio", { name: /blog$/ }));
    await user.click(screen.getByRole("button", { name: "네, 지켜봐 주세요" }));
    expect(screen.getByText("Supabase 프로젝트를 골라 주세요.")).toBeTruthy();
  });

  test("an empty list and an unread one are not the same", () => {
    expect(show("pick-none")).toContain("볼 수 있는 프로젝트가 없어요");
    document.body.innerHTML = "";
    render(<PickPage candidates={{ vercel: [], supabase: [], incomplete: ["vercel"], suggestion: null }} connected={["vercel", "supabase"]} error={null} isBusy={false} tools={null} renew={() => null} onPick={nothing} onAgain={nothing} onBack={nothing} />);
    expect(document.body.textContent).not.toContain("볼 수 있는 프로젝트가 없어요");
    expect(document.body.textContent).toContain("Vercel 목록을 끝까지 읽지 못했어요");
  });

  test("a provider whose token sees no project is not left out in silence", () => {
    const page = (incomplete: ("vercel" | "supabase")[]): string => {
      const { container, unmount } = render(<PickPage candidates={{ ...PAIR, supabase: [], incomplete, suggestion: null }} connected={["vercel", "supabase"]} error={null} isBusy={false} tools={null} renew={() => null} onPick={nothing} onAgain={nothing} onBack={nothing} />);
      const text = container.textContent!;
      unmount();
      return text;
    };
    expect(page([])).toMatch(/Supabase 토큰으로 볼 수 있는 프로젝트가 없어요. 이대로 시작하면 Supabase 쪽은 지켜보지 않아요/);
    expect(page(["supabase"])).toMatch(/Supabase 목록을 끝까지 읽지 못했어요.*Supabase 쪽은 지켜보지 않아요/);
    expect(page(["supabase"])).not.toContain("볼 수 있는 프로젝트가 없어요");
  });
});

test("whoever misses a project at Vercel hears which token shows it, and at Supabase nobody does", () => {
  const hint = "찾는 프로젝트가 없다면, 그 프로젝트 하나만 골라 만든 Vercel 토큰으로 볼 수 있어요.";
  const count = (vercel: typeof PAIR.vercel, supabase: typeof PAIR.supabase, connected: ("vercel" | "supabase")[]) => {
    const { container, unmount } = render(<PickPage candidates={{ vercel, supabase, incomplete: [], suggestion: null }} connected={connected} error={null} isBusy={false} tools={null} renew={() => null} onPick={nothing} onAgain={nothing} onBack={nothing} />);
    const text = container.textContent!;
    unmount();
    return text.split(hint).length - 1;
  };
  expect(count(PAIR.vercel, PAIR.supabase, ["vercel", "supabase"])).toBe(1);
  expect(count([], PAIR.supabase, ["vercel", "supabase"])).toBe(1);
  expect(count([], [], ["vercel"])).toBe(1);
  expect(count([], PAIR.supabase, ["supabase"])).toBe(0);
});

test.each([
  ["answer", "저장하고 계속하기"], ["answer-missing", "저장하고 계속하기"], ["answer-empty", "토큰 다시 만들기"], ["answer-legacy", "토큰 다시 만들기"],
  ["pick", "네, 지켜봐 주세요"], ["pick-one-side", "다시 시도하기"], ["pick-none", "다시 시도하기"],
])("on %s the main button leads on: %s", (state, name) => {
  const { container } = render(<SpeechContext value={speechFor("ko")}>{STATES[state]!({ tools: null })}</SpeechContext>);
  expect(container.querySelector(".button.main")?.textContent).toBe(name);
});

test.each([
  ["paste-no-list", "토큰을 새로 만들어야 해요"], ["paste-other", "Supabase 토큰을 붙여 넣어 주세요"], ["paste-limit", "잠시 뒤에 다시 해 주세요"],
  ["answer-vault", "PC를 다시 시작해 주세요"], ["pick-none", "토큰을 새로 만들어 주세요"],
])("%s also says what to do", (state, text) => {
  const { container } = render(<SpeechContext value={speechFor("ko")}>{STATES[state]!({ tools: null })}</SpeechContext>);
  expect(container.textContent).toContain(text);
});
