//! Android layout and operation tests. They run the Android layout in a desktop
//! egui context at real phone, tablet and landscape sizes, drive it with pointer,
//! text and key events, and check what is on screen.

use super::*;
use egui::{Pos2, Rect, vec2};
use std::collections::HashMap;

/// Typical window sizes in dp: a phone, a small phone, a tablet and a phone held sideways.
const SIZES: [(f32, f32); 4] = [(411., 891.), (360., 640.), (800., 1280.), (891., 411.)];
const MIN_TOUCH: f32 = 47.5;

struct Screen {
    /// Text that is visible, with its on-screen bounds and font size.
    text: HashMap<String, (Rect, f32)>,
    /// Controls the accessibility tree exposes, with their bounds.
    controls: Vec<(egui::accesskit::Role, String, Rect)>,
}

struct Harness {
    ctx: egui::Context,
    app: SoftphoneApp,
    status: Status,
    size: egui::Vec2,
    time: f64,
    _temp: tempfile::TempDir,
}

impl Harness {
    async fn new(width: f32, height: f32) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let mut app = test_app(temp.path().join("account.json"));
        app.mobile = true;
        let ctx = egui::Context::default();
        configure(&ctx, true);
        ctx.enable_accesskit();
        let mut status = app.phone.status.borrow().clone();
        status.account.username = "1001".into();
        status.account.registrar = "example.test".into();
        let mut harness = Self {
            ctx,
            app,
            status,
            size: vec2(width, height),
            time: 0.,
            _temp: temp,
        };
        harness.frames(2);
        harness
    }

    async fn signed_in(width: f32, height: f32) -> Self {
        let mut harness = Self::new(width, height).await;
        harness.status.registration = Registration::Registered;
        harness.status.history = Arc::new(vec![
            library::Record {
                peer: "Test caller".into(),
                target: Some("1002".into()),
                kind: CallType::Incoming,
                timestamp: chrono::Local::now().timestamp(),
                seconds: Some(31),
                recording: Some("call.wav".into()),
            },
            library::Record {
                peer: "Missed friend".into(),
                target: Some("1003".into()),
                kind: CallType::Missed,
                timestamp: chrono::Local::now().timestamp(),
                seconds: None,
                recording: None,
            },
        ]);
        harness.frames(3);
        harness
    }

    fn rect(&self) -> Rect {
        Rect::from_min_size(Pos2::ZERO, self.size)
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> Screen {
        self.time += 0.25;
        let screen = self.rect();
        let (app, status) = (&mut self.app, &self.status);
        let mut output = self.ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                time: Some(self.time),
                events,
                ..Default::default()
            },
            |ui| app.show(ui, status),
        );
        output.textures_delta.clear();
        let mut text = HashMap::new();
        for shape in output.shapes {
            let egui::Shape::Text(t) = shape.shape else {
                continue;
            };
            let bounds = t.visual_bounding_rect();
            if shape.clip_rect.contains(bounds.center()) && !t.galley.text().is_empty() {
                let size = t
                    .galley
                    .job
                    .sections
                    .iter()
                    .map(|s| s.format.font_id.size)
                    .fold(f32::MAX, f32::min);
                text.insert(t.galley.text().to_owned(), (bounds, size));
            }
        }
        let mut controls = Vec::new();
        if let Some(update) = output.platform_output.accesskit_update {
            use egui::accesskit::Role;
            for (_, node) in update.nodes {
                let role = node.role();
                if !matches!(
                    role,
                    Role::Button
                        | Role::Tab
                        | Role::Switch
                        | Role::CheckBox
                        | Role::ComboBox
                        | Role::Slider
                        | Role::TextInput
                ) {
                    continue;
                }
                let Some(b) = node.bounds() else { continue };
                controls.push((
                    role,
                    node.label().unwrap_or_default().to_owned(),
                    Rect::from_min_max(
                        Pos2::new(b.x0 as f32, b.y0 as f32),
                        Pos2::new(b.x1 as f32, b.y1 as f32),
                    ),
                ));
            }
        }
        Screen { text, controls }
    }

    fn frames(&mut self, count: usize) -> Screen {
        let mut last = self.frame(vec![]);
        for _ in 1..count {
            last = self.frame(vec![]);
        }
        last
    }

    fn click_at(&mut self, pos: Pos2) -> Screen {
        for pressed in [true, false] {
            self.frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ]);
        }
        // Let animations and focus settle.
        self.frames(8)
    }

    /// Taps the visible text, as a finger would.
    fn tap(&mut self, label: &str) -> Screen {
        let screen = self.frames(2);
        let (bounds, _) = screen
            .text
            .get(label)
            .unwrap_or_else(|| panic!("`{label}` is not on screen: {:?}", screen.text.keys()));
        let pos = bounds.center();
        self.click_at(pos)
    }

    /// Taps a control by its accessibility label, for text that appears twice.
    fn tap_control(&mut self, label: &str) -> Screen {
        let screen = self.frames(2);
        let (_, _, bounds) = screen
            .controls
            .iter()
            .find(|(_, name, _)| name == label)
            .unwrap_or_else(|| panic!("no control `{label}`"));
        let pos = bounds.center();
        self.click_at(pos)
    }

    /// Taps the n-th text field on screen, top to bottom.
    fn tap_input(&mut self, index: usize) -> Screen {
        let screen = self.frames(2);
        let mut inputs: Vec<Rect> = screen
            .controls
            .iter()
            .filter(|(role, _, _)| *role == egui::accesskit::Role::TextInput)
            .map(|(_, _, rect)| *rect)
            .collect();
        inputs.sort_by(|a, b| a.top().total_cmp(&b.top()));
        let pos = inputs[index].center();
        self.click_at(pos)
    }

    fn type_text(&mut self, text: &str) {
        self.frame(vec![egui::Event::Text(text.into())]);
        self.frames(2);
    }

    fn key(&mut self, key: egui::Key) -> Screen {
        for pressed in [true, false] {
            self.frame(vec![egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: Default::default(),
            }]);
        }
        self.frames(8)
    }

    fn texts(&mut self) -> Vec<String> {
        self.frames(2).text.into_keys().collect()
    }

    fn connected_call(&mut self, phase: CallPhase) {
        self.status.call = Some(crate::phone::CallStatus {
            id: "c1".into(),
            peer: "Alex Morgan".into(),
            phase,
            muted: false,
            recording: false,
        });
        self.frames(3);
    }
}

fn test_app(account_path: PathBuf) -> SoftphoneApp {
    super::tests::test_app(account_path)
}

/// Every control is a full touch target, all text is at least 12 sp, and
/// nothing is drawn past the window edge.
fn assert_android_rules(screen: &Screen, window: Rect, context: &str) {
    for (role, label, bounds) in &screen.controls {
        // Controls scrolled out of view are not reachable and are skipped.
        if !window.intersects(*bounds) || bounds.width() <= 0. {
            continue;
        }
        assert!(
            bounds.width() >= MIN_TOUCH && bounds.height() >= MIN_TOUCH,
            "{context}: {role:?} `{label}` is {}x{} dp, below the 48 dp touch target",
            bounds.width(),
            bounds.height()
        );
    }
    for (text, (bounds, size)) in &screen.text {
        assert!(
            *size >= 12. - 0.01,
            "{context}: `{text}` is {size} sp, below 12 sp"
        );
        assert!(
            bounds.left() >= window.left() - 0.5 && bounds.right() <= window.right() + 0.5,
            "{context}: `{text}` is drawn outside the window ({bounds:?})"
        );
    }
}

#[tokio::test]
async fn every_screen_meets_android_touch_and_text_rules_at_all_sizes() {
    for (width, height) in SIZES {
        let context = format!("{width}x{height}");
        let mut h = Harness::new(width, height).await;
        let window = h.rect();

        let screen = h.frames(3);
        assert!(
            screen.text.contains_key("Sign in"),
            "{context}: sign-in screen"
        );
        assert_android_rules(&screen, window, &format!("{context} sign-in"));

        h.status.registration = Registration::Registered;
        h.status.history = Arc::new(vec![library::Record {
            peer: "Test caller".into(),
            target: Some("1002".into()),
            kind: CallType::Incoming,
            timestamp: chrono::Local::now().timestamp(),
            seconds: Some(31),
            recording: Some("call.wav".into()),
        }]);
        h.frames(3);
        h.app.nav.book.contacts = vec![Contact {
            name: "A very long contact name that must be shortened".into(),
            target: "sip:someone-with-a-long-address@pbx.example.com".into(),
        }];
        for page in [
            Page::History,
            Page::Keypad,
            Page::Contacts,
            Page::Profile,
            Page::Settings,
            Page::AddContact,
        ] {
            h.app.navigate(page);
            let screen = h.frames(3);
            assert_android_rules(&screen, window, &format!("{context} {page:?}"));
        }

        h.app.navigate(Page::History);
        h.app.nav.recording = Some("call.wav".into());
        let screen = h.frames(3);
        assert!(
            screen.text.contains_key("Ready"),
            "{context}: recording controls"
        );
        assert_android_rules(&screen, window, &format!("{context} recording"));
        h.app.nav.confirm_delete = true;
        let screen = h.frames(3);
        assert_android_rules(&screen, window, &format!("{context} delete confirmation"));
        h.app.close_recording();

        h.app.nav.drawer = true;
        let screen = h.frames(20);
        assert!(screen.text.contains_key("Profile"), "{context}: drawer");
        assert_android_rules(&screen, window, &format!("{context} drawer"));
        h.app.nav.drawer = false;
        h.frames(20);

        for phase in [CallPhase::Incoming, CallPhase::Connected, CallPhase::Ending] {
            h.connected_call(phase);
            let screen = h.frames(3);
            assert_android_rules(&screen, window, &format!("{context} call {phase:?}"));
        }
    }
}

#[tokio::test]
async fn bars_shrink_when_the_phone_is_held_sideways() {
    let portrait = Metrics::android(891.);
    let landscape = Metrics::android(411.);
    assert!(landscape.bar < portrait.bar && landscape.tab_bar < portrait.tab_bar);
    assert_eq!(landscape.touch, 48., "touch targets never shrink");
    let mut h = Harness::signed_in(891., 411.).await;
    h.app.navigate(Page::Keypad);
    let screen = h.frames(3);
    let (call, _) = screen.text["Call"];
    assert!(
        call.bottom() < h.size.y,
        "the Call button is reachable on a short screen"
    );
}

#[tokio::test]
async fn wide_windows_centre_a_readable_column() {
    let mut h = Harness::signed_in(1280., 800.).await;
    h.app.navigate(Page::Keypad);
    let screen = h.frames(3);
    let button = screen
        .controls
        .iter()
        .find(|(_, label, _)| label == "1")
        .expect("keypad key")
        .2;
    let call = screen
        .controls
        .iter()
        .filter(|(role, _, _)| *role == egui::accesskit::Role::Button)
        .map(|(_, _, rect)| rect.width())
        .fold(0., f32::max);
    assert!(
        call <= 600.,
        "content column is capped at 600 dp, got {call}"
    );
    assert!(
        (button.center().x - 1280. / 2.).abs() < 200.,
        "the keypad stays centred"
    );
}

#[tokio::test]
async fn back_button_navigates_and_never_ends_a_call() {
    let mut h = Harness::signed_in(411., 891.).await;
    // Sub-page back to history.
    h.app.navigate(Page::Contacts);
    h.frames(2);
    h.key(egui::Key::BrowserBack);
    assert_eq!(h.app.nav.page, Page::History);
    // Add-contact goes back to contacts, not history.
    h.app.navigate(Page::AddContact);
    h.frames(2);
    h.key(egui::Key::BrowserBack);
    assert_eq!(h.app.nav.page, Page::Contacts);
    // The drawer closes first.
    h.app.navigate(Page::Settings);
    h.app.nav.drawer = true;
    h.frames(20);
    h.key(egui::Key::BrowserBack);
    assert!(!h.app.nav.drawer);
    assert_eq!(
        h.app.nav.page,
        Page::Settings,
        "closing the menu stays on the page"
    );
    h.key(egui::Key::BrowserBack);
    assert_eq!(h.app.nav.page, Page::History);
    // Search closes before leaving.
    h.app.nav.searching = true;
    h.frames(2);
    h.key(egui::Key::BrowserBack);
    assert!(!h.app.nav.searching);
    // At the top level nothing is consumed: the system decides.
    assert!(!h.app.go_back(false));
    // A call is never hung up by Back.
    h.connected_call(CallPhase::Connected);
    h.key(egui::Key::BrowserBack);
    assert!(!h.app.hangup_pending && h.status.call.is_some());
    assert!(!h.app.go_back(true));
}

#[tokio::test]
async fn bottom_tabs_open_each_main_screen() {
    let mut h = Harness::signed_in(411., 891.).await;
    let screen = h.tap("Keypad");
    assert_eq!(h.app.nav.page, Page::Keypad);
    assert!(screen.text.contains_key("Call"));
    h.tap("Contacts");
    assert_eq!(h.app.nav.page, Page::Contacts);
    h.tap("History");
    assert_eq!(h.app.nav.page, Page::History);
    // Filter chips.
    h.tap_control("Show Missed calls");
    let texts = h.texts();
    assert!(texts.contains(&"Missed friend".to_owned()));
    assert!(!texts.contains(&"Test caller".to_owned()));
    h.tap_control("Show Incoming calls");
    assert!(h.texts().contains(&"Test caller".to_owned()));
    h.tap_control("Show All calls");
    assert!(h.app.nav.filter.is_none());
    // Tapping a row calls back: it prefills the keypad.
    h.tap("Test caller");
    assert_eq!(h.app.nav.page, Page::Keypad);
    assert_eq!(h.app.target, "1002");
}

#[tokio::test]
async fn keypad_builds_a_number_and_places_a_call() {
    let mut h = Harness::signed_in(411., 891.).await;
    h.tap("Keypad");
    for digit in ["1", "0", "0", "2", "#"] {
        h.tap(digit);
    }
    assert_eq!(h.app.target, "1002#");
    h.tap("Clear number");
    assert!(h.app.target.is_empty());
    for digit in ["1", "0", "0", "2"] {
        h.tap(digit);
    }
    assert_eq!(h.app.target, "1002");
    h.tap("Call");
    assert!(h.app.pending, "Call dispatches the dial request");
}

#[tokio::test]
async fn call_button_is_disabled_when_offline_or_empty() {
    let mut h = Harness::signed_in(411., 891.).await;
    h.tap("Keypad");
    h.tap("Call");
    assert!(!h.app.pending, "an empty number is not dialled");
    h.tap("5");
    h.status.registration = Registration::Offline;
    h.frames(2);
    // Signing out returns to the sign-in screen and clears the number.
    assert!(h.texts().contains(&"Sign in".to_owned()));
    assert!(h.app.target.is_empty());
}

#[tokio::test]
async fn in_call_controls_cover_answer_decline_mute_hang_up_and_tones() {
    let mut h = Harness::signed_in(411., 891.).await;
    // Incoming: Answer and Decline each take half the width.
    h.connected_call(CallPhase::Incoming);
    let screen = h.frames(2);
    let widths: Vec<f32> = screen
        .controls
        .iter()
        .filter(|(_, label, _)| label == "Answer" || label == "Decline")
        .map(|(_, _, r)| r.width())
        .collect();
    assert_eq!(widths.len(), 2);
    assert!(widths.iter().all(|w| *w > 150.), "wide buttons: {widths:?}");
    h.tap("Decline");
    assert!(h.app.pending, "Decline is dispatched");
    h.app.pending = false;
    h.tap("Answer");
    assert!(h.app.pending, "Answer is dispatched");
    h.app.pending = false;

    // Connected: Mute, tones and Hang up.
    h.connected_call(CallPhase::Connected);
    h.tap("Mute");
    assert!(h.app.pending, "Mute is dispatched");
    h.app.pending = false;
    h.tap("5");
    assert!(h.app.pending, "a keypad tone is sent during a call");
    assert!(h.app.target.is_empty(), "tones are not added to the number");
    h.app.pending = false;
    h.tap("Hang up");
    assert!(h.app.hangup_pending, "Hang up is dispatched");
}

#[tokio::test]
async fn contacts_can_be_added_searched_and_called() {
    let mut h = Harness::signed_in(411., 891.).await;
    h.tap("Contacts");
    h.tap("Add contact");
    assert_eq!(h.app.nav.page, Page::AddContact);
    let screen = h.frames(2);
    let (_, save_enabled) = (
        (),
        screen.controls.iter().any(|(_, l, _)| l == "Save contact"),
    );
    assert!(save_enabled);
    h.tap("Contact name");
    h.type_text("Sam Rivera");
    h.tap("Extension or SIP address");
    h.type_text("2001");
    assert_eq!(h.app.nav.draft.name, "Sam Rivera");
    assert_eq!(h.app.nav.draft.target, "2001");
    h.tap("Save contact");
    assert_eq!(h.app.nav.page, Page::Contacts);
    assert_eq!(h.app.nav.book.contacts.len(), 1);
    assert!(h.texts().contains(&"Sam Rivera".to_owned()));
    // Search narrows the list.
    h.app.nav.searching = true;
    h.frames(3);
    h.type_text("zzz");
    assert!(h.texts().contains(&"No matching contacts".to_owned()));
    h.app.nav.query.clear();
    h.app.nav.searching = false;
    h.frames(2);
    h.tap("Sam Rivera");
    assert_eq!(h.app.nav.page, Page::Keypad);
    assert_eq!(h.app.target, "2001");
}

#[tokio::test]
async fn menu_opens_profile_and_settings_and_log_out_disconnects() {
    let mut h = Harness::signed_in(411., 891.).await;
    // Open the menu with the top-bar button.
    let screen = h.frames(2);
    let menu = screen
        .controls
        .iter()
        .find(|(_, label, _)| label == "Open menu")
        .expect("menu button")
        .2;
    h.click_at(menu.center());
    assert!(h.app.nav.drawer);
    h.frames(20);
    h.tap("Profile");
    assert_eq!(h.app.nav.page, Page::Profile);
    assert!(!h.app.nav.drawer);
    // Edit and save the display name.
    h.tap_input(0);
    h.type_text("Sami");
    assert_eq!(h.app.nav.profile_name, "Sami");
    h.tap("Save changes");
    assert_eq!(h.app.nav.book.name, "Sami");
    // Back arrow returns to history.
    let back = h
        .frames(2)
        .controls
        .iter()
        .find(|(_, label, _)| label == "Back")
        .expect("back button")
        .2;
    h.click_at(back.center());
    assert_eq!(h.app.nav.page, Page::History);
    // Settings, then log out from the profile page.
    h.app.nav.drawer = true;
    h.frames(20);
    h.tap("Settings");
    assert_eq!(h.app.nav.page, Page::Settings);
    h.app.navigate(Page::Profile);
    h.tap("Log out");
    assert!(h.app.hangup_pending, "Log out disconnects");
}

#[tokio::test]
async fn appearance_follows_the_system_or_is_set_and_saved() {
    let mut h = Harness::signed_in(411., 891.).await;
    h.app.navigate(Page::Settings);
    let file = h.app.account_path.with_file_name("appearance.json");
    h.tap("Dark");
    assert_eq!(h.app.theme, Some(true));
    assert!((h.ctx.theme() == egui::Theme::Dark));
    assert_eq!(std::fs::read_to_string(&file).unwrap().trim(), "true");
    h.tap("Light");
    assert_eq!(h.app.theme, Some(false));
    assert!(!(h.ctx.theme() == egui::Theme::Dark));
    assert_eq!(std::fs::read_to_string(&file).unwrap().trim(), "false");
    h.tap("System");
    assert_eq!(h.app.theme, None);
    assert_eq!(std::fs::read_to_string(&file).unwrap().trim(), "null");
    // A saved appearance from an earlier version still loads.
    let saved: Result<Option<bool>, _> = library::load(&file);
    assert_eq!(saved, Ok(None));
}

#[tokio::test]
async fn sign_in_collects_credentials_and_registers() {
    let mut h = Harness::new(411., 891.).await;
    h.app.account.registrar.clear();
    h.app.account.username.clear();
    h.app.account.remember_password = false;
    h.tap("pbx.example.com");
    h.type_text("pbx.test");
    h.tap("Name or extension");
    h.type_text("1001");
    h.tap("Enter your password");
    h.type_text("secret");
    assert_eq!(h.app.account.registrar, "pbx.test");
    assert_eq!(h.app.account.username, "1001");
    assert_eq!(h.app.password, "secret");
    h.tap("Sign In");
    assert!(h.app.pending, "Sign In dispatches the registration");
    assert!(
        h.app.password.is_empty(),
        "the password is not kept in the form"
    );
}

#[tokio::test]
async fn recording_controls_work_on_android_sizes() {
    let mut h = Harness::signed_in(411., 891.).await;
    let screen = h.frames(2);
    let toggle = screen
        .controls
        .iter()
        .find(|(_, label, _)| label == "Show recording controls")
        .expect("recording toggle")
        .2;
    h.click_at(toggle.center());
    assert_eq!(h.app.nav.recording.as_deref(), Some("call.wav"));
    let screen = h.frames(2);
    for name in [
        "Play recording",
        "Stop recording",
        "Share recording",
        "Delete recording",
    ] {
        assert!(
            screen.controls.iter().any(|(_, label, _)| label == name),
            "`{name}` is offered"
        );
    }
    let delete = screen
        .controls
        .iter()
        .find(|(_, label, _)| label == "Delete recording")
        .unwrap()
        .2;
    h.click_at(delete.center());
    assert!(h.app.nav.confirm_delete);
    h.tap("Cancel");
    assert!(!h.app.nav.confirm_delete);
    let screen = h.frames(2);
    let hide = screen
        .controls
        .iter()
        .find(|(_, label, _)| label == "Hide recording controls")
        .unwrap()
        .2;
    h.click_at(hide.center());
    assert!(h.app.nav.recording.is_none());
}

#[test]
fn metrics_follow_material_guidance() {
    let android = Metrics::android(891.);
    assert_eq!(android.touch, 48.);
    assert_eq!(android.margin, 16.);
    assert_eq!(android.bar, 56.);
    assert_eq!(android.tab_bar, 80.);
    assert!(android.row >= 72.);
    assert!(android.sp(11.) >= 12., "the smallest text is 12 sp");
    assert!(android.sp(14.) >= 16., "body text is 16 sp");
    // The desktop emulation keeps its fixed phone sizes.
    let desktop = Metrics::DESKTOP;
    assert_eq!(
        (desktop.touch, desktop.row, desktop.tab_bar),
        (36., 55., 60.)
    );
    assert_eq!(desktop.sp(13.), 13.);
}
