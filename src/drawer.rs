//! One swipeable navigation drawer per window. Pass a panel and the main page.
use rune::{Anim, Cx, Drag, El, Live, Phase, Tx, el};
use rune_kit::Kit;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// Viewport width breakpoint of the mobile drawer layout.
pub const PHONE_BREAKPOINT: f32 = 768.0;

/// Drawer flick tuning, in logical pt and seconds.
const DRAWER_FLICK_SPEED: f32 = 150.0;
const DRAWER_FLICK_WINDOW_SECS: f64 = 0.15;
const DRAWER_FLICK_DISTANCE: f32 = 24.0;
const DRAWER_STALE_FLICK_SECS: f64 = 0.1;
const DRAWER_COMMIT: f32 = 1.0 / 3.0;
/// Touches handled in one frame share its clock, so a swipe is never timed as shorter than this.
const DRAWER_MIN_FLICK_SECS: f32 = 1.0 / 60.0;

#[derive(Clone, Copy, Default)]
struct DrawerDragState {
    start_open: bool,
    start_offset: f32,
    last_offset: f32,
    engaged: bool,
    ignored: bool,
}

struct LiveDrawer {
    panel_offset: Live<[f32; 2]>,
    scrim_opacity: Live<f32>,
    excluded_rect: Cell<[f32; 4]>,
    drag_active: Cell<bool>,
    initialized: Cell<bool>,
    last_width: Cell<f32>,
    drag: Cell<DrawerDragState>,
    samples: RefCell<Vec<(f32, f64)>>,
}

impl LiveDrawer {
    fn new() -> Self {
        Self {
            panel_offset: Live::new([0.0, 0.0]),
            scrim_opacity: Live::new(0.0),
            excluded_rect: Cell::new([0.0; 4]),
            drag_active: Cell::new(false),
            initialized: Cell::new(false),
            last_width: Cell::new(0.0),
            drag: Cell::new(DrawerDragState::default()),
            samples: RefCell::new(Vec::new()),
        }
    }

    fn set_rest(&self, open: bool, width: f32, snap: bool) {
        let x = if open { 0.0 } else { -width };
        let opacity = if open { 1.0 } else { 0.0 };
        if snap {
            self.panel_offset.snap([x, 0.0]);
            self.scrim_opacity.snap(opacity);
        } else {
            self.panel_offset.set([x, 0.0]);
            self.scrim_opacity.set(opacity);
        }
    }
}

thread_local! {
    static DRAWERS: RefCell<HashMap<u64, Rc<LiveDrawer>>> = RefCell::new(HashMap::new());
}

fn live_drawer() -> Rc<LiveDrawer> {
    let rt_id = rune::current_runtime_id();
    DRAWERS.with(|map| {
        let mut map = map.borrow_mut();
        if map.len() >= 16 && !map.contains_key(&rt_id) {
            map.retain(|_, v| Rc::strong_count(v) > 1 || v.drag_active.get());
        }
        Rc::clone(
            map.entry(rt_id)
                .or_insert_with(|| Rc::new(LiveDrawer::new())),
        )
    })
}

pub fn excluded_rect_writer() -> impl Fn([f32; 4]) + 'static {
    let slot = live_drawer();
    move |rect| slot.excluded_rect.set(rect)
}

pub fn clear_excluded_rect() {
    live_drawer().excluded_rect.set([0.0; 4]);
}

pub fn is_phone<S: 'static>(cx: &Cx<S>) -> bool {
    cx.window_size().0 < PHONE_BREAKPOINT
}

pub fn mobile_drawer_width(viewport_w: f32) -> f32 {
    (viewport_w * 0.85)
        .clamp(240.0, 384.0)
        .min(viewport_w.max(1.0))
}

/// Velocity in pt/s over the last `DRAWER_FLICK_WINDOW_SECS` of `(offset, at)` samples. A change
/// of direction that then travels `DRAWER_FLICK_DISTANCE` is the flick, so only it is measured; a
/// shorter one is the finger recoiling as it lifts and counts as part of the swipe before it.
fn drawer_flick_speed(samples: &[(f32, f64)], end_at: f64) -> f32 {
    let Some(&(last_offset, last_at)) = samples.last() else {
        return 0.0;
    };
    if samples.len() < 2 || end_at - last_at > DRAWER_STALE_FLICK_SECS {
        return 0.0;
    }
    let mut window_start = samples.len() - 1;
    let mut turn = None;
    let mut dir = 0.0;
    for i in (0..samples.len() - 1).rev() {
        if last_at - samples[i].1 > DRAWER_FLICK_WINDOW_SECS {
            break;
        }
        let step = samples[i + 1].0 - samples[i].0;
        if turn.is_none() && step.abs() > 2.0 {
            if dir != 0.0 && step.signum() != dir {
                turn = Some(i + 1);
            }
            dir = step.signum();
        }
        window_start = i;
    }
    let first = turn
        .filter(|&at| (last_offset - samples[at].0).abs() >= DRAWER_FLICK_DISTANCE)
        .unwrap_or(window_start);
    let dt = ((last_at - samples[first].1) as f32).max(DRAWER_MIN_FLICK_SECS);
    (last_offset - samples[first].0) / dt
}

fn rect_contains(r: [f32; 4], x: f32, y: f32) -> bool {
    r[2] > 0.0 && r[3] > 0.0 && x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]
}

pub trait DrawerHost: 'static {
    fn drawer_open(&self) -> bool;
    fn set_drawer_open(&mut self, open: bool);
    fn drawer_mounted(&mut self) {}
}

/// Reset gesture tracking when switching to a permanent sidebar.
pub fn reset_drawer() {
    let slot = live_drawer();
    slot.initialized.set(false);
    slot.drag_active.set(false);
}

pub fn mobile_drawer<S: DrawerHost>(
    s: &S,
    k: &Kit,
    cx: &Cx<S>,
    label: &'static str,
    gestures: bool,
    right_pane: El,
    panel: El,
) -> El {
    let slot = live_drawer();
    let (vw, _) = cx.window_size();
    let drawer_w = mobile_drawer_width(vw);
    let reduced = cx.is_reduced_motion();
    let anim: Anim = if reduced {
        Anim::INSTANT
    } else {
        k.motion.disclosure.into()
    };

    if !slot.drag_active.get() {
        let width_changed_while_closed =
            (slot.last_width.get() - drawer_w).abs() > 0.5 && !s.drawer_open();
        let snap = reduced || !slot.initialized.get() || width_changed_while_closed;
        slot.set_rest(s.drawer_open(), drawer_w, snap);
        slot.initialized.set(true);
        slot.last_width.set(drawer_w);
    }

    let page_layer = if s.drawer_open() {
        right_pane.inert()
    } else {
        right_pane
    };

    let mut scrim = el()
        .key("mobile-drawer-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(k.c.scrim)
        .live_opacity(slot.scrim_opacity.smooth_with(anim));
    scrim = if s.drawer_open() {
        scrim
            .role("button")
            .label(format!("Close {}", label.to_lowercase()))
            .on_press(|s: &mut S| s.set_drawer_open(false))
    } else {
        scrim.inert().a11y_hidden()
    };

    let mut drawer_panel = el()
        .key("mobile-drawer-panel")
        .on_mount(|s: &mut S, _| s.drawer_mounted())
        .pin(Some(0.0), Some(0.0), None, Some(0.0))
        .w(drawer_w)
        .h_full()
        .live_offset(slot.panel_offset.smooth_with(anim))
        .child(panel);
    drawer_panel = if s.drawer_open() {
        k.elevate(drawer_panel, &k.elevation.overlay)
            .role("dialog")
            .label(label)
    } else {
        drawer_panel.inert().a11y_hidden()
    };

    let mut shell = el()
        .key("main-shell")
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .clip_soft(0.0)
        .child(page_layer)
        .child(scrim)
        .child(drawer_panel);

    if gestures {
        let drag_slot = Rc::clone(&slot);
        shell = shell
            .touch_drag_axis(true)
            .claims_drag_axis(true)
            .drag_threshold(f32::INFINITY)
            .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| {
                if !d.touch() {
                    tx.live_only();
                    return;
                }
                let now = tx.clock();
                match d.phase {
                    Phase::Down => {
                        let start_open = s.drawer_open();
                        let start_offset = if start_open { drawer_w } else { 0.0 };
                        let ignored = !start_open
                            && rect_contains(drag_slot.excluded_rect.get(), d.start_x, d.start_y);
                        drag_slot.drag_active.set(!ignored);
                        drag_slot.drag.set(DrawerDragState {
                            start_open,
                            start_offset,
                            last_offset: start_offset,
                            engaged: false,
                            ignored,
                        });
                        let mut samples = drag_slot.samples.borrow_mut();
                        samples.clear();
                        samples.push((start_offset, now));
                        tx.live_only();
                    }
                    Phase::Move => {
                        let mut st = drag_slot.drag.get();
                        if st.ignored {
                            tx.live_only();
                            return;
                        }
                        if !st.engaged {
                            let toward = if st.start_open {
                                d.dx < 0.0
                            } else {
                                d.dx > 0.0
                            };
                            if !toward {
                                tx.live_only();
                                return;
                            }
                            st.engaged = true;
                        }
                        let offset = (st.start_offset + d.dx).clamp(0.0, drawer_w);
                        st.last_offset = offset;
                        let mut samples = drag_slot.samples.borrow_mut();
                        samples.push((offset, now));
                        let stale = samples
                            .iter()
                            .take_while(|sample| sample.1 < now - DRAWER_FLICK_WINDOW_SECS)
                            .count()
                            .min(samples.len().saturating_sub(2));
                        samples.drain(..stale);
                        drop(samples);
                        drag_slot.drag.set(st);
                        drag_slot.panel_offset.snap([offset - drawer_w, 0.0]);
                        drag_slot
                            .scrim_opacity
                            .snap((offset / drawer_w).clamp(0.0, 1.0));
                        tx.live_only();
                    }
                    Phase::Up => {
                        let st = drag_slot.drag.get();
                        drag_slot.drag_active.set(false);
                        if st.ignored || !st.engaged {
                            tx.live_only();
                            return;
                        }
                        if d.cancelled() {
                            drag_slot.set_rest(st.start_open, drawer_w, reduced);
                            tx.live_only();
                            return;
                        }
                        let speed = drawer_flick_speed(&drag_slot.samples.borrow(), now);
                        let moved = (st.last_offset - st.start_offset).abs();
                        let next_open =
                            if moved >= DRAWER_FLICK_DISTANCE && speed.abs() > DRAWER_FLICK_SPEED {
                                speed > 0.0
                            } else if st.start_open {
                                st.last_offset > drawer_w * (1.0 - DRAWER_COMMIT)
                            } else {
                                st.last_offset > drawer_w * DRAWER_COMMIT
                            };
                        drag_slot.set_rest(next_open, drawer_w, reduced);
                        if next_open != s.drawer_open() {
                            s.set_drawer_open(next_open);
                        } else {
                            tx.live_only();
                        }
                    }
                }
            });
    }

    shell
}
