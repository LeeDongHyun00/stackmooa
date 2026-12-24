/** 붙여 넣을 수 있는 칸 */
const TYPED = "input:not([type=checkbox], [type=radio]), textarea";

/** 오른쪽 클릭하면 나오는 웹 페이지의 메뉴(새로 고침, 인쇄)를 막는다. 글을 넣는 칸의 붙여넣기 메뉴는 둔다. */
export function hideWebMenu(event: Event): void {
  if (!(event.target instanceof Element && event.target.closest(TYPED))) event.preventDefault();
}
