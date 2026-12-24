import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";

export interface LeadProps {
  serviceId: string;
  snapshot: HomeSnapshot;
  /** 돌의 카드를 연다. */
  onPick: (target: string) => void;
}

/** 한 문장과 문제 카드의 자리(H-1). 지금은 문장만 보인다. */
export function Lead({ snapshot: { headline } }: LeadProps) {
  const { say } = useSpeech();
  return (
    <>
      <h1 className="headline">{say(headline.message)}</h1>
      {headline.detail && <p className="headline-detail">{say(headline.detail)}</p>}
    </>
  );
}
