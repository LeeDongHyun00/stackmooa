import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, test, vi } from "vitest";
import { App } from "../../App.tsx";
import type { Connection, ConnectionCheck } from "../../../docs/stage1/contracts/ipc.ts";
import { answer, homeFeed, later, refusal, START, tell } from "../../test/rust.ts";
import { liveNow, stepOf } from "../../test/home.ts";
import { rememberOpened } from "../../first-open.ts";
import { CHECK, CONNECTION, PAIR, REFUSED, SITE } from "./states.tsx";

const SHOP = { id: "s", name: "my-shop-web" };
const VERCEL: ConnectionCheck = { ...CHECK, checkId: "cv", provider: "vercel", canWrite: true, projects: [SITE] };
const saved = (provider: Connection["provider"], change: Partial<Connection> = {}): Connection => ({ ...CONNECTION, id: `k-${provider}`, provider, ...change });
/** Not a real one. It must be nowhere but in the one command. */
const TOKEN = "made-up-token-0123456789";

type Answers = NonNullable<Parameters<typeof answer>[0]>;

function open(answers: Answers) {
  const user = userEvent.setup();
  const asked = answer({ connection_list: () => [], link_open: () => null, ...answers });
  rememberOpened();
  render(<App />);
  const press = async (name: string | RegExp): Promise<void> => user.click(await screen.findByRole("button", { name }));
  const headline = async (text: string | RegExp): Promise<void> => { await waitFor(() => expect(screen.getByRole("heading", { level: 1 }).textContent).toMatch(text)); };
  const paste = async (): Promise<void> => {
    await user.click(screen.getByLabelText(/토큰$/));
    await user.paste(TOKEN);
    await press("확인하기");
  };
  return { user, asked, press, headline, paste, names: () => asked.map((one) => one.name) };
}

const usual: Answers = {
  connection_check: ({ provider }) => (provider === "vercel" ? VERCEL : CHECK),
  connection_save: ({ checkId }) => saved(checkId === "cv" ? "vercel" : "supabase"),
  service_candidates: () => PAIR,
  service_create: () => SHOP,
};

/** What the row in the head says: each part with its state, and how many thirds of the one that is on are done */
const way = (): string[] => within(screen.getByRole("list", { name: "어디까지 왔는지" })).getAllByRole("listitem").map((one) => [one.textContent!.replace("✓ ", ""), one.dataset.thirds].filter(Boolean).join(" "));

describe("how far they are", () => {
  test("is said from the first page to the last, by accounts and not by pages", async () => {
    const { user, press, headline, paste } = open(usual);
    await press("내 서비스 연결하기");
    expect(way()).toEqual(["Vercel 다음에 해요", "Supabase 다음에 해요", "프로젝트 다음에 해요"]);
    await press("시작하기");
    expect(way()[0]).toBe("Vercel 지금 하고 있어요 0");
    await press("건너뛰기");
    expect(way().slice(0, 2)).toEqual(["Vercel 건너뛰었어요", "Supabase 지금 하고 있어요 0"]);
    await press("토큰을 복사했어요");
    expect(way()[1]).toBe("Supabase 지금 하고 있어요 1");
    await paste();
    await user.click(await screen.findByRole("radio", { name: "7일" }));
    expect(way()[1]).toBe("Supabase 지금 하고 있어요 2");
    await press("저장하고 계속하기");
    await headline("이 프로젝트를 지켜볼까요?");
    expect(way()).toEqual(["Vercel 건너뛰었어요", "Supabase 끝났어요", "프로젝트 지금 하고 있어요 0"]);
  });

  test("a list that can't be read any more does not undo what was done", async () => {
    let isLost = false;
    const { user, press, headline, paste } = open({ ...usual, connection_list: () => { if (isLost) throw refusal("error.read_failed", { code: "read_failed" }); return [saved("vercel")]; } });
    await press("내 서비스 연결하기");
    await screen.findByText(/연결했어요/);
    await press("시작하기");
    await press("토큰을 복사했어요");
    await paste();
    await user.click(await screen.findByRole("radio", { name: "7일" }));
    isLost = true;
    await press("저장하고 계속하기");
    await headline("이 프로젝트를 지켜볼까요?");
    expect(way().slice(0, 2)).toEqual(["Vercel 끝났어요", "Supabase 끝났어요"]);
  });

  test("a refused token takes nobody back", async () => {
    const { press, paste } = open({ ...usual, connection_check: () => ({ ...REFUSED, provider: "vercel" }) });
    await press("내 서비스 연결하기");
    await press("시작하기");
    await press("토큰을 복사했어요");
    await paste();
    await screen.findByText("Vercel에서 받지 않는 토큰이에요");
    expect(way()[0]).toBe("Vercel 지금 하고 있어요 1");
    // The cursor may land in the field again, so the field has to say why.
    const why = screen.getByLabelText(/토큰$/).getAttribute("aria-describedby")!;
    expect(document.getElementById(why)?.textContent).toContain("Vercel에서 받지 않는 토큰이에요");
  });
});

describe("the first time", () => {
  test("two tokens, one question at a time, and then the own map", async () => {
    const feed = homeFeed();
    const { user, asked, press, headline, paste } = open({ ...usual, ...feed.answers });
    await press("내 서비스 연결하기");
    await headline("내 서비스를 연결해요");
    await press("시작하기");
    await headline("Vercel 토큰을 만들어 주세요");
    await press("Vercel 열기");
    expect(asked.find((one) => one.name === "link_open")?.args).toEqual({ url: "https://vercel.com/account/settings/tokens" });
    await press("토큰을 복사했어요");
    await paste();
    await headline("Vercel 토큰을 확인했어요");
    await user.click(screen.getByRole("radio", { name: "30일" }));
    await press("저장하고 계속하기");
    await headline("Supabase 토큰을 만들어 주세요");
    await press("토큰을 복사했어요");
    await paste();
    await user.click(await screen.findByRole("radio", { name: "모르겠어요" }));
    await press("저장하고 계속하기");
    await headline("이 프로젝트를 지켜볼까요?");
    await press("네, 지켜봐 주세요");
    await headline("앱이 켜져 있는 동안만 지켜봐요");
    await press("내 흐름도 보기");
    await headline("첫 값을 기다리고 있어요");
    expect(document.body.textContent).toContain("서비스가 괜찮은지는 아직 몰라요");
    await feed.send("s", liveNow(stepOf("normal", 0)));
    expect(await screen.findByText("my-shop-web")).toBeTruthy();
    expect(screen.queryByText("데모 데이터")).toBeNull();

    const saves = asked.filter((one) => one.name === "connection_save").map((one) => one.args as { checkId: string; expiresAt: string | null });
    expect(saves.map((one) => [one.checkId, one.expiresAt === null])).toEqual([["cv", false], ["c1", true]]);
    expect(asked.find((one) => one.name === "service_create")?.args).toEqual({ name: "my-shop-web", vercel: "v1", supabase: "s1" });
  });

  test("the token goes to Rust once and stays nowhere in the window", async () => {
    const waiting = later<ConnectionCheck>();
    const { asked, press, paste } = open({ ...usual, connection_check: () => waiting.promise });
    await press("내 서비스 연결하기");
    await press("시작하기");
    await press("토큰을 복사했어요");
    const field = screen.getByLabelText<HTMLInputElement>("Vercel 토큰");
    expect([field.type, field.autocomplete]).toEqual(["password", "off"]);
    await paste();
    expect(field.value).toBe("");
    // While the answer is on its way a second press sends nothing.
    await press("확인하기");
    waiting.resolve({ ...REFUSED, provider: "vercel" });
    await screen.findByText("Vercel에서 받지 않는 토큰이에요");
    expect(field.value).toBe("");
    expect(asked.filter((one) => JSON.stringify(one.args ?? null).includes(TOKEN)).map((one) => one.name)).toEqual(["connection_check"]);
    expect(document.documentElement.outerHTML + JSON.stringify({ ...localStorage })).not.toContain(TOKEN);
  });

  test("one provider is enough, and with none it begins again", async () => {
    const { user, press, headline, paste, names } = open({ ...usual, service_candidates: () => ({ ...PAIR, vercel: [], suggestion: { vercel: null, supabase: "s1", why: "only_one" } }) });
    await press("내 서비스 연결하기");
    await press("시작하기");
    await press("건너뛰기");
    await press("건너뛰기");
    await headline("내 서비스를 연결해요");
    expect(names()).not.toContain("service_candidates");
    await press("시작하기");
    await press("건너뛰기");
    await press("토큰을 복사했어요");
    await paste();
    await user.click(await screen.findByRole("radio", { name: "7일" }));
    await press("저장하고 계속하기");
    await headline("이 프로젝트를 지켜볼까요?");
    expect(screen.getAllByRole("radio")).toHaveLength(1);
  });

  test("whoever closed the app in between goes on with what is missing", async () => {
    const { press, headline } = open({ ...usual, connection_list: () => [saved("vercel")] });
    await press("내 서비스 연결하기");
    expect(await screen.findByText(/연결했어요/)).toBeTruthy();
    await press("시작하기");
    await headline("Supabase 토큰을 만들어 주세요");
  });

  test("an old check asks for the token again, and a vault that refuses keeps the answer", async () => {
    let error = refusal("error.secret_store_unavailable", { code: "secret_store_unavailable" });
    const { user, press, headline, paste } = open({ ...usual, connection_save: () => { throw error; } });
    await press("내 서비스 연결하기");
    await press("시작하기");
    await press("토큰을 복사했어요");
    await paste();
    await user.click(await screen.findByRole("radio", { name: "7일" }));
    await press("저장하고 계속하기");
    await screen.findByText("Windows 보안 저장소를 쓸 수 없어요");
    await headline("Vercel 토큰을 확인했어요");
    error = refusal("error.expired", { code: "expired" });
    await press("저장하고 계속하기");
    await headline("복사한 토큰을 붙여 넣어 주세요");
    expect(screen.getByText("시간이 지나 다시 확인해야 해요")).toBeTruthy();
  });

  test("the no to one token is gone while the next one is asked about", async () => {
    const second = later<ConnectionCheck>();
    let count = 0;
    const { press, paste } = open({ ...usual, connection_check: () => { count += 1; return count === 1 ? { ...REFUSED, provider: "vercel" } : second.promise; } });
    await press("내 서비스 연결하기");
    await press("시작하기");
    await press("토큰을 복사했어요");
    await paste();
    expect(await screen.findByText("Vercel에서 받지 않는 토큰이에요")).toBeTruthy();
    await paste();
    expect(await screen.findByText(/Vercel에 물어보고 있어요/)).toBeTruthy();
    expect(screen.queryByText("Vercel에서 받지 않는 토큰이에요")).toBeNull();
    second.resolve(VERCEL);
    expect(await screen.findByText("Vercel 토큰을 확인했어요")).toBeTruthy();
  });

  test("projects that can't be read are asked for again", async () => {
    let isBroken = true;
    const { press, headline } = open({
      ...usual, connection_list: () => [saved("vercel"), saved("supabase")],
      service_candidates: () => { if (isBroken) throw refusal("error.network_down", { code: "network_down" }); return PAIR; },
    });
    await press("내 서비스 연결하기");
    await screen.findAllByText(/연결했어요/);
    await press("시작하기");
    await headline("프로젝트를 읽지 못했어요");
    isBroken = false;
    await press("다시 시도하기");
    await headline("이 프로젝트를 지켜볼까요?");
  });

  test("a browser that doesn't open leaves the address", async () => {
    const { press } = open({ ...usual, link_open: () => { throw refusal("error.internal"); } });
    await press("내 서비스 연결하기");
    await press("시작하기");
    await press("Vercel 열기");
    expect(await screen.findByText(/https:\/\/vercel.com\/account\/settings\/tokens/)).toBeTruthy();
  });

  test("what the app doesn't see can be read before the map, and it can be left at any time", async () => {
    const { press, headline } = open({ ...usual, connection_list: () => [saved("vercel"), saved("supabase")], blind_spot_list: () => [{ id: "app_off", text: { key: "blind.app_off" }, until: "v0.3" }] });
    await press("내 서비스 연결하기");
    await press("나중에 하기");
    await headline("아직 지켜보는 서비스가 없어요");
    await press("내 서비스 연결하기");
    await screen.findAllByText(/연결했어요/);
    await press("시작하기");
    await press("네, 지켜봐 주세요");
    await press("이 앱이 보지 않는 것");
    expect(await screen.findByText(/꺼져 있는 동안 생긴 일/)).toBeTruthy();
  });

  test("a token that shows nothing any more can be replaced before there is a service", async () => {
    const { press, headline, paste, user } = open({
      ...usual, connection_list: () => [saved("vercel"), saved("supabase")], service_candidates: () => ({ vercel: [], supabase: [], incomplete: [], suggestion: null }),
    });
    await press("내 서비스 연결하기");
    await screen.findAllByText(/연결했어요/);
    await press("시작하기");
    await headline("지켜볼 프로젝트를 찾지 못했어요");
    await press("Supabase 토큰 바꾸기");
    await headline("Supabase 토큰을 만들어 주세요");
    await press("토큰을 복사했어요");
    await paste();
    await user.click(await screen.findByRole("radio", { name: "7일" }));
    await press("저장하고 계속하기");
    await headline("지켜볼 프로젝트를 찾지 못했어요");
  });

  test("a saved token that was refused is asked for again", async () => {
    const { press, headline } = open({ ...usual, connection_list: () => [saved("vercel", { status: "invalid" }), saved("supabase")] });
    await press("내 서비스 연결하기");
    await screen.findByText(/연결했어요/);
    await press("시작하기");
    await headline("Vercel 토큰을 만들어 주세요");
  });

  test("a service that is being made can't be left, and its name is never too long", async () => {
    const waiting = later<typeof SHOP>();
    const { press, headline, asked } = open({
      ...usual, connection_list: () => [saved("vercel")], service_create: () => waiting.promise,
      service_candidates: () => ({ vercel: [{ ...SITE, name: "a".repeat(100) }], supabase: [], incomplete: [], suggestion: null }),
    });
    await press("내 서비스 연결하기");
    await screen.findByText(/연결했어요/);
    await press("시작하기");
    await press("건너뛰기");
    await press("네, 지켜봐 주세요");
    await press("뒤로");
    await headline("이 프로젝트를 지켜볼까요?");
    waiting.resolve(SHOP);
    await headline("앱이 켜져 있는 동안만 지켜봐요");
    expect(asked.find((one) => one.name === "service_create")?.args).toMatchObject({ name: "a".repeat(80) });
  });

  test("a demo that is still opening does not take the place of connecting", async () => {
    const { press, headline, names } = open({ ...usual, demo_start: () => new Promise(() => undefined), demo_stop: () => null });
    await press("데모로 둘러보기");
    await press("내 서비스 연결하기");
    await headline("내 서비스를 연결해요");
    expect(names()).toContain("demo_stop");
  });
});

describe("a service that is watched", () => {
  const watched: Answers = { app_start: () => ({ ...START, open: "home", service: SHOP }), home_subscribe: () => { throw refusal("error.not_found", { code: "not_found" }); } };

  test("without a picture nothing is called fine", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"], shouldAdvanceTime: true });
    try {
      const { headline } = open(watched);
      await headline("첫 값을 기다리고 있어요");
      expect(document.body.textContent).toContain("서비스가 괜찮은지는 아직 몰라요");
      for (let turn = 0; turn < 3; turn += 1) await act(async () => { await vi.advanceTimersByTimeAsync(2600); });
      await headline("내 흐름도를 아직 보여 줄 수 없어요");
      expect(screen.getAllByRole("status").map((one) => one.textContent).join(), "and it is read out").toContain("내 흐름도를 아직 보여 줄 수 없어요");
      expect(document.body.textContent).toContain("서비스가 괜찮은지는 아직 몰라요");
    } finally {
      vi.useRealTimers();
    }
  });

  test("once no new picture comes, nothing in the window says that it is fine", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"], shouldAdvanceTime: true });
    try {
      const feed = homeFeed();
      const { headline } = open({ ...watched, ...feed.answers });
      const picture = liveNow(stepOf("normal", 0));
      await feed.send("s", picture);
      await headline("지금은 괜찮아요");
      for (let turn = 0; turn < 4; turn += 1) await act(async () => { await vi.advanceTimersByTimeAsync(15_100); });
      await headline("지금 어떤지 알 수 없어요");
      expect(document.body.textContent).toMatch(/마지막 확인 .* 전/);
      expect(document.body.textContent).not.toMatch(/괜찮아|정상|방금/);
      expect(document.querySelectorAll('[data-tone="ok"], [data-mark="ok"]')).toHaveLength(0);
      await feed.send("s", picture, 9);
      await headline("지금은 괜찮아요");
    } finally {
      vi.useRealTimers();
    }
  });

  test("stored records that couldn't be read are told as long as Rust says so", async () => {
    const feed = homeFeed();
    const { headline } = open({ ...watched, ...feed.answers });
    const picture = liveNow(stepOf("normal", 0));
    await feed.send("s", picture, 1, true);
    await headline("지금은 괜찮아요");
    const told = () => screen.queryByRole("heading", { name: "저장된 기록 가운데 읽지 못한 것이 있어요" });
    expect(told()).toBeTruthy();
    await feed.send("s", picture, 2);
    expect(told()).toBeNull();
  });

  test("a problem that was there when it was last seen is still named", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"], shouldAdvanceTime: true });
    try {
      const feed = homeFeed();
      const { headline } = open({ ...watched, ...feed.answers });
      const picture = liveNow(stepOf("duplicate-requests", 3));
      await feed.send("s", picture);
      await screen.findByText("my-shop-web");
      for (let turn = 0; turn < 4; turn += 1) await act(async () => { await vi.advanceTimersByTimeAsync(15_100); });
      await headline("지금 어떤지 알 수 없어요");
      expect(screen.getByRole("heading", { name: "마지막으로 봤을 때 있던 문제" })).toBeTruthy();
      const heard = () => screen.getAllByRole("status").map((one) => one.textContent).join();
      expect(heard()).toContain("지금 어떤지 알 수 없어요");
      await feed.send("s", picture, 9);
      await screen.findByText("my-shop-web");
      expect(heard(), "what is known again is read out too").toContain(screen.getByRole("heading", { level: 1 }).textContent);
    } finally {
      vi.useRealTimers();
    }
  });

  test("the settings show when a token runs out, and an ended one says that nothing is watched", async () => {
    let all = [saved("vercel", { expiresAt: "2027-03-27T00:00:00Z" }), saved("supabase")];
    const { press } = open({ ...watched, connection_list: () => all });
    await press("설정");
    expect(await screen.findByText(/2027년 3월 27일에 끝나요/)).toBeTruthy();
    expect(screen.getByText(/끝나는 날을 몰라요/)).toBeTruthy();
    all = [saved("vercel", { status: "expired" }), saved("supabase", { status: "invalid" })];
    await tell("connection-changed", { provider: "vercel", status: "expired" });
    expect(await screen.findByText(/기간이 끝났어요. 지금은 지켜보지 못해요/)).toBeTruthy();
    expect(screen.getByText(/토큰을 더는 쓸 수 없어요/)).toBeTruthy();
  });

  test("a swapped token leads back to the map", async () => {
    const { user, asked, press, headline, paste } = open({ ...watched, connection_list: () => [saved("supabase")], connection_check: () => CHECK, connection_replace: () => saved("supabase") });
    await press("설정");
    await press("Supabase 토큰 바꾸기");
    await headline("Supabase 토큰을 만들어 주세요");
    expect(screen.queryByRole("button", { name: /건너뛰기/ })).toBeNull();
    await press("토큰을 복사했어요");
    await paste();
    await user.click(await screen.findByRole("radio", { name: "90일" }));
    await press("저장하고 계속하기");
    await headline("첫 값을");
    expect(asked.find((one) => one.name === "connection_replace")?.args).toMatchObject({ connectionId: "k-supabase", checkId: "c1" });
  });

  test("a swapped token shows only what is left to do", async () => {
    for (const [projectCount, left] of [[1, ["Supabase"]], [0, ["Supabase", "프로젝트"]]] as const) {
      const { press, headline } = open({ ...watched, ...usual, connection_list: () => [saved("vercel"), saved("supabase", { projectCount })] });
      await press("설정");
      await press("Supabase 토큰 바꾸기");
      await headline("Supabase 토큰을 만들어 주세요");
      expect(way().map((one) => one.split(" ")[0])).toEqual(left);
      cleanup();
    }
  });

  test("the other provider is added to the same service", async () => {
    const { user, asked, press, headline, paste } = open({
      ...watched, ...usual, connection_list: () => [saved("supabase")], connection_save: () => saved("vercel", { projectCount: 0 }), service_add: () => SHOP,
    });
    await press("설정");
    await press("Vercel 연결하기");
    await press("토큰을 복사했어요");
    await paste();
    await user.click(await screen.findByRole("radio", { name: "90일" }));
    await press("저장하고 계속하기");
    await headline("이 프로젝트를 지켜볼까요?");
    expect(screen.getAllByRole("radio")).toHaveLength(1);
    await press("네, 지켜봐 주세요");
    await headline("첫 값을");
    expect(asked.find((one) => one.name === "service_add")?.args).toEqual({ serviceId: "s", choiceId: "v1" });
  });

  test("nothing is removed before it was said what is lost", async () => {
    let all = [saved("vercel"), saved("supabase")];
    const { asked, press, names } = open({ ...watched, connection_list: () => all, connection_remove: () => { all = [saved("vercel")]; return null; } });
    await press("설정");
    await press("Supabase 토큰 지우기");
    const sure = await screen.findByRole("dialog", { name: "Supabase 토큰을 지울까요?" });
    expect(sure.textContent).toContain("지금까지의 기록은 남아요");
    expect(document.activeElement?.textContent).toBe("그대로 두기");
    expect(names()).not.toContain("connection_remove");
    within(sure).getByRole("button", { name: "Supabase 토큰 지우기" }).click();
    expect(await screen.findByRole("button", { name: "Supabase 연결하기" })).toBeTruthy();
    expect(asked.find((one) => one.name === "connection_remove")?.args).toEqual({ connectionId: "k-supabase" });
  });

  test("removing the service leads to the first screen", async () => {
    const { press, headline } = open({ ...watched, connection_list: () => [], service_remove: () => null });
    await press("설정");
    await press("이 앱의 연결과 기록 모두 지우기");
    const sure = await screen.findByRole("dialog", { name: /my-shop-web의 기록/ });
    expect(sure.textContent).toContain("되돌릴 수 없어요");
    within(sure).getByRole("button", { name: "이 앱의 연결과 기록 모두 지우기" }).click();
    await headline("아직 지켜보는 서비스가 없어요");
  });

  test("the list of what can be seen names the missing permission", async () => {
    const row = { target: "database@r2", missingPermissions: [] as string[], lastSuccessAt: null, verdict: "unavailable" as const, verdictReason: "not_checked_yet" as const };
    const { press } = open({
      ...watched, connection_list: () => [],
      coverage_list: () => [
        { ...row, itemId: "OP-4", capability: "needs_setup", reading: null, reason: "missing_permission", missingPermissions: ["Backups"] },
        { ...row, itemId: "DB-7", capability: "on", reading: "unavailable", reason: "not_checked_yet" },
        { ...row, itemId: "DB-6", capability: "on", reading: "ok", reason: null },
      ],
    });
    await press("설정");
    await press("지금 볼 수 있는 것");
    const list = await screen.findByRole("dialog", { name: "지금 볼 수 있는 것" });
    expect(list.textContent).toMatch(/백업빠진 권한: Backups.*아직 확인하지 않았어요.*값을 읽고 있어요/);
  });

  test("a token without a project says that nothing is watched, and leads to the choice", async () => {
    const { press, headline } = open({ ...watched, ...usual, connection_list: () => [saved("vercel"), saved("supabase", { projectCount: 0 })], service_add: () => SHOP });
    await press("설정");
    expect(await screen.findByText(/Supabase는 아직 지켜보지 않아요/)).toBeTruthy();
    await press("Supabase 프로젝트 고르기");
    await headline("이 프로젝트를 지켜볼까요?");
    await press("네, 지켜봐 주세요");
    await headline("첫 값을");
  });

  test("a removal that has begun can't be waved away, and what went wrong is said", async () => {
    const waiting = later<null>();
    const { press } = open({ ...watched, connection_list: () => [saved("vercel")], service_remove: async () => { await waiting.promise; throw refusal("error.secret_store_unavailable", { code: "secret_store_unavailable" }); } });
    await press("설정");
    await press("이 앱의 연결과 기록 모두 지우기");
    const sure = await screen.findByRole("dialog", { name: /my-shop-web의 기록/ });
    within(sure).getByRole("button", { name: "이 앱의 연결과 기록 모두 지우기" }).click();
    within(sure).getByRole("button", { name: "그대로 두기" }).click();
    expect((sure as HTMLDialogElement).open).toBe(true);
    waiting.resolve(null);
    expect((await within(sure).findByRole("alert")).textContent).toContain("토큰 하나는 이미 지워졌을 수 있고, 기록은 남아 있어요");
  });

  test("a token that was not removed is not called removed", async () => {
    const { press } = open({ ...watched, connection_list: () => [saved("vercel")], connection_remove: () => { throw refusal("error.secret_store_unavailable", { code: "secret_store_unavailable" }); } });
    await press("설정");
    await press("Vercel 토큰 지우기");
    const sure = await screen.findByRole("dialog", { name: "Vercel 토큰을 지울까요?" });
    within(sure).getByRole("button", { name: "Vercel 토큰 지우기" }).click();
    expect((await within(sure).findByRole("alert")).textContent).toContain("다 지우지 못했어요. Vercel 토큰은 이미 지워졌을 수 있어요");
  });

  test("closing a list in the settings leaves the settings open", async () => {
    const { press } = open({ ...watched, connection_list: () => [], coverage_list: () => [] });
    await press("설정");
    await press("지금 볼 수 있는 것");
    const list = await screen.findByRole("dialog", { name: "지금 볼 수 있는 것" });
    within(list).getByRole("button", { name: "닫기" }).click();
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "지금 볼 수 있는 것" })).toBeNull());
    expect(screen.getByRole("dialog", { name: "설정" })).toBeTruthy();
  });

  test("the keyboard has a place after a token was removed and when the first picture comes", async () => {
    const feed = homeFeed();
    let all = [saved("vercel")];
    const { user, press } = open({ ...watched, ...feed.answers, connection_list: () => all, connection_remove: () => { all = []; return null; } });
    await press("설정");
    await press("Vercel 토큰 지우기");
    await user.click(within(await screen.findByRole("dialog", { name: "Vercel 토큰을 지울까요?" })).getByRole("button", { name: "Vercel 토큰 지우기" }));
    await waitFor(() => expect(document.activeElement?.textContent).toBe("Vercel 연결하기"));
    await user.click(screen.getByRole("button", { name: "닫기" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    screen.getByRole("main").focus();
    await feed.send("s", liveNow(stepOf("normal", 0)));
    await screen.findByText("my-shop-web");
    expect(document.activeElement?.tagName).toBe("MAIN");
  });
});
