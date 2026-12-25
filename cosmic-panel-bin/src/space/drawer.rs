//! Mesmerize: the middle section of a panel or dock as a popout.
//!
//! With `center_popout` the panel shows one button where the middle section was. The section's applets are the same
//! running applets, drawn in the popup that upstream uses for applets that do not fit, at the size they ask for and in
//! as many rows as it takes. Applets in the wings stay in the panel.

use cctk::wayland_client::Proxy;
use itertools::Itertools;
use sctk::compositor::Region;
use smithay::desktop::Window;
use smithay::desktop::space::SpaceElement;
use smithay::reexports::wayland_server::{Client, Resource};
use smithay::utils::{IsAlive, Rectangle};
use smithay::wayland::compositor::with_states;
use smithay::wayland::fractional_scale::with_fractional_scale;

use cosmic_panel_config::PanelAnchor;

use super::PanelSpace;
use super::layout::OverflowSection;
use crate::iced::elements::overflow_popup::overflow_popup_element;
use crate::iced::elements::{CosmicMappedInternal, PopupMappedInternal};

/// Room between the applets and the edge of the popout.
const PADDING: i32 = 10;
/// Room between applets, on top of the panel's own spacing.
const GAP: i32 = 4;
/// A row is about this many plain applets wide before a second one starts.
const PER_ROW: i32 = 6;

/// Whether `window` is one of these clients' windows.
pub(super) fn belongs_to(window: &Window, clients: &[Client]) -> bool {
    window
        .toplevel()
        .and_then(|t| t.wl_surface().client())
        .is_some_and(|client| clients.contains(&client))
}

/// Places for items of these sizes in even rows, and the size of the whole. `unit`: the width of a plain item.
fn rows(sizes: &[(i32, i32)], unit: i32, gap: i32) -> (Vec<(i32, i32)>, (i32, i32)) {
    let width = |row: &[(i32, i32)]| {
        row.iter().map(|s| s.0).sum::<i32>() + gap * (row.len() as i32 - 1).max(0)
    };
    let fill = |limit: i32| {
        let mut rows: Vec<Vec<(i32, i32)>> = Vec::new();
        for size in sizes {
            match rows.last_mut() {
                Some(row) if width(row) + gap + size.0 <= limit => row.push(*size),
                _ => rows.push(vec![*size]),
            }
        }
        rows
    };
    let widest = sizes.iter().map(|s| s.0).max().unwrap_or(0);
    let most = (PER_ROW * unit + (PER_ROW - 1) * gap).max(widest);
    let count = fill(most).len();
    // the narrowest rows that need no more of them: 5 and 5, not 6 and 4
    let limit = (widest..=most).find(|limit| fill(*limit).len() <= count).unwrap_or(most);
    let rows = fill(limit);

    let total = rows.iter().map(|row| width(row)).max().unwrap_or(0);
    let mut places = Vec::with_capacity(sizes.len());
    let mut y = PADDING;
    for row in &rows {
        let height = row.iter().map(|s| s.1).max().unwrap_or(0);
        let mut x = PADDING + (total - width(row)) / 2;
        for size in row {
            places.push((x, y + (height - size.1) / 2));
            x += size.0 + gap;
        }
        y += height + gap;
    }
    (places, (total + 2 * PADDING, (y - gap).max(PADDING) + PADDING))
}

impl PanelSpace {
    /// The clients whose applets belong in the popout (none when the middle section is shown as usual).
    pub(super) fn drawer_clients(&self) -> Vec<Client> {
        if !self.config.center_popout {
            return Vec::new();
        }
        self.clients_center.lock().unwrap().iter().filter_map(|c| c.client.clone()).collect()
    }

    /// Move the middle section's applets from the panel into the popout. Applets that have not drawn yet follow later.
    pub(super) fn fill_drawer(&mut self) {
        let clients = self.drawer_clients();
        let windows = self
            .space
            .elements()
            .filter_map(|e| match e {
                CosmicMappedInternal::Window(w) => Some(w),
                _ => None,
            })
            .filter(|w| w.alive() && belongs_to(w, &clients))
            .filter(|w| w.geometry().size.w > 0 && w.geometry().size.h > 0)
            .cloned()
            .collect_vec();
        for w in windows {
            self.space.unmap_elem(&CosmicMappedInternal::Window(w.clone()));
            self.overflow_center.map_element(
                PopupMappedInternal::Window(w.clone()),
                (PADDING, PADDING),
                true,
            );
            if let Some(t) = w.toplevel() {
                with_states(t.wl_surface(), |states| {
                    with_fractional_scale(states, |s| s.set_preferred_scale(self.scale));
                });
                // the size it likes, as in the panel
                t.with_pending_state(|s| {
                    s.size = None;
                    s.bounds = None;
                });
                t.send_pending_configure();
            }
        }
        if self.overflow_center.elements().any(|e| matches!(e, PopupMappedInternal::Window(_))) {
            let icon = match self.config.anchor {
                PanelAnchor::Bottom => "pan-up-symbolic",
                PanelAnchor::Top => "pan-down-symbolic",
                PanelAnchor::Left => "pan-end-symbolic",
                PanelAnchor::Right => "pan-start-symbolic",
            };
            self.map_overflow_button(OverflowSection::Center, icon);
        }
    }

    /// Lay the popout out around what is in it now.
    pub(super) fn arrange_drawer(&mut self) {
        let mut windows = Vec::new();
        let mut background = None;
        for e in self.overflow_center.elements().cloned().collect_vec() {
            match e {
                PopupMappedInternal::Window(w) if w.alive() => windows.push(w),
                PopupMappedInternal::Popup(p) => background = Some(p),
                e => self.overflow_center.unmap_elem(&e),
            }
        }
        if windows.is_empty() {
            if let Some(p) = background {
                self.overflow_center.unmap_elem(&PopupMappedInternal::Popup(p));
            }
            if matches!(self.overflow_popup, Some((_, OverflowSection::Center))) {
                self.overflow_popup = None;
            }
            let button = self.space.elements().find(|e| {
                matches!(e, CosmicMappedInternal::OverflowButton(b)
                    if b.with_program(|p| p.id == self.center_overflow_button_id))
            });
            if let Some(button) = button.cloned() {
                self.space.unmap_elem(&button);
                self.is_dirty = true;
                self.needs_layout = true;
            }
            return;
        }
        // the order of the panel's settings; applets a full dock moved here come first
        {
            let clients = self.clients_center.lock().unwrap();
            windows.sort_by_key(|w| {
                let client = w.toplevel().and_then(|t| t.wl_surface().client());
                clients.iter().position(|c| client.is_some() && c.client == client)
            });
        }
        let sizes = windows.iter().map(|w| w.geometry().size).map(|s| (s.w, s.h)).collect_vec();
        let unit = self.config.size.get_applet_icon_size(true)
            + 2 * self.config.size.get_applet_shrinkable_padding(true) as u32;
        let (places, (width, height)) = rows(&sizes, unit as i32, GAP + self.config.spacing as i32);
        for (w, place) in windows.iter().zip(places) {
            let e = PopupMappedInternal::Window(w.clone());
            if self.overflow_center.element_location(&e) != Some(place.into()) {
                self.overflow_center.map_element(e, place, false);
                if let Some((p, _)) = self.overflow_popup.as_mut() {
                    p.dirty = true;
                }
            }
        }

        if background.as_ref().is_some_and(|p| {
            p.with_program(|p| (p.logical_width, p.logical_height) == (width as f32, height as f32))
        }) {
            return;
        }
        let Some(output) = self.output.as_ref().map(|o| o.1.clone()) else {
            return;
        };
        if let Some(p) = background {
            self.overflow_center.unmap_elem(&PopupMappedInternal::Popup(p));
        }
        let background = PopupMappedInternal::Popup(overflow_popup_element(
            self.center_overflow_popup_id.clone(),
            width as f32,
            height as f32,
            self.shared.loop_handle.clone(),
            self.colors.theme.clone(),
            self.space.id(),
            windows.len(),
        ));
        background.output_enter(&output, Rectangle::default());
        self.overflow_center.map_element(background, (0, 0), false);

        // an open popout grows and shrinks with its contents
        if let Some((p, OverflowSection::Center)) = self.overflow_popup.as_mut() {
            p.positioner.set_size(width, height);
            if p.positioner.version() >= 3 {
                p.c_popup.reposition(&p.positioner, 0);
            }
        }
    }

    /// The popup's outline and glass after its size changed.
    pub(super) fn shape_overflow_popup(&self) {
        let Some((p, _)) = self.overflow_popup.as_ref() else { return };
        let size = p.rectangle.size;
        p.c_popup.xdg_surface().set_window_geometry(0, 0, size.w.max(1), size.h.max(1));
        if let Some((blur, compositor)) =
            p.blur_surface.as_ref().zip(self.compositor_state.as_ref())
            && let Ok(region) = Region::new(compositor)
        {
            region.add(0, 0, size.w, size.h);
            blur.set_blur_region(Some(region.wl_region()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(sizes: &[(i32, i32)], places: &[(i32, i32)], whole: (i32, i32)) {
        for (i, (s, p)) in sizes.iter().zip(places).enumerate() {
            assert!(p.0 >= PADDING && p.1 >= PADDING, "{places:?}");
            assert!(
                p.0 + s.0 + PADDING <= whole.0 && p.1 + s.1 + PADDING <= whole.1,
                "{places:?} {whole:?}"
            );
            for (t, q) in sizes.iter().zip(places).skip(i + 1) {
                let apart =
                    p.0 + s.0 <= q.0 || q.0 + t.0 <= p.0 || p.1 + s.1 <= q.1 || q.1 + t.1 <= p.1;
                assert!(apart, "{p:?} {q:?}");
            }
        }
    }

    #[test]
    fn a_few_applets_are_one_row_that_fits_them() {
        let sizes = [(40, 40); 3];
        let (places, whole) = rows(&sizes, 40, 4);
        assert_eq!(places, [(10, 10), (54, 10), (98, 10)]);
        assert_eq!(whole, (148, 60));
    }

    #[test]
    fn many_applets_are_even_rows() {
        let sizes = [(40, 40); 10];
        let (places, whole) = rows(&sizes, 40, 4);
        inside(&sizes, &places, whole);
        assert_eq!(places.iter().filter(|p| p.1 == 10).count(), 5);
        assert_eq!(whole.1, 104);
    }

    #[test]
    fn wide_applets_keep_their_width() {
        // a tray with nine icons is wider than a row of plain applets
        let sizes = [(40, 40), (360, 40), (62, 40), (40, 36), (40, 40)];
        let (places, whole) = rows(&sizes, 40, 4);
        inside(&sizes, &places, whole);
        assert_eq!(whole.0, 380);
        assert_eq!(rows(&[], 40, 4).0, []);
    }
}
