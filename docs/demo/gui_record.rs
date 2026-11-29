// ── The recorder of the GUI video (docs/demo/gui.sh) ──
// Appended to a copy of `src/gui/window_test.rs`, never to the checkout: it
// needs the window's private glue. It plays a tape on the real window, drawn
// off screen under a pointer of its own, and pipes each frame to ffmpeg.
#[test]
#[ignore]
fn record_demo() {
    demo::record();
}

mod demo {
    use std::io::Write;
    use std::ops::ControlFlow;
    use std::process::{Child, Command, Stdio};
    use std::time::Instant;

    use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
    use slint::platform::{Platform, PointerEventButton, WindowAdapter, WindowEvent};
    use slint::{LogicalPosition, PhysicalSize, PlatformError, Rgb8Pixel};

    use i_slint_backend_testing::{ElementHandle, ElementQuery};
    use i_slint_core::accessibility::AccessibleStringProperty;
    use i_slint_core::item_tree::ItemRc;
    use i_slint_core::window::WindowInner;

    use super::*;

    const FPS: f64 = 30.0;
    /// The video, the window in it, and how much larger than life it is drawn.
    const CANVAS: (usize, usize) = (1920, 1080);
    const WINDOW: (usize, usize) = (1800, 990);
    const ORIGIN: (usize, usize) = (60, 18);
    const SCALE: f32 = 1.5;
    const RADIUS: f32 = 14.0;
    const BACKDROP: [f32; 3] = [30.0, 30.0, 46.0];
    const MARK: [f32; 3] = [249.0, 226.0, 175.0];
    /// What the wheel scrolls in a second.
    const WHEEL: f32 = 180.0;

    struct Stage {
        window: Rc<MinimalSoftwareWindow>,
        clock: Rc<Cell<Duration>>,
    }

    impl Platform for Stage {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
            Ok(self.window.clone())
        }

        // A frame of the video is a thirtieth of a second, however long it
        // took to draw.
        fn duration_since_start(&self) -> Duration {
            self.clock.get()
        }
    }

    /// The pointer, as coverage of its edge and of its body.
    struct Sprite {
        w: usize,
        h: usize,
        /// The pixel of the canvas its first one goes on, from the pointer.
        hot: f32,
        edge: Vec<f32>,
        body: Vec<f32>,
    }

    fn arrow() -> Sprite {
        const OUTLINE: [(f32, f32); 7] = [
            (0.0, 0.0),
            (0.0, 16.5),
            (4.0, 12.8),
            (6.6, 19.0),
            (9.0, 18.0),
            (6.4, 11.9),
            (11.6, 11.9),
        ];
        let (k, hot, rim) = (2.1, 4.0, 1.7);
        let points: Vec<(f32, f32)> = OUTLINE
            .iter()
            .map(|(x, y)| (x * k + hot, y * k + hot))
            .collect();
        let (w, h) = (34, 50);
        let (mut edge, mut body) = (vec![0.0; w * h], vec![0.0; w * h]);
        for y in 0..h {
            for x in 0..w {
                for sample in 0..16 {
                    let p = (
                        x as f32 + (sample % 4) as f32 / 4.0 + 0.125,
                        y as f32 + (sample / 4) as f32 / 4.0 + 0.125,
                    );
                    let (mut inside, mut near) = (false, f32::MAX);
                    for i in 0..points.len() {
                        let (a, b) = (points[i], points[(i + 1) % points.len()]);
                        if (a.1 > p.1) != (b.1 > p.1)
                            && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0
                        {
                            inside = !inside;
                        }
                        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                        let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy))
                            .clamp(0.0, 1.0);
                        near = near.min(
                            ((p.0 - a.0 - t * dx).powi(2) + (p.1 - a.1 - t * dy).powi(2)).sqrt(),
                        );
                    }
                    if inside {
                        body[y * w + x] += 1.0 / 16.0;
                    } else if near < rim {
                        edge[y * w + x] += 1.0 / 16.0;
                    }
                }
            }
        }
        Sprite {
            w,
            h,
            hot,
            edge,
            body,
        }
    }

    /// How far `x`, `y` of the canvas is outside the window, whose corners
    /// are rounded; negative inside it.
    fn outside(x: f32, y: f32) -> f32 {
        let half = (WINDOW.0 as f32 / 2.0, WINDOW.1 as f32 / 2.0);
        let dx = (x - ORIGIN.0 as f32 - half.0).abs() - half.0 + RADIUS;
        let dy = (y - ORIGIN.1 as f32 - half.1).abs() - half.1 + RADIUS;
        dx.max(dy).min(0.0) + (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() - RADIUS
    }

    /// The backdrop, with the shadow the window casts on it.
    fn backdrop() -> Vec<u8> {
        let mut pixels = Vec::with_capacity(CANVAS.0 * CANVAS.1 * 3);
        for y in 0..CANVAS.1 {
            for x in 0..CANVAS.0 {
                let far = outside(x as f32 + 0.5, y as f32 + 0.5 - 10.0);
                let shade = 0.6 * (1.0 - (far / 44.0).clamp(0.0, 1.0)).powi(2);
                pixels.extend(BACKDROP.map(|c| (c * (1.0 - shade)) as u8));
            }
        }
        pixels
    }

    struct Recorder {
        stage: Rc<MinimalSoftwareWindow>,
        gui: Rc<Gui>,
        clock: Rc<Cell<Duration>>,
        began: Instant,
        frames: u64,
        /// The video's frames go to it; without one only the shots are
        /// drawn, to try a tape out.
        encoder: Option<Child>,
        shots: Option<String>,
        repo: String,
        pixels: Vec<Rgb8Pixel>,
        backdrop: Vec<u8>,
        canvas: Vec<u8>,
        arrow: Sprite,
        /// Where the pointer is, of the window, and whether its button is
        /// down.
        pointer: (f32, f32),
        held: bool,
        /// Where a button went down, and at which frame.
        clicks: Vec<(f32, f32, u64)>,
        captions: Vec<(f64, String)>,
    }

    impl Recorder {
        fn window(&self) -> AppWindow {
            self.gui.window.upgrade().unwrap()
        }

        fn send(&self, event: WindowEvent) {
            self.window().window().dispatch_event(event);
        }

        fn frame(&mut self) {
            self.clock
                .set(self.clock.get() + Duration::from_secs_f64(1.0 / FPS));
            slint::platform::update_timers_and_animations();
            let changed = self.gui.state.borrow_mut().tick();
            if changed {
                self.gui.sync();
            }
            self.frames += 1;
            if self.encoder.is_none() {
                return;
            }
            self.draw();
            let pipe = self.encoder.as_mut().unwrap().stdin.as_mut().unwrap();
            pipe.write_all(&self.canvas)
                .expect("ffmpeg takes the frame");
            // Commands run in real time: the video goes no faster.
            let due = self.began + Duration::from_secs_f64(self.frames as f64 / FPS);
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
        }

        fn rest(&mut self, ms: f64) {
            for _ in 0..((ms / 1000.0 * FPS).round() as u64).max(1) {
                self.frame();
            }
        }

        /// The window on the backdrop, under the pointer.
        fn draw(&mut self) {
            let (w, h) = WINDOW;
            self.stage.draw_if_needed(|renderer| {
                renderer.render(&mut self.pixels, w);
            });
            self.canvas.copy_from_slice(&self.backdrop);
            // SAFETY: an `Rgb8Pixel` is its three bytes, in rgb24's order.
            let bytes =
                unsafe { std::slice::from_raw_parts(self.pixels.as_ptr().cast::<u8>(), w * h * 3) };
            for y in 0..h {
                let to = ((ORIGIN.1 + y) * CANVAS.0 + ORIGIN.0) * 3;
                self.canvas[to..to + w * 3].copy_from_slice(&bytes[y * w * 3..(y + 1) * w * 3]);
            }
            let r = RADIUS as usize + 1;
            for (cx, cy) in [(0, 0), (w - r, 0), (0, h - r), (w - r, h - r)] {
                for y in cy..cy + r {
                    for x in cx..cx + r {
                        let (x, y) = (ORIGIN.0 + x, ORIGIN.1 + y);
                        let cut = (outside(x as f32 + 0.5, y as f32 + 0.5) + 0.5).clamp(0.0, 1.0);
                        let under = self.under(x, y);
                        self.blend(x, y, under, cut);
                    }
                }
            }
            let at =
                |(x, y): (f32, f32)| (ORIGIN.0 as f32 + x * SCALE, ORIGIN.1 as f32 + y * SCALE);
            let rings: Vec<(f32, f32, f32, f32)> = self
                .clicks
                .iter()
                .map(|&(x, y, frame)| (x, y, (self.frames - frame) as f32))
                .filter(|&(.., age)| age < 14.0)
                .map(|(x, y, age)| (x, y, 9.0 + age * 2.4, 0.7 * (1.0 - age / 14.0)))
                .chain(
                    self.held
                        .then_some((self.pointer.0, self.pointer.1, 15.0, 0.55)),
                )
                .collect();
            for (x, y, radius, strength) in rings {
                let (cx, cy) = at((x, y));
                let reach = radius as i32 + 4;
                for dy in -reach..=reach {
                    for dx in -reach..=reach {
                        let far = ((dx * dx + dy * dy) as f32).sqrt();
                        let cover = (2.2 - (far - radius).abs()).clamp(0.0, 1.0) * strength;
                        self.blend_at(cx as i32 + dx, cy as i32 + dy, MARK, cover);
                    }
                }
            }
            let (cx, cy) = at(self.pointer);
            let (cx, cy) = ((cx - self.arrow.hot) as i32, (cy - self.arrow.hot) as i32);
            for y in 0..self.arrow.h {
                for x in 0..self.arrow.w {
                    let (edge, body) = (
                        self.arrow.edge[y * self.arrow.w + x],
                        self.arrow.body[y * self.arrow.w + x],
                    );
                    self.blend_at(cx + x as i32, cy + y as i32, [17.0, 17.0, 27.0], edge);
                    self.blend_at(cx + x as i32, cy + y as i32, [255.0; 3], body);
                }
            }
        }

        fn under(&self, x: usize, y: usize) -> [f32; 3] {
            let i = (y * CANVAS.0 + x) * 3;
            [0, 1, 2].map(|c| self.backdrop[i + c] as f32)
        }

        fn blend(&mut self, x: usize, y: usize, color: [f32; 3], cover: f32) {
            let i = (y * CANVAS.0 + x) * 3;
            for c in 0..3 {
                let was = self.canvas[i + c] as f32;
                self.canvas[i + c] = (was + (color[c] - was) * cover) as u8;
            }
        }

        fn blend_at(&mut self, x: i32, y: i32, color: [f32; 3], cover: f32) {
            if cover > 0.0 && x >= 0 && y >= 0 && (x as usize) < CANVAS.0 && (y as usize) < CANVAS.1
            {
                self.blend(x as usize, y as usize, color, cover);
            }
        }

        /// Where a step points: `x,y` of the window, or something named,
        /// `+x,y` from it at need.
        fn spot(&self, target: &str) -> (f32, f32) {
            let pair = |text: &str| {
                let (x, y) = text.split_once(',')?;
                Some((x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?))
            };
            if let Some(at) = pair(target) {
                return at;
            }
            match target
                .rsplit_once('+')
                .and_then(|(name, by)| Some((name, pair(by)?)))
            {
                Some((name, by)) => {
                    let at = self.named(name);
                    (at.0 + by.0, at.1 + by.1)
                }
                None => self.named(target),
            }
        }

        /// Where a named thing shows: `text:` what reads so, the topmost,
        /// `has:` what reads so in part, `menu:` an entry of the open menu
        /// or list; `card:` and `tag:` the line of the board reading so, a
        /// card in part, and `fold:` its chevron; `file:` a local change,
        /// `chip:` a file of an open card.
        fn named(&self, target: &str) -> (f32, f32) {
            let (kind, name) = target.split_once(':').unwrap_or((target, ""));
            let window = self.window();
            let within =
                |scope: &'static str| ElementHandle::find_by_element_type_name(&window, scope);
            let found = match kind {
                "text" | "has" => ElementQuery::from_root(&window)
                    .match_predicate(reads(name, kind == "text"))
                    .find_all()
                    .last()
                    .map(middle),
                "menu" => in_popup(&window, name),
                "card" | "tag" | "fold" => within("Line")
                    .find(|line| {
                        let text = reads(name, kind == "tag");
                        line.query_descendants()
                            .match_predicate(text)
                            .find_first()
                            .is_some()
                    })
                    .and_then(|line| {
                        if kind == "fold" {
                            let fold = line.query_descendants().match_inherits("Fold");
                            return fold.find_first().as_ref().map(middle);
                        }
                        let (at, size) = (line.absolute_position(), line.size());
                        Some((
                            at.x + (size.width / 3.0).min(96.0),
                            at.y + size.height / 2.0,
                        ))
                    }),
                "file" | "chip" => {
                    let scope = if kind == "file" {
                        "ChangesView"
                    } else {
                        "BoardView"
                    };
                    within(scope).find_map(|pane| {
                        let text = pane.query_descendants().match_predicate(reads(name, false));
                        text.find_first().as_ref().map(middle)
                    })
                }
                _ => panic!("unknown target: {target}"),
            };
            found.unwrap_or_else(|| panic!("nothing in the window for {target}"))
        }

        fn point(&mut self, to: (f32, f32)) {
            self.pointer = to;
            self.send(WindowEvent::PointerMoved {
                position: LogicalPosition::new(to.0, to.1),
            });
        }

        /// Take the pointer there as a hand would: off slowly, and in slowly.
        fn glide(&mut self, to: (f32, f32)) {
            let from = self.pointer;
            let far = ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2)).sqrt() as f64;
            let frames = (((0.3 + far / 1100.0).min(1.0)) * FPS) as u32;
            for i in 1..=frames {
                let t = i as f32 / frames as f32;
                let eased = t * t * (3.0 - 2.0 * t);
                self.point((
                    from.0 + (to.0 - from.0) * eased,
                    from.1 + (to.1 - from.1) * eased,
                ));
                self.frame();
            }
        }

        fn button(&mut self, button: PointerEventButton, down: bool) {
            let position = LogicalPosition::new(self.pointer.0, self.pointer.1);
            if down {
                self.clicks
                    .push((self.pointer.0, self.pointer.1, self.frames));
                self.send(WindowEvent::PointerPressed { position, button });
            } else {
                self.send(WindowEvent::PointerReleased { position, button });
            }
            self.held = down && button == PointerEventButton::Left;
        }

        fn click(&mut self, button: PointerEventButton) {
            self.button(button, true);
            self.rest(90.0);
            self.button(button, false);
            self.frame();
        }

        fn key(&mut self, text: SharedString) {
            self.send(WindowEvent::KeyPressed { text: text.clone() });
            self.send(WindowEvent::KeyReleased { text });
        }

        /// Frames until the window is as `done` says: `what`, for when it
        /// never is.
        fn until(&mut self, what: &str, done: impl Fn(&State) -> bool) {
            let limit = Instant::now() + Duration::from_secs(40);
            while !done(&self.gui.state.borrow()) {
                assert!(Instant::now() < limit, "{what}: never");
                self.frame();
                // With no video to keep pace with, leave the command time.
                if self.encoder.is_none() {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        }

        fn shot(&mut self, name: &str) {
            let Some(shots) = &self.shots else {
                return;
            };
            let path = format!("{shots}/{name}.bmp");
            self.draw();
            let (w, h) = CANVAS;
            let mut out = Vec::with_capacity(54 + w * h * 3);
            out.extend_from_slice(b"BM");
            out.extend_from_slice(&((54 + w * h * 3) as u32).to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&54u32.to_le_bytes());
            out.extend_from_slice(&40u32.to_le_bytes());
            out.extend_from_slice(&(w as i32).to_le_bytes());
            out.extend_from_slice(&(h as i32).to_le_bytes());
            out.extend_from_slice(&1u16.to_le_bytes());
            out.extend_from_slice(&24u16.to_le_bytes());
            out.extend_from_slice(&[0u8; 24]);
            for y in (0..h).rev() {
                for pixel in self.canvas[y * w * 3..(y + 1) * w * 3].chunks(3) {
                    out.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
                }
            }
            std::fs::write(&path, out).unwrap();
            eprintln!("DEMO shot {path}");
        }

        /// What the tape can name, for writing one: the text the window
        /// shows, and the lines of the board.
        fn dump(&self) {
            {
                let state = self.gui.state.borrow();
                eprintln!("DEMO status {:?} busy={}", state.status(), state.busy());
            }
            let shown = ElementQuery::from_root(&self.window()).match_predicate(|element| {
                let line = element.type_name().is_some_and(|name| name == "Line");
                line || element
                    .accessible_label()
                    .is_some_and(|label| !label.is_empty())
            });
            for element in shown.find_all() {
                let (at, size) = (element.absolute_position(), element.size());
                eprintln!(
                    "DEMO {} {:?} at {:.0},{:.0} {:.0}x{:.0}",
                    element.type_name().unwrap_or_default(),
                    element.accessible_label().unwrap_or_default(),
                    at.x,
                    at.y,
                    size.width,
                    size.height
                );
            }
        }

        fn play(&mut self, line: &str) {
            let (step, rest) = line.split_once(' ').unwrap_or((line, ""));
            let rest = rest.trim();
            match step {
                "caption" => self
                    .captions
                    .push((self.frames as f64 / FPS, rest.to_string())),
                "wait" => self.rest(rest.parse().unwrap()),
                "move" => {
                    let to = self.spot(rest);
                    self.glide(to);
                }
                "click" | "rclick" | "dclick" => {
                    let to = self.spot(rest);
                    self.glide(to);
                    self.rest(120.0);
                    let button = match step {
                        "rclick" => PointerEventButton::Right,
                        _ => PointerEventButton::Left,
                    };
                    self.click(button);
                    if step == "dclick" {
                        self.rest(60.0);
                        self.click(button);
                    }
                    self.rest(150.0);
                }
                // A drag: `press` what is dragged, `move` where it goes,
                // then `release`.
                "press" => {
                    let from = self.spot(rest);
                    self.glide(from);
                    self.rest(200.0);
                    self.button(PointerEventButton::Left, true);
                    self.rest(250.0);
                }
                "release" => {
                    self.button(PointerEventButton::Left, false);
                    self.rest(150.0);
                }
                "wheel" => {
                    let (target, turn) = rest.rsplit_once(' ').expect("wheel <target> <dy>");
                    let to = self.spot(target);
                    self.glide(to);
                    // Turned a frame at a time: what scrolls is seen passing.
                    let turn: f32 = turn.parse().unwrap();
                    let frames = ((turn.abs() / WHEEL * FPS as f32).round() as u32).max(1);
                    for _ in 0..frames {
                        self.send(WindowEvent::PointerScrolled {
                            position: LogicalPosition::new(to.0, to.1),
                            delta_x: 0.0,
                            delta_y: turn / frames as f32,
                        });
                        self.frame();
                    }
                    self.rest(100.0);
                }
                "type" => {
                    for c in rest.chars() {
                        self.key(c.to_string().into());
                        self.rest(55.0);
                    }
                }
                "key" | "keydown" | "keyup" => {
                    let text: SharedString = match rest {
                        "enter" => Key::Return.into(),
                        "esc" => Key::Escape.into(),
                        "tab" => Key::Tab.into(),
                        "down" => Key::DownArrow.into(),
                        "up" => Key::UpArrow.into(),
                        "ctrl" => Key::Control.into(),
                        "shift" => Key::Shift.into(),
                        other => other.into(),
                    };
                    match step {
                        "keydown" => self.send(WindowEvent::KeyPressed { text }),
                        "keyup" => self.send(WindowEvent::KeyReleased { text }),
                        _ => self.key(text),
                    }
                    self.rest(100.0);
                }
                // Until the command ended, asked something, or the window
                // read the repository again by itself.
                "idle" => {
                    self.rest(200.0);
                    self.until("idle", |state| !state.busy());
                    self.rest(rest.parse().unwrap_or(700.0));
                }
                "prompt" => self.until("prompt", |state| state.form().is_some()),
                "reread" => {
                    let reads = self.gui.state.borrow().reads();
                    self.until("reread", |state| state.reads() != reads);
                }
                // What happens out of the window, and out of the video.
                "sh" => {
                    let ran = Command::new("bash")
                        .args(["-c", rest])
                        .current_dir(&self.repo)
                        .status()
                        .unwrap();
                    assert!(ran.success(), "{rest} failed");
                }
                "shot" => self.shot(rest),
                "dump" => self.dump(),
                _ => panic!("unknown step: {line}"),
            }
        }
    }

    /// Whether an element shows text reading `name`, or holding it unless
    /// `whole`.
    fn reads(name: &str, whole: bool) -> impl Fn(&ElementHandle) -> bool + 'static {
        let name = name.to_string();
        move |element| {
            let size = element.size();
            let label = element.accessible_label().unwrap_or_default();
            size.width > 0.0
                && size.height > 0.0
                && if whole {
                    label == name.as_str()
                } else {
                    label.contains(name.as_str())
                }
        }
    }

    /// The middle of what reads `name` in the popup open over the window:
    /// the testing API places a popup's elements in the popup, not in the
    /// window.
    fn in_popup(window: &AppWindow, name: &str) -> Option<(f32, f32)> {
        let popup = {
            let popups = WindowInner::from_pub(window.window()).active_popups();
            ItemRc::new_root(popups.last()?.component.clone())
        };
        let entry = popup.visit_descendants(|item| {
            match item.accessible_string_property(AccessibleStringProperty::Label) {
                Some(label) if label == name && item.is_visible() => {
                    ControlFlow::Break(item.clone())
                }
                _ => ControlFlow::Continue(()),
            }
        })?;
        let at = entry.map_to_native_window(entry.geometry().center());
        Some((at.x, at.y))
    }

    fn middle(element: &ElementHandle) -> (f32, f32) {
        let (at, size) = (element.absolute_position(), element.size());
        (at.x + size.width / 2.0, at.y + size.height / 2.0)
    }

    fn stamp(t: f64) -> String {
        format!(
            "{}:{:02}:{:05.2}",
            (t / 3600.0) as u32,
            (t / 60.0) as u32 % 60,
            t % 60.0
        )
    }

    /// The captions as subtitles, each up until the next one.
    fn subtitles(captions: &[(f64, String)], end: f64) -> String {
        let mut text = String::from(
            "[Script Info]\nScriptType: v4.00+\nPlayResX: 1920\nPlayResY: 1080\n\n[V4+ Styles]\n\
             Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, \
             Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, \
             Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
             Style: Caption,Segoe UI Semibold,36,&H00F4D6CD,&H00F4D6CD,&H002E1E1E,&H002E1E1E,\
             0,0,0,0,100,100,0,0,1,0,0,2,60,60,14,1\n\n[Events]\n\
             Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
        );
        for (i, (start, caption)) in captions.iter().enumerate() {
            let until = captions.get(i + 1).map_or(end, |next| next.0);
            if !caption.is_empty() {
                text += &format!(
                    "Dialogue: 0,{},{},Caption,,0,0,0,,{{\\fad(180,180)}}{caption}\n",
                    stamp(*start),
                    stamp(until)
                );
            }
        }
        text
    }

    pub(super) fn record() {
        let var = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        let tape = std::fs::read_to_string(var("LOOM_DEMO_TAPE").expect("LOOM_DEMO_TAPE")).unwrap();
        let repo = var("LOOM_DEMO_REPO").expect("LOOM_DEMO_REPO");
        let raw = var("LOOM_DEMO_RAW");

        let stage = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
        let clock = Rc::new(Cell::new(Duration::ZERO));
        slint::platform::set_platform(Box::new(Stage {
            window: stage.clone(),
            clock: clock.clone(),
        }))
        .unwrap();
        std::env::set_current_dir(&repo).unwrap();
        let state = State::load().unwrap();
        let window = AppWindow::new().unwrap();
        window
            .global::<Theme>()
            .set_mono_family(mono_family().into());
        // As on Windows 11, whose edge and shadow the backdrop stands for.
        window.set_system_edge(true);
        let gui = Gui::new(&window, state);
        gui.connect(&window);
        gui.sync();
        window.show().unwrap();
        window
            .window()
            .dispatch_event(WindowEvent::ScaleFactorChanged {
                scale_factor: SCALE,
            });
        stage.set_size(PhysicalSize::new(WINDOW.0 as u32, WINDOW.1 as u32));
        // Text is typed into an active window only.
        window
            .window()
            .dispatch_event(WindowEvent::WindowActiveChanged(true));

        let mut recorder = Recorder {
            stage,
            gui,
            clock,
            began: Instant::now(),
            frames: 0,
            encoder: None,
            shots: var("LOOM_DEMO_SHOTS"),
            repo,
            pixels: vec![Rgb8Pixel::default(); WINDOW.0 * WINDOW.1],
            backdrop: backdrop(),
            canvas: vec![0; CANVAS.0 * CANVAS.1 * 3],
            arrow: arrow(),
            pointer: (
                WINDOW.0 as f32 / SCALE * 0.62,
                WINDOW.1 as f32 / SCALE * 0.7,
            ),
            held: false,
            clicks: Vec::new(),
            captions: Vec::new(),
        };
        recorder.rest(100.0);
        let at = recorder.pointer;
        recorder.point(at);
        recorder.rest(100.0);
        // From here on every frame is one of the video.
        recorder.encoder = raw.as_ref().map(|raw| {
            Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-y",
                    "-f",
                    "rawvideo",
                    "-pixel_format",
                    "rgb24",
                ])
                .args(["-video_size", &format!("{}x{}", CANVAS.0, CANVAS.1)])
                .args(["-framerate", &FPS.to_string(), "-i", "-"])
                .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "12"])
                .args(["-pix_fmt", "yuv420p", raw])
                .stdin(Stdio::piped())
                .spawn()
                .expect("ffmpeg starts")
        });
        recorder.began = Instant::now();
        recorder.frames = 0;

        for line in tape.lines().map(str::trim) {
            if !line.is_empty() && !line.starts_with('#') {
                recorder.play(line);
            }
        }

        let length = recorder.frames as f64 / FPS;
        if let Some(mut encoder) = recorder.encoder.take() {
            drop(encoder.stdin.take());
            assert!(encoder.wait().unwrap().success(), "ffmpeg failed");
            let captions = var("LOOM_DEMO_CAPTIONS").expect("LOOM_DEMO_CAPTIONS");
            std::fs::write(captions, subtitles(&recorder.captions, length)).unwrap();
        }
        eprintln!("DEMO played {length:.1} s");
    }
}
