//! Application updates are managed centrally by the owner.
//!
//! Keep the host entry points as no-ops for compatibility, but never construct an
//! updater, contact a release service, display an update dialog, or self-replace
//! the executable. This preserves reviewed local customizations across updates.

use crate::SlideApp;

pub(crate) fn enable(_app: &mut SlideApp) {}

pub(crate) fn request_check(_app: &mut SlideApp) -> Result<(), String> {
    Ok(())
}

pub(crate) fn start_pending_update(_app: &mut SlideApp) {}

pub(crate) fn show(_app: &mut SlideApp, _ctx: &egui::Context) {}

pub(crate) fn offer(_app: &mut SlideApp, _tag: &str) -> Result<(), String> {
    Ok(())
}

pub(crate) fn run(app: &mut SlideApp, ctx: &egui::Context, _host: &mut craft::ui::dialog::DialogHost) {
    show(app, ctx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centrally_managed_updates_do_not_open_a_dialog() {
        let mut h = crate::test_harness::harness(deckcraft_engine::Session::new(), crate::Services::default());
        enable(h.state_mut());
        request_check(h.state_mut()).unwrap();
        offer(h.state_mut(), "v999.0.0").unwrap();
        h.run_steps(3);
        assert!(h.state().dialogs.requests.is_empty());
    }
}

#[derive(Default)]
pub(crate) struct Runtime {}
pub(crate) fn tick(app: &mut SlideApp, _ctx: &egui::Context) {
    let _ = &app.updates_rt;
}
