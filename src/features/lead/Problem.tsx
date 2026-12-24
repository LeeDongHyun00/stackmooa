import type { AppError } from "../../../docs/stage1/contracts/ipc.ts";
import { useSpeech } from "../../i18n/texts.ts";

/** 누른 것이 되지 않은 까닭 */
export function Problem({ error }: { error: AppError | null }) {
  const { say } = useSpeech();
  return error && <p className="lead-problem" role="alert">{say(error.message)}</p>;
}
