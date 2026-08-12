mod compositor;
mod xdg_shell;

use crate::Wdroid;

use smithay::input::{Seat, SeatHandler, SeatState};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::Resource;
use smithay::wayland::output::OutputHandler;
use smithay::wayland::selection::data_device::{
    set_data_device_focus, ClientDndGrabHandler, DataDeviceHandler, DataDeviceState,
    ServerDndGrabHandler,
};
use smithay::wayland::selection::wlr_data_control::{DataControlHandler, DataControlState};
use smithay::wayland::selection::{SelectionHandler, SelectionSource, SelectionTarget};
use smithay::{delegate_data_control, delegate_data_device, delegate_output, delegate_seat};

impl SeatHandler for Wdroid {
    type KeyboardFocus = WlSurface;
    type PointerFocus = crate::focus::PointerFocusTarget;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Wdroid> {
        &mut self.seat_state
    }

    fn cursor_image(&mut self, _seat: &Seat<Self>, _image: smithay::input::pointer::CursorImageStatus) {
        // Host cursor (WSLg/Weston) stays visible; nothing to draw ourselves.
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        let dh = &self.display_handle;
        let client = focused.and_then(|s| dh.get_client(s.id()).ok());
        set_data_device_focus(dh, seat, client);
    }
}

delegate_seat!(Wdroid);

impl SelectionHandler for Wdroid {
    /// The text of a host-provided (compositor-side) selection.
    type SelectionUserData = String;

    /// A nested client copied something (Android via waydroid's clipboard
    /// helper, or the clip bridge's wl-copy): mirror it to the host clipboard.
    /// The seat still holds the previous selection while this runs, so the
    /// actual read is deferred one loop iteration (see read_nested_selection).
    fn new_selection(
        &mut self,
        ty: SelectionTarget,
        source: Option<SelectionSource>,
        _seat: Seat<Self>,
    ) {
        if ty != SelectionTarget::Clipboard || self.host_clipboard.is_none() {
            return;
        }
        let Some(source) = source else {
            // Selection unset; leave the host clipboard alone.
            return;
        };
        let offered = source.mime_types();
        if crate::state::TEXT_MIMES.iter().any(|m| offered.iter().any(|o| o == *m)) {
            let _ = self.clip_read_tx.send(());
        }
    }

    /// A nested client pastes the host-provided selection.
    fn send_selection(
        &mut self,
        _ty: SelectionTarget,
        mime_type: String,
        fd: std::os::fd::OwnedFd,
        _seat: Seat<Self>,
        user_data: &Self::SelectionUserData,
    ) {
        if !crate::state::TEXT_MIMES.contains(&mime_type.as_str()) {
            return;
        }
        let text = user_data.clone();
        std::thread::spawn(move || {
            use std::io::Write;
            let _ = std::fs::File::from(fd).write_all(text.as_bytes());
        });
    }
}

impl DataDeviceHandler for Wdroid {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}

impl ClientDndGrabHandler for Wdroid {}
impl ServerDndGrabHandler for Wdroid {}

delegate_data_device!(Wdroid);

impl DataControlHandler for Wdroid {
    fn data_control_state(&self) -> &DataControlState {
        &self.data_control_state
    }
}

delegate_data_control!(Wdroid);

impl OutputHandler for Wdroid {}
delegate_output!(Wdroid);
