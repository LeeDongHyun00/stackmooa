// 미리보기에는 Rust가 없다. 돌의 카드는 데모 파일에서 답하고, 답이 없는 명령에는 앱처럼 오류를 돌려준다.
// 기능이 부르는 다른 명령의 답은 그 기능의 폴더에 둔다: src/features/<이름>/preview.ts에서 answers를 내보낸다.
//   export const answers: PreviewAnswers = () => ({ link_open: () => null });

import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type { DemoStep } from "../../docs/stage1/contracts/demo.ts";
import type { Commands } from "../../docs/stage1/contracts/ipc.ts";
import { detailOf } from "../test/home.ts";

/** 지금 고른 단계를 받아 명령마다 답을 정한다. */
export type PreviewAnswers = (step: DemoStep) => { [Name in keyof Commands]?: (args: Commands[Name]["args"]) => Commands[Name]["result"] };

const FROM_FEATURES = Object.values(import.meta.glob<PreviewAnswers>("../features/*/preview.ts", { eager: true, import: "answers" }));

export type Answered = Commands["intent_answer"]["args"];
let tellAnswer: (answered: Answered) => void = () => undefined;

/** Hears of every answer to a question. In the app the next picture brings it. */
export function hearAnswers(work: (answered: Answered) => void): () => void {
  tellAnswer = work;
  return () => { tellAnswer = () => undefined; };
}

export function standInForRust(step: DemoStep, features: PreviewAnswers[] = FROM_FEATURES): void {
  const answers = Object.assign({}, ...features.map((one) => one(step))) as Record<string, ((args: unknown) => unknown) | undefined>;
  mockWindows("main");
  mockIPC((name, args) => {
    if (name === "plugin:window|is_maximized") return false;
    const answer = answers[name];
    const result = answer?.(args);
    if (name === "intent_answer") tellAnswer(args as Answered);
    if (answer) return result;
    const detail = name === "target_detail" ? detailOf(step, (args as { target: string }).target) : undefined;
    if (detail) return detail;
    throw new Error(`미리보기가 답하지 않는 명령: ${name}`);
  }, { shouldMockEvents: true });
}
