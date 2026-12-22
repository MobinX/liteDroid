use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent,
        KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent,
    },
    input::{
        keyboard::FilterResult,
        pointer::{AxisFrame, ButtonEvent, MotionEvent},
    },
    utils::SERIAL_COUNTER,
};

use crate::{focus::PointerFocusTarget, state::Wdroid};

impl Wdroid {
    pub fn process_input_event<I: InputBackend>(&mut self, event: InputEvent<I>) {
        match event {
            InputEvent::Keyboard { event, .. } => {
                let serial = SERIAL_COUNTER.next_serial();
                let time = Event::time_msec(&event);

                self.seat.get_keyboard().unwrap().input::<(), _>(
                    self,
                    event.key_code(),
                    event.state(),
                    serial,
                    time,
                    |_, _, _| FilterResult::Forward,
                );
            }
            InputEvent::PointerMotion { .. } => {}
            InputEvent::PointerMotionAbsolute { event, .. } => {
                // Raw window coords → Android coords through the inverse of the
                // aspect-fit view transform (identity at normal window size).
                let raw = event.position();
                self.sidebar_row=crate::ui::row_at(raw.x,raw.y,self.window_size.w);
                if raw.x >= (self.window_size.w-crate::ui::SIDEBAR_WIDTH) as f64 {
                    self.sidebar_row=Some(self.sidebar_row.unwrap_or(usize::MAX)); return;
                }
                let (view_scale, view_offset) = self.view_transform();
                let pos: smithay::utils::Point<f64, smithay::utils::Logical> = (
                    ((raw.x - view_offset.x) / view_scale)
                        .clamp(0.0, (self.fixed_size.w - 1) as f64),
                    ((raw.y - view_offset.y) / view_scale)
                        .clamp(0.0, (self.fixed_size.h - 1) as f64),
                )
                    .into();

                // egui lives in window coordinates (status overlay).
                self.egui
                    .handle_pointer_motion((raw.x as i32, raw.y as i32).into());

                let serial = SERIAL_COUNTER.next_serial();
                let pointer = self.seat.get_pointer().unwrap();
                let under = self
                    .surface_under(pos)
                    .map(|(s, p)| (PointerFocusTarget::WlSurface(s), p));

                pointer.motion(
                    self,
                    under,
                    &MotionEvent {
                        location: pos,
                        serial,
                        time: event.time_msec(),
                    },
                );
                pointer.frame(self);
            }
            InputEvent::PointerButton { event, .. } => {
                let pointer = self.seat.get_pointer().unwrap();
                let keyboard = self.seat.get_keyboard().unwrap();

                let serial = SERIAL_COUNTER.next_serial();
                let button = event.button_code();
                let button_state = event.state();
                if let Some(row)=self.sidebar_row {
                    if button_state==ButtonState::Pressed && button==0x110 {self.sidebar_action(row);}
                    return;
                }

                if ButtonState::Pressed == button_state && !pointer.is_grabbed() {
                    if let Some((window, _loc)) = self
                        .space
                        .element_under(pointer.current_location())
                        .map(|(w, l)| (w.clone(), l))
                    {
                        keyboard.set_focus(
                            self,
                            Some(window.toplevel().unwrap().wl_surface().clone()),
                            serial,
                        );
                    }
                };

                pointer.button(
                    self,
                    &ButtonEvent {
                        button,
                        state: button_state,
                        serial,
                        time: event.time_msec(),
                    },
                );
                pointer.frame(self);
            }
            InputEvent::PointerAxis { event, .. } => {
                let source = event.source();

                let horizontal_amount = event
                    .amount(Axis::Horizontal)
                    .unwrap_or_else(|| event.amount_v120(Axis::Horizontal).unwrap_or(0.0) * 15.0 / 120.);
                let vertical_amount = event
                    .amount(Axis::Vertical)
                    .unwrap_or_else(|| event.amount_v120(Axis::Vertical).unwrap_or(0.0) * 15.0 / 120.);
                let horizontal_amount_discrete = event.amount_v120(Axis::Horizontal);
                let vertical_amount_discrete = event.amount_v120(Axis::Vertical);

                let mut frame = AxisFrame::new(event.time_msec()).source(source);
                if horizontal_amount != 0.0 {
                    frame = frame.value(Axis::Horizontal, horizontal_amount);
                    if let Some(discrete) = horizontal_amount_discrete {
                        frame = frame.v120(Axis::Horizontal, discrete as i32);
                    }
                }
                if vertical_amount != 0.0 {
                    frame = frame.value(Axis::Vertical, vertical_amount);
                    if let Some(discrete) = vertical_amount_discrete {
                        frame = frame.v120(Axis::Vertical, discrete as i32);
                    }
                }

                if source == AxisSource::Finger {
                    if event.amount(Axis::Horizontal) == Some(0.0) {
                        frame = frame.stop(Axis::Horizontal);
                    }
                    if event.amount(Axis::Vertical) == Some(0.0) {
                        frame = frame.stop(Axis::Vertical);
                    }
                }

                let pointer = self.seat.get_pointer().unwrap();
                pointer.axis(self, frame);
                pointer.frame(self);
            }
            _ => {}
        }
    }
}

impl Wdroid {
    fn send_wayland_key(&mut self, evdev_code: u32) {
        self.send_wayland_keys(&[evdev_code]);
    }

    fn send_wayland_keys(&mut self, evdev_codes: &[u32]) {
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        if keyboard.current_focus().is_none() {
            let surface = self
                .space
                .elements()
                .next()
                .and_then(|window| window.toplevel().map(|t| t.wl_surface().clone()));
            if let Some(surface) = surface {
                let serial = SERIAL_COUNTER.next_serial();
                keyboard.set_focus(self, Some(surface), serial);
            }
        }
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u32)
            .unwrap_or(0);
        // Wayland/XKB keycodes are Linux evdev codes offset by 8.
        for &code in evdev_codes {
            let serial = SERIAL_COUNTER.next_serial();
            keyboard.input::<(), _>(
                self,
                smithay::input::keyboard::Keycode::new(code + 8),
                smithay::backend::input::KeyState::Pressed,
                serial,
                time,
                |_, _, _| FilterResult::Forward,
            );
        }
        for &code in evdev_codes.iter().rev() {
            let serial = SERIAL_COUNTER.next_serial();
            keyboard.input::<(), _>(
                self,
                smithay::input::keyboard::Keycode::new(code + 8),
                smithay::backend::input::KeyState::Released,
                serial,
                time,
                |_, _, _| FilterResult::Forward,
            );
        }
    }

    fn sidebar_action(&mut self, row: usize) {
        use std::sync::atomic::{AtomicBool, Ordering};
        static SLEEPING: AtomicBool = AtomicBool::new(false);
        match row {
            0 => {
                let sleeping = SLEEPING.load(Ordering::Relaxed);
                SLEEPING.store(!sleeping, Ordering::Relaxed);
                // Toggle between KEY_SLEEP (142) and KEY_WAKEUP (143).
                self.send_wayland_key(if sleeping { 143 } else { 142 });
            }
            1 => self.send_wayland_key(115), // KEY_VOLUMEUP
            2 => self.send_wayland_key(114), // KEY_VOLUMEDOWN
            3 => {
                if let Some(home) = std::env::var_os("HOME") {
                    let helper = std::path::PathBuf::from(home).join(".local/bin/wdroid-control");
                    if let Err(err) = std::process::Command::new(helper).arg("capture").spawn() {
                        tracing::warn!("sidebar capture failed: {err}");
                    }
                }
            }
            4 => self.sidebar_rotate = true,
            5 => self.send_wayland_key(158), // KEY_BACK
            6 => self.send_wayland_key(172), // KEY_HOMEPAGE
            7 => self.send_wayland_keys(&[125, 15]), // KEY_LEFTMETA + KEY_TAB (persistent Recents/Overview)
            8 => self.sidebar_maximize = true,
            _ => {}
        }
    }
}
