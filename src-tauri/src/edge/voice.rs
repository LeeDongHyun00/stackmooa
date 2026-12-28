//! What Narrator and other helpers find in place of the drawn picture: one button that says the sentence and opens the large window.

use std::cell::RefCell;
use std::ffi::c_void;

use accesskit::{Action, ActionHandler, ActionRequest, ActivationHandler, Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate};
use accesskit_windows::{Adapter, HWND, LPARAM, LRESULT, WPARAM};

const ROOT: NodeId = NodeId(0);
const BUTTON: NodeId = NodeId(1);
const NAME: &str = "StackMooa";

pub type Press = Box<dyn Fn() + Send>;

pub struct Voice {
    adapter: RefCell<Adapter>,
    words: RefCell<String>,
}

struct Presser(Press);

impl ActionHandler for Presser {
    fn do_action(&mut self, request: ActionRequest) {
        if request.action == Action::Click {
            (self.0)();
        }
    }
}

struct Told(TreeUpdate);

impl ActivationHandler for Told {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        Some(self.0.clone())
    }
}

impl Voice {
    /// Not while Windows asks for an object. `press` may be called on any thread.
    pub fn new(window: *mut c_void, press: Press) -> Self {
        Self { adapter: RefCell::new(Adapter::new(HWND(window), false, Presser(press))), words: RefCell::default() }
    }

    pub fn say(&self, words: &str) {
        if *self.words.borrow() == words {
            return;
        }
        words.clone_into(&mut self.words.borrow_mut());
        // Raising it calls the window again, so nothing may be borrowed then.
        let events = self.adapter.borrow_mut().update_if_active(|| tree(words));
        if let Some(events) = events {
            events.raise();
        }
    }

    /// The answer to WM_GETOBJECT. Zero says that there is no such object.
    pub fn object(&self, wparam: usize, lparam: isize) -> isize {
        let mut told = Told(tree(&self.words.borrow()));
        let found = self.adapter.borrow_mut().handle_wm_getobject(WPARAM(wparam), LPARAM(lparam), &mut told);
        found.map_or(0, |found| {
            let answer: LRESULT = found.into();
            answer.0
        })
    }
}

fn tree(words: &str) -> TreeUpdate {
    let mut root = Node::new(Role::Window);
    root.set_label(NAME);
    root.set_children(vec![BUTTON]);
    let mut button = Node::new(Role::Button);
    button.set_label(words);
    button.add_action(Action::Click);
    TreeUpdate { nodes: vec![(ROOT, root), (BUTTON, button)], tree: Some(TreeInfo::new(ROOT)), tree_id: TreeId::ROOT, focus: ROOT }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_one_button_that_says_the_whole_sentence() {
        let update = tree("지금은 괜찮아요");
        let (_, button) = &update.nodes[1];
        assert_eq!((button.role(), button.label()), (Role::Button, Some("지금은 괜찮아요")));
        assert!(button.supports_action(Action::Click));
    }
}
