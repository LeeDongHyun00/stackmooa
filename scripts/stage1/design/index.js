const PAGES = [
  ["home.html", "홈 화면", "흐름도, 한 문장, 문제 카드, 노드 카드. 아래 도구에서 데모 시나리오 9개를 재생한다."],
  ["check-cards.html", "점검 카드", "'의도한 건가요?' 질문 카드, 의심, 확인 불가, 해당 없음, 알림과 AI 미리보기."],
  ["splash.html", "시작 화면", "o가 돌 위에 얹혀 로고가 되고 흐름도로 이어지는 애니메이션."],
  ["design-system.html", "디자인 시스템", "색, 위험도별 카드, 글꼴, 간격, 표시, 움직임."],
  ["studio/wordmark-panel.html", "로고가 정해진 과정", "블라인드 평가 세 라운드와 후보. 고른 로고는 여기서 뽑았다."],
  ["studio/logo.html", "이전 로고 비교", "바꾸기 전 로고 '기대어 선 돌'의 후보와 트레이 아이콘. 지금은 쓰지 않는다."],
  ["studio/type.html", "글꼴 비교", "다섯 조합을 앱의 실제 글로 견준다."],
  ["studio/layout.html", "레이아웃 비교", "홈 화면 세 안. 상태와 창 크기를 바꿔 본다."],
  ["studio/home-before.html", "바꾸기 전 홈 화면", "새 홈과 견주어 보는 용도다."],
];
applyView();
document.body.append(h("main", { class: "page" }, wordmark(), h("h1", { style: "margin-top:24px" }, "1단계 화면 시안"), h("p", { style: "margin-top:12px" }, "브라우저에서 바로 열린다. 화면의 모든 자료는 데모 데이터다."),
  h("ul", { class: "links" }, PAGES.map(([href, title, note]) => h("li", {}, h("a", { href }, title), h("p", { class: "soft" }, note))))), toolbar());
