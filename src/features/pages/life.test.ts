import { describe, expect, test } from "vitest";
import type { LifeAct, SavesToday, SignsOfLife } from "../../../docs/stage1/contracts/life.ts";
import { speechFor } from "../../i18n/texts.ts";
import { lifeRows } from "./life.ts";

const NOW = "2026-12-15T06:00:00Z";
const SEEN: LifeAct = { kind: "saved", name: "orders", count: 41, lastAt: "2026-12-15T05:00:00Z", isLastKnown: true, isByServer: false, steps: [] };
const LONG_AGO = "2026-12-12T06:00:00Z";
const lifeOf = (acts: LifeAct[], part: Partial<SignsOfLife> = {}): SignsOfLife =>
  ({ dayStart: "2026-12-14T15:00:00Z", readTo: NOW, isWhole: true, someMissing: false, saves: { kind: "seen" }, acts, table: { name: "orders", isChosen: false }, ...part });
const rows = (acts: LifeAct[], part?: Partial<SignsOfLife>, locale: "ko" | "en" = "en") => lifeRows(lifeOf(acts, part), NOW, speechFor(locale));
const saved = (act: Partial<LifeAct>, part?: Partial<SignsOfLife>): string => rows([{ ...SEEN, ...act }], part)[0]!.text;

const SAVES: SavesToday[] = [
  { kind: "seen" }, { kind: "only_changes", callsFunctions: true }, { kind: "only_changes", callsFunctions: false }, { kind: "only_functions" },
  { kind: "written_elsewhere", lastAt: NOW }, { kind: "none_seen", counterFrom: null }, { kind: "unknown", reason: "timeout" },
];

describe("rows about people", () => {
  test("never say that nothing was saved in a number, whatever was read", () => {
    for (const locale of ["ko", "en"] as const) for (const saves of SAVES) for (const isWhole of [true, false]) for (const count of [0, null]) for (const acts of [[], [{ ...SEEN, count }]]) {
      const text = rows(acts, { saves, isWhole }, locale).map((one) => one.text).join(" ");
      expect(text).not.toMatch(/(?<![\d:])0(번| today)/);
      expect(text).not.toBe("");
    }
  });

  test("the writes of a server are never people", () => {
    expect(saved({ isByServer: true })).toMatch(/made by a server/);
    expect(saved({ isByServer: true })).not.toMatch(/41/);
    const others: LifeAct[] = [{ ...SEEN, kind: "upload", name: "", isByServer: true }, { ...SEEN, kind: "new_account", name: "by_admin" }];
    expect(rows([SEEN, ...others])).toHaveLength(1);
  });

  test("saves that only a server made are no saves into other tables", () => {
    const noTable = { table: null };
    expect(rows([{ ...SEEN, isByServer: true }], noTable)[0]!.text).toMatch(/made by a server/);
    expect(rows([SEEN], noTable)[0]!.text).toBe("Saves to other tables were seen");
  });

  test("the last one is only called the last where nothing after it can be missing", () => {
    expect(saved({})).toMatch(/^41 today\. The last one was /);
    expect(saved({ isLastKnown: false })).toMatch(/The last one we saw was .* We can't tell if there were later ones/);
  });

  test("a day that was only read in part says so", () => {
    expect(saved({}, { isWhole: false })).toMatch(/^41 today, as far as we could read/);
    expect(saved({ count: 0, lastAt: LONG_AGO }, { isWhole: false })).toMatch(/^We can't tell how many today\. The last one was 3 days ago/);
    expect(saved({ count: 0, lastAt: LONG_AGO })).toMatch(/^None seen yet today/);
    expect(saved({ count: 0, lastAt: LONG_AGO }, { saves: { kind: "unknown", reason: "timeout" } })).toMatch(/^We can't tell if anything was saved\. No answer\. The last one was 3 days ago/);
  });

  test("ways to sign in are one row, and one unknown count makes the sum unknown", () => {
    const signIn = (name: string, part: Partial<LifeAct> = {}): LifeAct => ({ ...SEEN, kind: "sign_in", name, count: 3, ...part });
    expect(rows([SEEN, signIn("password"), signIn("provider")])[1]).toEqual({ name: "Sign-ins", text: expect.stringMatching(/^6 today/) });
    expect(rows([SEEN, signIn("password"), signIn("provider", { count: null })])[1]!.text).toMatch(/^We can't tell how many/);
    expect(rows([SEEN, signIn("password")], { someMissing: true })[1]!.text).toMatch(/^We can't tell how many.*we saw/);
  });

  test("a kind that was never seen has no row", () => {
    expect(rows([SEEN])).toHaveLength(1);
    expect(rows([SEEN, { ...SEEN, kind: "upload", name: "" }]).map((one) => one.name)).toEqual(["Saves to orders", "Uploads"]);
  });
});
