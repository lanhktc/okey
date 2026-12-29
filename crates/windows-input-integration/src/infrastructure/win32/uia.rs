//! UI Automation client, created lazily on the context thread. Reads only structural properties of the focused element: `IsPassword`,
//! `ClassName`, `ProcessId` — never `Name`, `Value` or any text.

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern,
    TextPatternRangeEndpoint_End, UIA_TextPatternId,
};

/// Longest class name kept.
const MAX_CLASS_LEN: usize = 128;

/// Structural facts about the focused element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UiaField {
    pub(crate) is_password: bool,
    pub(crate) class_name: String,
    /// Only for address bars: whether the selection/caret ends at the end of the field.
    pub(crate) caret_at_end: Option<bool>,
}

/// Lazily created UI Automation client (STA, context thread only).
#[derive(Default)]
pub(crate) struct Uia {
    automation: Option<IUIAutomation>,
    com_initialized: bool,
    unavailable: bool,
}

impl Uia {
    fn client(&mut self) -> Option<&IUIAutomation> {
        if self.automation.is_none() && !self.unavailable {
            if !self.com_initialized {
                // SAFETY: initializes COM for this (context) thread; balanced in Drop.
                self.com_initialized =
                    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
            }
            // SAFETY: standard in-process creation of the UI Automation client on an STA thread.
            match unsafe {
                CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            } {
                Ok(a) => self.automation = Some(a),
                Err(_) => self.unavailable = true,
            }
        }
        self.automation.as_ref()
    }

    /// The focused element, if it belongs to one of `owners`: the application, or the process
    /// that draws the focused window for it (web pages embedded in an application). The caret position is asked only
    /// when `is_address_bar` accepts the element's class name.
    pub(crate) fn focused_field(
        &mut self,
        owners: [u32; 2],
        is_address_bar: impl Fn(&str) -> bool,
    ) -> Option<UiaField> {
        let automation = self.client()?;
        // SAFETY: COM calls on the STA thread that created the client.
        unsafe {
            let element = automation.GetFocusedElement().ok()?;
            if !is_owner(owners, element.CurrentProcessId().ok()?) {
                return None;
            }
            let is_password = element.CurrentIsPassword().ok()?.as_bool();
            let class = element.CurrentClassName().ok()?;
            let class_name = short_class(&class);
            let caret_at_end = if is_address_bar(&class_name) {
                caret_at_end(&element)
            } else {
                None
            };
            Some(UiaField {
                is_password,
                class_name,
                caret_at_end,
            })
        }
    }
}

/// Class name of an element. It comes from another process: cut before converting.
fn short_class(wide: &[u16]) -> String {
    let wide = wide.get(..MAX_CLASS_LEN).unwrap_or(wide);
    String::from_utf16_lossy(wide)
}

/// Whether an element of process `pid` belongs to the focused field. 0 is no process: it stands
/// for a window that is already gone.
fn is_owner(owners: [u32; 2], pid: i32) -> bool {
    u32::try_from(pid).is_ok_and(|pid| pid != 0 && owners.contains(&pid))
}

/// Whether the selection (or caret) of a text element ends where the document ends.
/// Compares positions only: no text is read.
fn caret_at_end(element: &IUIAutomationElement) -> Option<bool> {
    // SAFETY: COM calls on the STA thread that owns the client that produced `element`.
    unsafe {
        let pattern: IUIAutomationTextPattern =
            element.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
        let selection = pattern.GetSelection().ok()?;
        if selection.Length().ok()? < 1 {
            return None;
        }
        let range = selection.GetElement(0).ok()?;
        let document = pattern.DocumentRange().ok()?;
        let order = range
            .CompareEndpoints(
                TextPatternRangeEndpoint_End,
                &document,
                TextPatternRangeEndpoint_End,
            )
            .ok()?;
        Some(order >= 0)
    }
}

impl Drop for Uia {
    fn drop(&mut self) {
        self.automation = None;
        if self.com_initialized {
            // SAFETY: balances the successful CoInitializeEx on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_application_and_the_process_of_its_focused_window_are_believed() {
        // An application (7) with an embedded web page (8).
        assert!(is_owner([7, 8], 7) && is_owner([7, 8], 8));
        assert!(!is_owner([7, 8], 9));
        assert!(!is_owner([7, 0], 0) && !is_owner([7, 8], -7));
    }

    #[test]
    fn a_class_name_of_any_length_is_cut() {
        let long: Vec<u16> = "a".repeat(1_000).encode_utf16().collect();
        assert_eq!(short_class(&long).len(), MAX_CLASS_LEN);
        let bar: Vec<u16> = "urlbar-input textbox-input".encode_utf16().collect();
        assert_eq!(short_class(&bar), "urlbar-input textbox-input");
        assert_eq!(short_class(&[]), "");
    }

    #[test]
    fn the_client_is_created_lazily_and_answers_only_for_the_given_process() {
        let mut uia = Uia::default();
        assert!(
            uia.automation.is_none(),
            "nothing loaded before the first query"
        );
        // Process id 0 never owns the focused element: the answer is always "unknown".
        assert_eq!(uia.focused_field([0, 0], |_| true), None);
        assert!(uia.automation.is_some() || uia.unavailable);
        drop(uia);
    }
}
