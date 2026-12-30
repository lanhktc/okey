//! The grid of shortcuts: a standard list view, so keyboard, selection and screen readers
//! work as everywhere in Windows. Pictures are loaded after the window is visible, a few at a
//! time, straight from their files.

use std::collections::HashMap;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    ClientToScreen, InvalidateRect, ScreenToClient, UpdateWindow,
};
use windows_sys::Win32::UI::Controls::{
    EM_SETSEL, HIMAGELIST, ICC_LISTVIEW_CLASSES, ILC_COLOR32, ILC_MASK, ILD_TRANSPARENT,
    INITCOMMONCONTROLSEX, ImageList_Create, ImageList_Destroy, ImageList_Draw,
    ImageList_ReplaceIcon, InitCommonControlsEx, LVHITTESTINFO, LVHT_ONITEMICON, LVHT_ONITEMLABEL,
    LVIF_IMAGE, LVIF_STATE, LVIF_TEXT, LVIR_ICON, LVIS_CUT, LVIS_FOCUSED, LVIS_SELECTED, LVITEMW,
    LVM_DELETEALLITEMS, LVM_EDITLABELW, LVM_ENSUREVISIBLE, LVM_GETEDITCONTROL, LVM_GETITEMPOSITION,
    LVM_GETITEMRECT, LVM_GETITEMSPACING, LVM_GETNEXTITEM, LVM_GETORIGIN, LVM_HITTEST,
    LVM_INSERTITEMW, LVM_SCROLL, LVM_SETBKCOLOR, LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETIMAGELIST,
    LVM_SETITEMPOSITION32, LVM_SETITEMW, LVM_SETTEXTBKCOLOR, LVNI_FOCUSED, LVNI_SELECTED,
    LVS_AUTOARRANGE, LVS_EDITLABELS, LVS_EX_DOUBLEBUFFER, LVS_ICON, LVS_SHOWSELALWAYS,
    LVS_SINGLESEL, LVSIL_NORMAL, SetWindowTheme,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GWL_STYLE, GetClientRect, GetWindowLongPtrW, HICON, IDI_APPLICATION, LoadIconW,
    PrivateExtractIconsW, SetWindowLongPtrW, WM_SETREDRAW, WS_CLIPSIBLINGS, WS_TABSTOP,
};

use super::controls::{Area, create, send, set_text};
use super::grid_drag::{Places, next_place};
use super::layered::drawn_pixels;
use super::site_mark::icon_of;
use super::{system, wide};
use crate::application::widget::ShortcutView;
use crate::domain::launcher::ShortcutId;
use crate::domain::shortcut::{ShortcutHealth, SiteMark, TargetKind};

/// Pictures loaded between two looks at the message queue.
const ICONS_PER_TURN: usize = 6;
/// Longest file name `PrivateExtractIconsW` takes, terminator included.
const ICON_PATH_UNITS: usize = 260;
/// Item without a picture (yet).
const NO_IMAGE: i32 = -2;

/// The list view with the shortcuts.
pub(super) struct Grid {
    window: HWND,
    images: HIMAGELIST,
    side: i32,
    shown: Vec<ShortcutView>,
    image_of: HashMap<ShortcutId, i32>,
    general: HashMap<TargetKind, i32>,
    marks: HashMap<SiteMark, i32>,
    waiting: Vec<ShortcutId>,
    /// The shortcut under the mouse while it is being moved.
    hidden: Option<ShortcutId>,
}

fn index_of(result: isize) -> Option<usize> {
    usize::try_from(result).ok()
}

fn item_number(index: usize) -> i32 {
    i32::try_from(index).unwrap_or(0)
}

/// State bits of a shortcut: a missing target is drawn faded, besides the words in its name.
fn look(s: &ShortcutView) -> u32 {
    if s.health == Some(ShortcutHealth::Broken) {
        LVIS_CUT
    } else {
        0
    }
}

impl Grid {
    /// Creates the grid as control `id` of `parent`, with pictures of `side` pixels.
    pub(super) fn new(parent: HWND, id: usize, side: i32) -> Self {
        let classes = INITCOMMONCONTROLSEX {
            dwSize: u32::try_from(size_of::<INITCOMMONCONTROLSEX>()).unwrap_or(0),
            dwICC: ICC_LISTVIEW_CLASSES,
        };
        // SAFETY: complete structure, read during the call.
        unsafe { InitCommonControlsEx(&classes) };
        let style = LVS_ICON | LVS_SINGLESEL | LVS_AUTOARRANGE | LVS_EDITLABELS | LVS_SHOWSELALWAYS;
        let window = create(
            parent,
            "SysListView32",
            "",
            // Clipped: the hints of the board lie on top of the grid.
            WS_TABSTOP | WS_CLIPSIBLINGS | style,
            id,
        );
        // SAFETY: plain values; the list is destroyed in `drop` (without LVS_SHAREIMAGELISTS
        // the control would do it, so it is taken back first).
        let images = unsafe { ImageList_Create(side, side, ILC_COLOR32 | ILC_MASK, 8, 8) };
        send(window, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, images);
        // What is selected gets a light background, as in Explorer: the older look dyes the
        // picture, which would change its color the moment it is dropped.
        let explorer = wide("Explorer");
        // SAFETY: valid window; NUL-terminated name that outlives the call.
        unsafe { SetWindowTheme(window, explorer.as_ptr(), null()) };
        // Moving shortcuts do not flicker.
        let smooth = isize::try_from(LVS_EX_DOUBLEBUFFER).unwrap_or(0);
        send(
            window,
            LVM_SETEXTENDEDLISTVIEWSTYLE,
            LVS_EX_DOUBLEBUFFER as usize,
            smooth,
        );
        Self {
            window,
            images,
            side,
            shown: Vec::new(),
            image_of: HashMap::new(),
            general: HashMap::new(),
            marks: HashMap::new(),
            waiting: Vec::new(),
            hidden: None,
        }
    }

    pub(super) fn handle(&self) -> HWND {
        self.window
    }

    /// Shows the shortcuts. Pictures may have to be loaded afterwards.
    pub(super) fn show(&mut self, shortcuts: &[ShortcutView]) {
        let same_items = self.shown.len() == shortcuts.len()
            && self.shown.iter().zip(shortcuts).all(|(a, b)| a.id == b.id);
        if same_items {
            for (i, (old, new)) in self.shown.iter().zip(shortcuts).enumerate() {
                if old != new {
                    self.put(LVM_SETITEMW, i, new);
                }
            }
        } else {
            let selected = self.selected();
            let place = selected.and_then(|id| self.shown.iter().position(|s| s.id == id));
            send(self.window, LVM_DELETEALLITEMS, 0, 0);
            for (i, s) in shortcuts.iter().enumerate() {
                self.put(LVM_INSERTITEMW, i, s);
            }
            self.waiting = shortcuts
                .iter()
                .map(|s| s.id)
                .filter(|id| !self.image_of.contains_key(id))
                .collect();
            // Loaded from the end: the first ones come first.
            self.waiting.reverse();
            // The same one, or when it was deleted the one now in its place, so that the next
            // key does something.
            let again = selected.and_then(|id| shortcuts.iter().position(|s| s.id == id));
            let near = place.filter(|_| !shortcuts.is_empty());
            if let Some(i) = again.or(near.map(|p| p.min(shortcuts.len() - 1))) {
                self.select(i);
            }
        }
        self.shown = shortcuts.to_vec();
    }

    fn put(&self, message: u32, index: usize, s: &ShortcutView) {
        // The one under the mouse leaves an empty place, without the color of a selection.
        let is_hidden = self.hidden == Some(s.id);
        let mut text = wide(if is_hidden { "" } else { &s.caption });
        let selection = if is_hidden {
            LVIS_SELECTED | LVIS_FOCUSED
        } else {
            0
        };
        let image = self.image_of.get(&s.id).copied().filter(|_| !is_hidden);
        let item = LVITEMW {
            mask: LVIF_TEXT | LVIF_IMAGE | LVIF_STATE,
            iItem: item_number(index),
            state: look(s),
            stateMask: LVIS_CUT | selection,
            pszText: text.as_mut_ptr(),
            iImage: image.unwrap_or(NO_IMAGE),
            ..LVITEMW::default()
        };
        send(self.window, message, 0, (&raw const item) as LPARAM);
    }

    fn select(&self, index: usize) {
        let state = LVIS_SELECTED | LVIS_FOCUSED;
        let item = LVITEMW {
            mask: LVIF_STATE,
            iItem: item_number(index),
            state,
            stateMask: state,
            ..LVITEMW::default()
        };
        send(self.window, LVM_SETITEMW, 0, (&raw const item) as LPARAM);
        send(self.window, LVM_ENSUREVISIBLE, index, 0);
    }

    /// Selects the first shortcut when none is selected, so the arrows work at once.
    pub(super) fn select_something(&self) {
        if !self.shown.is_empty() && self.selected().is_none() {
            self.select(0);
        }
    }

    /// Whether some shortcuts have no picture yet.
    pub(super) fn pictures_missing(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// Loads a few more pictures; `true` when some are still missing.
    pub(super) fn load_some(&mut self) -> bool {
        for _ in 0..ICONS_PER_TURN {
            let Some(id) = self.waiting.pop() else {
                break;
            };
            let Some(index) = self.shown.iter().position(|s| s.id == id) else {
                continue;
            };
            let Some(s) = self.shown.get(index).cloned() else {
                continue;
            };
            let own = s
                .icon
                .as_ref()
                .filter(|i| system::is_at_hand(i.file()))
                .and_then(|i| extract(i.file(), i.index(), self.side))
                .map(|icon| self.add(icon));
            let image = own
                .or_else(|| self.mark_image(s.mark?))
                .unwrap_or_else(|| self.general_image(s.kind));
            self.image_of.insert(id, image);
            self.put(LVM_SETITEMW, index, &s);
        }
        !self.waiting.is_empty()
    }

    /// Adds a picture to the list and destroys the icon.
    fn add(&self, icon: HICON) -> i32 {
        // SAFETY: valid icon owned by the caller; the list copies it.
        unsafe {
            let image = ImageList_ReplaceIcon(self.images, -1, icon);
            DestroyIcon(icon);
            image
        }
    }

    /// The picture of a web shortcut: one for all pages of a site.
    fn mark_image(&mut self, mark: SiteMark) -> Option<i32> {
        if let Some(image) = self.marks.get(&mark) {
            return Some(*image);
        }
        let icon = icon_of(mark, self.side)?;
        // SAFETY: valid icon that lives until the end of the call; the list copies it.
        let image = unsafe { ImageList_ReplaceIcon(self.images, -1, icon.handle()) };
        self.marks.insert(mark, image);
        Some(image)
    }

    /// The picture for shortcuts without their own, from the files of Windows.
    fn general_image(&mut self, kind: TargetKind) -> i32 {
        if let Some(image) = self.general.get(&kind) {
            return *image;
        }
        let number = match kind {
            TargetKind::Document => 0,
            TargetKind::AppLink | TargetKind::Executable => 2,
            TargetKind::Folder => 3,
            TargetKind::WebUrl => 13,
        };
        let icon = system::system_folder()
            .map(|d| d.join("shell32.dll").display().to_string())
            .and_then(|file| extract(&file, number, self.side));
        let image = match icon {
            Some(icon) => self.add(icon),
            // SAFETY: shared system icon, not destroyed; the list copies it.
            None => unsafe {
                ImageList_ReplaceIcon(self.images, -1, LoadIconW(null_mut(), IDI_APPLICATION))
            },
        };
        self.general.insert(kind, image);
        image
    }

    fn id_at(&self, index: usize) -> Option<ShortcutId> {
        self.shown.get(index).map(|s| s.id)
    }

    /// The selected shortcut.
    pub(super) fn selected(&self) -> Option<ShortcutId> {
        self.next(LVNI_SELECTED).and_then(|i| self.id_at(i))
    }

    /// Position of the shortcut the keyboard is on.
    pub(super) fn focused(&self) -> Option<(usize, ShortcutId)> {
        let index = self.next(LVNI_FOCUSED | LVNI_SELECTED)?;
        Some((index, self.id_at(index)?))
    }

    fn next(&self, flags: u32) -> Option<usize> {
        // -1: search from the start.
        index_of(send(
            self.window,
            LVM_GETNEXTITEM,
            usize::MAX,
            isize::try_from(flags).unwrap_or(0),
        ))
    }

    /// Shortcut at an index reported by the control.
    pub(super) fn reported(&self, item: i32) -> Option<ShortcutId> {
        usize::try_from(item).ok().and_then(|i| self.id_at(i))
    }

    /// Bounds of an item inside the grid.
    fn bounds(&self, index: usize) -> Option<RECT> {
        // LVIR_BOUNDS is 0: which rectangle is asked for goes into `left`.
        let mut rect = RECT::default();
        let found = send(
            self.window,
            LVM_GETITEMRECT,
            index,
            (&raw mut rect) as LPARAM,
        );
        (found != 0).then_some(rect)
    }

    /// Distance between two places for shortcuts, across and down.
    fn spacing(&self) -> (i32, i32) {
        let packed = send(self.window, LVM_GETITEMSPACING, 0, 0);
        let part = |shift: u32| i32::try_from((packed >> shift) & 0xFFFF).unwrap_or(0);
        (part(0).max(1), part(16).max(1))
    }

    fn client(&self) -> RECT {
        let mut client = RECT::default();
        // SAFETY: `client` is valid for writes.
        unsafe { GetClientRect(self.window, &mut client) };
        client
    }

    fn all_bounds(&self) -> Vec<RECT> {
        let items = (0..self.shown.len()).filter_map(|i| self.bounds(i));
        items.collect()
    }

    /// The first free place, in coordinates of the grid; `size`: see [`next_place`].
    pub(super) fn next_place(&self, size: (i32, i32)) -> Option<Area> {
        next_place(self.client(), &self.all_bounds(), self.spacing(), size)
    }

    /// Whether there is a shortcut at a point of the screen.
    pub(super) fn is_shortcut_at(&self, point: POINT) -> bool {
        let mut hit = LVHITTESTINFO {
            pt: point,
            ..LVHITTESTINFO::default()
        };
        // SAFETY: `pt` is valid for reads and writes.
        unsafe { ScreenToClient(self.window, &mut hit.pt) };
        send(self.window, LVM_HITTEST, 0, (&raw mut hit) as LPARAM) >= 0
            && hit.flags & (LVHT_ONITEMICON | LVHT_ONITEMLABEL) != 0
    }

    /// Position of a shortcut.
    pub(super) fn index_of(&self, id: ShortcutId) -> Option<usize> {
        self.shown.iter().position(|s| s.id == id)
    }

    /// Where every shortcut is now, for moving the one at `index`.
    pub(super) fn places(&self, index: usize) -> Option<Places> {
        let corners: Vec<_> = (0..self.shown.len())
            .filter_map(|i| self.corner_of(i))
            .collect();
        let corner = corners.get(index).copied()?;
        let origin = self.origin();
        let middle = self.picture_middle(index)?;
        Some(Places {
            corners,
            middle: (
                middle.0 + origin.0 - corner.0,
                middle.1 + origin.1 - corner.1,
            ),
            spacing: self.spacing(),
        })
    }

    /// Upper left corner of a shortcut, as the grid counts it: scrolling does not change it.
    fn corner_of(&self, index: usize) -> Option<(i32, i32)> {
        let mut point = POINT::default();
        let to = (&raw mut point) as LPARAM;
        let found = send(self.window, LVM_GETITEMPOSITION, index, to);
        (found != 0).then_some((point.x, point.y))
    }

    /// Where the counting starts, in the grid as it is scrolled now.
    fn origin(&self) -> (i32, i32) {
        let mut point = POINT::default();
        send(self.window, LVM_GETORIGIN, 0, (&raw mut point) as LPARAM);
        (point.x, point.y)
    }

    /// Middle of the picture of a shortcut inside the grid.
    fn picture_middle(&self, index: usize) -> Option<(i32, i32)> {
        let mut rect = RECT {
            left: i32::try_from(LVIR_ICON).unwrap_or(0),
            ..RECT::default()
        };
        let to = (&raw mut rect) as LPARAM;
        let found = send(self.window, LVM_GETITEMRECT, index, to);
        let middle = (
            i32::midpoint(rect.left, rect.right),
            i32::midpoint(rect.top, rect.bottom),
        );
        (found != 0).then_some(middle)
    }

    /// A point inside the grid, on the screen.
    pub(super) fn inside_on_screen(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let origin = self.origin();
        self.on_screen((x + origin.0, y + origin.1))
    }

    /// A point of the screen as the grid counts, when it is over the grid.
    pub(super) fn counted(&self, (x, y): (i32, i32)) -> ((i32, i32), bool) {
        let mut point = POINT { x, y };
        // SAFETY: `point` is valid for reads and writes.
        unsafe { ScreenToClient(self.window, &mut point) };
        let area = self.client();
        let inside = (area.left..area.right).contains(&point.x)
            && (area.top..area.bottom).contains(&point.y);
        let origin = self.origin();
        ((point.x + origin.0, point.y + origin.1), inside)
    }

    /// The other way round: a point of the grid on the screen.
    pub(super) fn on_screen(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let origin = self.origin();
        let mut point = POINT {
            x: x - origin.0,
            y: y - origin.1,
        };
        // SAFETY: `point` is valid for reads and writes.
        unsafe { ClientToScreen(self.window, &mut point) };
        (point.x, point.y)
    }

    /// The picture of a shortcut with its transparency, and its side; `None` while it is not
    /// loaded.
    pub(super) fn picture(&self, id: ShortcutId) -> Option<(Vec<u32>, i32)> {
        let image = self.image_of.get(&id).copied().filter(|i| *i >= 0)?;
        let pixels = drawn_pixels(self.side, |dc| {
            // Without the background, which the grid gives the list together with its own.
            // SAFETY: valid device context, and a picture that is in the list.
            unsafe { ImageList_Draw(self.images, image, dc, 0, 0, ILD_TRANSPARENT) };
        });
        Some((pixels, self.side))
    }

    /// Lets the shortcuts be moved one by one, with the place of `id` empty: it is under the
    /// mouse.
    pub(super) fn start_moving(&mut self, id: ShortcutId) {
        self.set_style(LVS_AUTOARRANGE, false);
        self.hidden = Some(id);
        self.put_again(id);
    }

    #[cfg(test)]
    pub(super) fn names(&self) -> Vec<String> {
        self.shown.iter().map(|s| s.label.clone()).collect()
    }

    /// Moves a shortcut to a corner.
    pub(super) fn move_to(&self, index: usize, (x, y): (i32, i32)) {
        let point = POINT { x, y };
        let to = (&raw const point) as LPARAM;
        send(self.window, LVM_SETITEMPOSITION32, index, to);
    }

    /// Everything as usual again, with `shortcuts` when they changed meanwhile, drawn in one
    /// step. The one that was moved has the keyboard.
    pub(super) fn stop_moving(&mut self, places: &Places, shortcuts: Option<&[ShortcutView]>) {
        let Some(id) = self.hidden.take() else {
            return;
        };
        let seen = self.origin();
        send(self.window, WM_SETREDRAW, 0, 0);
        for (i, corner) in places.corners.iter().enumerate() {
            self.move_to(i, *corner);
        }
        self.set_style(LVS_AUTOARRANGE, true);
        self.put_again(id);
        if let Some(shortcuts) = shortcuts {
            self.show(shortcuts);
        }
        if let Some(index) = self.index_of(id) {
            self.select(index);
        }
        // Filling the grid again scrolled it to its start.
        let now = self.origin();
        let down = isize::try_from(seen.1 - now.1).unwrap_or(0);
        send(self.window, LVM_SCROLL, 0, down);
        send(self.window, WM_SETREDRAW, 1, 0);
        // SAFETY: plain values. Drawn before the picture under the mouse goes away.
        unsafe {
            InvalidateRect(self.window, null(), 1);
            UpdateWindow(self.window);
        }
    }

    fn put_again(&self, id: ShortcutId) {
        if let Some((index, s)) = self.shown.iter().enumerate().find(|(_, s)| s.id == id) {
            self.put(LVM_SETITEMW, index, s);
        }
    }

    fn set_style(&self, style: u32, on: bool) {
        let bit = isize::try_from(style).unwrap_or(0);
        // SAFETY: valid window of this thread; a documented style of this control.
        unsafe {
            let now = GetWindowLongPtrW(self.window, GWL_STYLE);
            let new = if on { now | bit } else { now & !bit };
            SetWindowLongPtrW(self.window, GWL_STYLE, new);
        }
    }

    /// Background, also behind the names.
    pub(super) fn color(&self, color: COLORREF) {
        let color = isize::try_from(color).unwrap_or(0);
        send(self.window, LVM_SETBKCOLOR, 0, color);
        send(self.window, LVM_SETTEXTBKCOLOR, 0, color);
        // SAFETY: plain values; the whole control is drawn again.
        unsafe { InvalidateRect(self.window, null(), 1) };
    }

    /// Point on the screen where the menu of the shortcut with the keyboard opens.
    pub(super) fn menu_point(&self) -> Option<(i32, i32)> {
        let point = self.center_of(self.focused()?.0)?;
        Some((point.x, point.y))
    }

    /// Center of an item on the screen.
    pub(super) fn center_of(&self, index: usize) -> Option<POINT> {
        let rect = self.bounds(index)?;
        let mut point = POINT {
            x: (rect.left + rect.right) / 2,
            y: (rect.top + rect.bottom) / 2,
        };
        // SAFETY: `point` is valid for reads and writes.
        unsafe { ClientToScreen(self.window, &mut point) };
        Some(point)
    }

    /// Starts typing a new name for a shortcut.
    pub(super) fn start_rename(&self, id: ShortcutId) {
        if let Some(index) = self.index_of(id) {
            let edit = send(self.window, LVM_EDITLABELW, index, 0) as HWND;
            if let (false, Some(name)) = (edit.is_null(), self.name_of(id)) {
                fill_name_box(edit, name);
            }
        }
    }

    /// The box in which a name is being typed.
    pub(super) fn name_box(&self) -> Option<HWND> {
        let edit = send(self.window, LVM_GETEDITCONTROL, 0, 0) as HWND;
        (!edit.is_null()).then_some(edit)
    }

    /// Plain name of a shortcut, without its state.
    pub(super) fn name_of(&self, id: ShortcutId) -> Option<&str> {
        let s = self.shown.iter().find(|s| s.id == id)?;
        Some(&s.label)
    }
}

impl Drop for Grid {
    fn drop(&mut self) {
        // The control may already be gone with its parent; then it destroyed the list itself.
        let taken = send(self.window, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, 0);
        if taken == self.images && taken != 0 {
            // SAFETY: taken back from the control, destroyed once.
            unsafe { ImageList_Destroy(self.images) };
        }
    }
}

/// Puts the plain name, without the state in brackets, into the box for a new name. All of it
/// is selected, as Windows does: typing replaces it.
pub(super) fn fill_name_box(edit: HWND, name: &str) {
    set_text(edit, name);
    send(edit, EM_SETSEL, 0, -1);
}

/// Reads one icon of a file without loading or running it; the caller destroys the icon.
fn extract(file: &str, index: i32, side: i32) -> Option<HICON> {
    let mut path = [0_u16; ICON_PATH_UNITS];
    let units = wide(file);
    if units.len() > path.len() {
        return None;
    }
    for (slot, unit) in path.iter_mut().zip(units) {
        *slot = unit;
    }
    let mut icon: HICON = null_mut();
    // SAFETY: NUL-terminated path in the buffer of the documented size; room for one icon.
    let count = unsafe {
        PrivateExtractIconsW(
            path.as_ptr(),
            index,
            side,
            side,
            &mut icon,
            null::<u32>().cast_mut(),
            1,
            0,
        )
    };
    (count != 0 && count != u32::MAX && !icon.is_null()).then_some(icon)
}
