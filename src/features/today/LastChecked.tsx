import type { FunctionComponent } from "react";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";

export interface LastCheckedProps {
  snapshot: HomeSnapshot;
}

/** 앱 머리에 놓는 "마지막 확인"의 자리(H-4). 아직 아무것도 보이지 않는다. */
export const LastChecked: FunctionComponent<LastCheckedProps> = () => null;
