import type { FunctionComponent } from "react";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";

export interface TodayProps {
  snapshot: HomeSnapshot;
  /** 돌의 카드를 연다. */
  onPick: (target: string) => void;
}

/** 오늘 있었던 일의 자리(H-5). 지금은 제목만 보인다. */
export const Today: FunctionComponent<TodayProps> = () => {
  const { t } = useSpeech();
  return <h2 className="title">{t("ui.timeline")}</h2>;
};
