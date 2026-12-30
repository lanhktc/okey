//! Reading dropped data from a data object of our own; no window, no mouse.

use windows::Win32::Foundation::{DV_E_FORMATETC, E_NOTIMPL, HGLOBAL};
use windows::Win32::System::Com::{IAdviseSink, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA};
use windows_core::{BOOL, HRESULT};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc};

use super::*;

/// Memory blocks by format.
#[implement(IDataObject)]
struct Source(Vec<(u16, Vec<u16>)>);

fn block(units: &[u16]) -> HGLOBAL {
    // SAFETY: the block has room for `units`; whoever gets the medium frees it.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2);
        let start = GlobalLock(block).cast::<u16>();
        std::ptr::copy_nonoverlapping(units.as_ptr(), start, units.len());
        GlobalUnlock(block);
        HGLOBAL(block)
    }
}

impl IDataObject_Impl for Source_Impl {
    fn GetData(&self, wanted: *const FORMATETC) -> windows_core::Result<STGMEDIUM> {
        // SAFETY: the caller passes a valid description.
        let format = unsafe { (*wanted).cfFormat };
        let data = self.0.iter().find(|(f, _)| *f == format);
        let (_, units) = data.ok_or(DV_E_FORMATETC)?;
        let mut medium = STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            ..STGMEDIUM::default()
        };
        medium.u.hGlobal = block(units);
        Ok(medium)
    }
    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> windows_core::Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn QueryGetData(&self, _: *const FORMATETC) -> HRESULT {
        E_NOTIMPL
    }
    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, _: *mut FORMATETC) -> HRESULT {
        E_NOTIMPL
    }
    fn SetData(
        &self,
        _: *const FORMATETC,
        _: *const STGMEDIUM,
        _: BOOL,
    ) -> windows_core::Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn EnumFormatEtc(&self, _: u32) -> windows_core::Result<IEnumFORMATETC> {
        Err(E_NOTIMPL.into())
    }
    fn DAdvise(
        &self,
        _: *const FORMATETC,
        _: u32,
        _: Ref<'_, IAdviseSink>,
    ) -> windows_core::Result<u32> {
        Err(E_NOTIMPL.into())
    }
    fn DUnadvise(&self, _: u32) -> windows_core::Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn EnumDAdvise(&self) -> windows_core::Result<IEnumSTATDATA> {
        Err(E_NOTIMPL.into())
    }
}

fn page_format() -> u16 {
    let name = wide("text/x-moz-url");
    // SAFETY: NUL-terminated name.
    unsafe { RegisterClipboardFormatW(name.as_ptr()) }
        .try_into()
        .unwrap()
}

/// An address with the name of its page.
fn page(url: &str, title: Option<&str>) -> Vec<RawItem> {
    vec![RawItem::Address {
        url: url.to_owned(),
        title: title.map(str::to_owned),
    }]
}

fn read_from(formats: Vec<(u16, Vec<u16>)>) -> Vec<RawItem> {
    let data: IDataObject = Source(formats).into();
    read(&data)
}

/// A CF_HDROP block: header of 20 bytes (`fWide` = 1), then names, then an empty one.
fn hdrop(names: &[&str]) -> Vec<u16> {
    let mut units = vec![20, 0, 0, 0, 0, 0, 0, 0, 1, 0];
    for name in names {
        units.extend(wide(name));
    }
    units.push(0);
    units
}

fn url_format() -> u16 {
    let name = wide("UniformResourceLocatorW");
    // SAFETY: NUL-terminated name.
    unsafe { RegisterClipboardFormatW(name.as_ptr()) }
        .try_into()
        .unwrap()
}

#[test]
fn files_win_over_the_address_and_the_text_that_come_along() {
    let items = read_from(vec![
        (CF_HDROP, hdrop(&[r"C:\Dự án\a.lnk", r"D:\b"])),
        (url_format(), wide("https://a.com")),
        (CF_UNICODETEXT, wide("x")),
    ]);
    let expected = [r"C:\Dự án\a.lnk", r"D:\b"].map(|p| RawItem::Path(p.to_owned()));
    assert!(items == expected);
}

#[test]
fn an_address_comes_from_the_browser_format_or_from_plain_text() {
    let address = |url: &str| page(url, None);
    let both = vec![
        (url_format(), wide("https://a.com/ă")),
        (CF_UNICODETEXT, wide("tên trang")),
    ];
    assert!(read_from(both) == address("https://a.com/ă"));
    let text = vec![(CF_UNICODETEXT, wide("https://b.com"))];
    assert!(read_from(text) == address("https://b.com"));
}

#[test]
fn the_name_of_the_page_comes_along_from_the_browser() {
    let url = "https://a.com/ă";
    // As Chromium sends it: the address alone, and both in another format.
    let both = |more: &str| {
        read_from(vec![
            (url_format(), wide(url)),
            (page_format(), wide(&format!("{url}{more}"))),
            (CF_UNICODETEXT, wide(url)),
        ])
    };
    assert!(both("\nTrang của tôi") == page(url, Some("Trang của tôi")));
    assert!(both("\r\nTrang\r\nhai") == page(url, Some("Trang")));
    assert!(both("\n") == page(url, None));
    assert!(both("") == page(url, None));
    // Only that format.
    let alone = |text: &str| read_from(vec![(page_format(), wide(text))]);
    assert!(alone("https://b.com\nB") == page("https://b.com", Some("B")));
    assert!(alone("javascript:x\nB") == vec![RawItem::Unsupported]);
}

#[test]
fn a_broken_or_endless_page_name_does_not_cost_the_address() {
    let url = "https://a.com";
    let with = |units: Vec<u16>| {
        let mut all: Vec<u16> = format!("{url}\n").encode_utf16().collect();
        all.extend(units);
        read_from(vec![(url_format(), wide(url)), (page_format(), all)])
    };
    // Half a character, no terminator.
    assert!(with(vec![0xD800]) == page(url, Some("\u{FFFD}")));
    let endless = with(vec![u16::from(b'x'); 100_000]);
    let [RawItem::Address { url: found, title }] = &endless[..] else {
        panic!("no address");
    };
    assert_eq!(found, url);
    assert!(title.as_ref().unwrap().len() < 5_000);
}

#[test]
fn anything_else_is_reported_as_unsupported() {
    let unsupported = vec![RawItem::Unsupported];
    assert!(read_from(vec![]) == unsupported);
    assert!(read_from(vec![(CF_UNICODETEXT, wide("ghi chú của tôi"))]) == unsupported);
    // Broken data: no terminator, half a character, an empty list.
    let endless = vec![u16::from(b'h'); 5_000];
    assert!(read_from(vec![(CF_UNICODETEXT, endless)]) == unsupported);
    assert!(read_from(vec![(CF_UNICODETEXT, vec![0xD800, 0])]) == unsupported);
    assert!(read_from(vec![(CF_HDROP, hdrop(&[]))]) == unsupported);
}

#[test]
fn okey_links_or_copies_but_never_moves() {
    use windows::Win32::System::Ole::DROPEFFECT_MOVE;
    let all = DROPEFFECT(DROPEFFECT_LINK.0 | DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0);
    assert_eq!(answer(all), DROPEFFECT_LINK);
    let explorer = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0);
    assert_eq!(answer(explorer), DROPEFFECT_COPY);
    assert_eq!(answer(DROPEFFECT_MOVE), DROPEFFECT_NONE);
    reply(null_mut());
}

#[test]
fn the_drop_target_answers_every_step_of_a_drag() {
    let target: IDropTarget = Target.into();
    let data: IDataObject = Source(vec![(CF_HDROP, hdrop(&[r"C:\a.exe"]))]).into();
    let keys = MODIFIERKEYS_FLAGS(0);
    let point = POINTL::default();
    let all = DROPEFFECT(DROPEFFECT_LINK.0 | DROPEFFECT_COPY.0);
    // SAFETY: valid objects; `effect` is valid for writes.
    unsafe {
        let mut effect = all;
        target.DragEnter(&data, keys, point, &mut effect).unwrap();
        assert_eq!(effect, DROPEFFECT_LINK);
        effect = DROPEFFECT_COPY;
        target.DragOver(keys, point, &mut effect).unwrap();
        assert_eq!(effect, DROPEFFECT_COPY);
        target.DragLeave().unwrap();
        effect = all;
        // Without a running host the items go nowhere.
        target.Drop(&data, keys, point, &mut effect).unwrap();
        assert_eq!(effect, DROPEFFECT_LINK);
    }
}

#[test]
fn a_malformed_list_of_files_is_not_followed() {
    let unsupported = vec![RawItem::Unsupported];
    // Header: offset of the names (32 bits), point, flag, wide flag.
    let block = |offset: u32, wide_names: u16, names: &[u16]| {
        let mut units = vec![(offset & 0xFFFF) as u16, (offset >> 16) as u16];
        units.extend([0, 0, 0, 0, 0, 0, wide_names, 0]);
        units.extend(names);
        units
    };
    let name = wide(r"C:\a.exe");
    let mut good = name.clone();
    good.push(0);
    assert!(read_from(vec![(CF_HDROP, block(20, 1, &good))]).len() == 1);
    for bad in [
        block(0x7FFF_FFF0, 1, &good), // far outside
        block(u32::MAX, 1, &good),
        block(3, 1, &good),  // inside the header
        block(21, 1, &good), // not aligned
        block(20, 0, &good), // names in another encoding
        vec![20],            // no header
        vec![],
    ] {
        assert!(read_from(vec![(CF_HDROP, bad)]) == unsupported);
    }
    // No end: the last name stops at the end of the block.
    let endless = block(20, 1, &name[..name.len() - 1]);
    assert!(read_from(vec![(CF_HDROP, endless)]) == vec![RawItem::Path(r"C:\a.exe".into())]);
}
