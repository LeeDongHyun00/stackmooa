import type { MessageParam } from "../../../docs/stage1/contracts/common.ts";
import type { Evidence as Proof, EvidenceCompare, Finding } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";

/** 몇 분 동안의 값인지. 구간이 없는 값(남은 날, 상태)에는 적지 않는다. */
function Over({ windowSec }: { windowSec: number | null }) {
  const { t } = useSpeech();
  if (windowSec === null) return null;
  return <span className="lead-over" data-window={windowSec}>{t("card.over", { duration: { type: "duration", value: windowSec } })}</span>;
}

const numberOf = (param: MessageParam): number | null => (typeof param.value === "number" ? param.value : null);

/** 막대의 길이로 견줄 두 값. 건수는 구간이 같아야 견줄 수 있다. */
function sharesOf({ value, windowSec }: Proof, before: EvidenceCompare): [before: number, now: number] | null {
  const [a, b] = [numberOf(before.value), numberOf(value)];
  if (a === null || b === null || value.type !== before.value.type) return null;
  if (value.type === "percent") return [a, b];
  if (value.type === "count" && windowSec !== before.windowSec) return null;
  const full = Math.max(a, b, 1);
  return [a / full, b / full];
}

interface MeterProps {
  name: string;
  value: MessageParam;
  windowSec: number | null;
  share: number | null;
  isNow?: boolean;
}

function Meter({ name, value, windowSec, share, isNow = false }: MeterProps) {
  const { show } = useSpeech();
  return (
    <div>
      <dt>{name}</dt>
      <dd>
        {share !== null && <span className="lead-track" data-now={isNow} aria-hidden="true"><i style={{ width: `${Math.min(share, 1) * 100}%` }} /></span>}
        <b>{show(value)}</b><Over windowSec={windowSec} />
      </dd>
    </div>
  );
}

/** 가장 센 비교 하나는 크게 견준다. */
function Versus({ proof, compare, now }: { proof: Proof; compare: EvidenceCompare; now: string }) {
  const { say, show } = useSpeech();
  const shares = sharesOf(proof, compare);
  return (
    <fieldset className="lead-versus" aria-label={say(proof.label)}>
      <p aria-hidden="true"><span className="small soft">{say(proof.label)}</span><strong className="lead-figure">{show(proof.value)}</strong></p>
      <dl>
        <Meter name={say(compare.label)} value={compare.value} windowSec={compare.windowSec} share={shares && shares[0]} />
        <Meter name={now} value={proof.value} windowSec={proof.windowSec} share={shares && shares[1]} isNow />
      </dl>
    </fieldset>
  );
}

function Rest({ label, value, windowSec, compare }: Proof) {
  const { say, show } = useSpeech();
  return (
    <div>
      <dt>{say(label)}</dt>
      <dd><b>{show(value)}</b><Over windowSec={windowSec} /></dd>
      {compare && <dd className="soft">{say(compare.label)} {show(compare.value)} <Over windowSec={compare.windowSec} /></dd>}
    </div>
  );
}

/** 어떤 숫자를 보고 판단했는지. 숫자마다 구간을 함께 적는다(10-7). */
export function Evidence({ finding }: { finding: Finding }) {
  const { t } = useSpeech();
  const top = finding.evidence.find((one) => one.compare);
  const rest = finding.evidence.filter((one) => one !== top);
  if (finding.evidence.length === 0) return null;
  return (
    <fieldset className="lead-proof" aria-label={t("ui.evidence")}>
      {top?.compare && <Versus proof={top} compare={top.compare} now={t(finding.unconfirmedSince ? "card.last_seen" : "ui.now")} />}
      {rest.length > 0 && <dl className="lead-rest" data-alone={!top}>{rest.map((one) => <Rest key={`${one.label.key} ${one.metric ?? ""} ${one.target ?? ""}`} {...one} />)}</dl>}
    </fieldset>
  );
}
