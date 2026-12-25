import type { AppError } from "../../../docs/stage1/contracts/ipc.ts";
import { useSpeech } from "../../i18n/texts.ts";

/** Why something that was pressed did not work */
export function Refused({ error }: { error: AppError | null }) {
  const { say } = useSpeech();
  return error && <p className="refused" role="alert">{say(error.message)}</p>;
}
