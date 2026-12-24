import type { Finding } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { call } from "../../ipc/client.ts";
import { keyOf, refOf } from "./findings.ts";
import { Problem } from "./Problem.tsx";
import { IntendedAway } from "./Question.tsx";
import { useCommand } from "./useCommand.ts";

function Item({ serviceId, finding }: { serviceId: string; finding: Finding }) {
  const { t, say } = useSpeech();
  const { isBusy, error, run } = useCommand();
  const takeOut = (): void => run(() => call("finding_fold", { ...refOf(serviceId, finding), folded: false }));
  return (
    <li data-finding={keyOf(finding)}>
      <span>{say(finding.title)}</span>
      {finding.status === "accepted"
        ? <IntendedAway serviceId={serviceId} finding={finding} />
        : <button type="button" className="lead-text-button" aria-disabled={isBusy} onClick={takeOut}>{t("action.unfold")}</button>}
      <Problem error={error} />
    </li>
  );
}

/** 접어 둔 일(A-15). 홈의 문장과 개수에서는 빠지고 여기에 남는다. */
export function Shelf({ serviceId, findings }: { serviceId: string; findings: Finding[] }) {
  const { t } = useSpeech();
  if (findings.length === 0) return null;
  return (
    <details className="lead-shelf">
      <summary>{t("ui.put_away", { count: { type: "count", value: findings.length } })}</summary>
      <ul>{findings.map((one) => <Item key={keyOf(one)} serviceId={serviceId} finding={one} />)}</ul>
    </details>
  );
}
