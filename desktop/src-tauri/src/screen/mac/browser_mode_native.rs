//! Same-process, read-only Chrome AppleEvents. Every send explicitly prohibits TCC consent
//! prompts and server interaction. Four-character properties come from Chrome's shipped
//! scripting.sdef; object specifiers and ABI layouts come from the installed public AE SDK.
use super::super::target::Rect;
use super::{FocusRequest, Mode};
use std::{
    ffi::c_void,
    time::{Duration, Instant},
};
#[repr(C, packed(2))]
struct Desc {
    kind: u32,
    data: *mut c_void,
}
#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn AECreateDesc(kind: u32, bytes: *const c_void, size: isize, out: *mut Desc) -> i16;
    fn AEDisposeDesc(desc: *mut Desc) -> i16;
    fn CreateObjSpecifier(
        class: u32,
        container: *mut Desc,
        form: u32,
        key: *mut Desc,
        dispose: u8,
        out: *mut Desc,
    ) -> i16;
    fn AECreateAppleEvent(
        class: u32,
        id: u32,
        target: *const Desc,
        return_id: i16,
        transaction: i32,
        out: *mut Desc,
    ) -> i16;
    fn AEPutParamDesc(event: *mut Desc, key: u32, value: *const Desc) -> i16;
    fn AESendMessage(event: *const Desc, reply: *mut Desc, mode: i32, timeout_ticks: isize) -> i32;
    fn AEGetParamDesc(reply: *const Desc, key: u32, kind: u32, out: *mut Desc) -> i16;
    fn AEGetDescDataSize(desc: *const Desc) -> isize;
    fn AEGetDescData(desc: *const Desc, bytes: *mut c_void, size: isize) -> i16;
    fn AECountItems(desc: *const Desc, count: *mut isize) -> i16;
    fn AEGetNthDesc(
        desc: *const Desc,
        index: isize,
        kind: u32,
        key: *mut u32,
        out: *mut Desc,
    ) -> i16;
}
const fn code(s: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*s)
}
const SEND_MODE: i32 = 3 | 0x10 | 0x00020000; // WaitReply | NeverInteract | DoNotPromptForUserConsent
struct Owned(Desc);
impl Owned {
    fn empty() -> Self {
        Self(Desc {
            kind: code(b"null"),
            data: std::ptr::null_mut(),
        })
    }
    fn create(kind: &[u8; 4], bytes: &[u8]) -> Option<Self> {
        let mut d = Self::empty();
        (unsafe {
            AECreateDesc(
                code(kind),
                bytes.as_ptr().cast(),
                bytes.len() as isize,
                &mut d.0,
            )
        } == 0)
            .then_some(d)
    }
    fn bytes(&self, max: usize) -> Option<Vec<u8>> {
        let size = usize::try_from(unsafe { AEGetDescDataSize(&self.0) }).ok()?;
        if size > max {
            return None;
        }
        let mut out = vec![0; size];
        (unsafe { AEGetDescData(&self.0, out.as_mut_ptr().cast(), size as isize) } == 0)
            .then_some(out)
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { AEDisposeDesc(&mut self.0) };
    }
}
fn spec(class: &[u8; 4], container: &mut Owned, form: &[u8; 4], key: &mut Owned) -> Option<Owned> {
    let mut d = Owned::empty();
    (unsafe {
        CreateObjSpecifier(
            code(class),
            &mut container.0,
            code(form),
            &mut key.0,
            0,
            &mut d.0,
        )
    } == 0)
        .then_some(d)
}
fn window(all: bool, index: i32, id: Option<&str>) -> Option<Owned> {
    let mut root = Owned::empty();
    let (mut key, form) = if all {
        (
            Owned::create(b"abso", &code(b"all ").to_ne_bytes())?,
            b"indx",
        )
    } else if let Some(id) = id {
        if !valid_window_id(id) {
            return None;
        }
        // scripting.sdef declares uniqueID as text, not a numeric CGWindowID.
        (Owned::create(b"utf8", id.as_bytes())?, b"ID  ")
    } else if index > 0 {
        (Owned::create(b"long", &index.to_ne_bytes())?, b"indx")
    } else {
        return None;
    };
    spec(b"cwin", &mut root, form, &mut key)
}
fn property(all: bool, name: &[u8; 4], index: i32, id: Option<&str>) -> Option<Owned> {
    let mut w = window(all, index, id)?;
    let mut key = Owned::create(b"type", &code(name).to_ne_bytes())?;
    spec(b"prop", &mut w, b"prop", &mut key)
}
struct Query<'a> {
    address: Owned,
    current: &'a dyn Fn() -> bool,
    deadline: Instant,
    index: i32,
    id: Option<String>,
}
impl Query<'_> {
    fn live(&self) -> bool {
        Instant::now() < self.deadline && (self.current)() && Instant::now() < self.deadline
    }
    fn get(&self, all: bool, name: &[u8; 4], kind: &[u8; 4]) -> Option<Owned> {
        if !self.live() {
            return None;
        }
        let object = property(all, name, self.index, self.id.as_deref())?;
        self.get_object(object, kind)
    }
    fn get_object(&self, object: Owned, kind: &[u8; 4]) -> Option<Owned> {
        if !self.live() {
            return None;
        }
        let mut event = Owned::empty();
        let mut reply = Owned::empty();
        if unsafe {
            AECreateAppleEvent(
                code(b"core"),
                code(b"getd"),
                &self.address.0,
                -1,
                0,
                &mut event.0,
            )
        } != 0
        {
            return None;
        }
        if unsafe { AEPutParamDesc(&mut event.0, code(b"----"), &object.0) } != 0 {
            return None;
        }
        // Each read has at most 12 ticks (200ms). The outer bounded transaction checks its
        // deadline and cancellation before AND after; late replies cannot authorize anything.
        let ticks = (self
            .deadline
            .saturating_duration_since(Instant::now())
            .as_millis()
            * 60
            / 1000)
            .clamp(1, 12) as isize;
        if unsafe { AESendMessage(&event.0, &mut reply.0, SEND_MODE, ticks) } != 0 || !self.live() {
            return None;
        }
        let mut value = Owned::empty();
        (unsafe { AEGetParamDesc(&reply.0, code(b"----"), code(kind), &mut value.0) } == 0)
            .then_some(value)
    }
    fn text(&self, name: &[u8; 4]) -> Option<String> {
        String::from_utf8(self.get(false, name, b"utf8")?.bytes(64)?).ok()
    }
    fn bounds(&self) -> Option<Rect> {
        rectangle(&self.get(false, b"pbnd", b"qdrt")?.bytes(8)?)
    }
    /// Resolve a unique geometry once, then use the browser's stable text ID for every read.
    /// Reordering cannot silently redirect subsequent fields to a different window.
    fn select_window(&mut self, bounds: Rect) -> Option<()> {
        let all = self.all_bounds()?;
        self.index = unique_window_index(bounds, &all)?;
        let id = self.text(b"ID  ")?;
        if !valid_window_id(&id) {
            return None;
        }
        self.id = Some(id);
        Some(())
    }
    fn identity(&self) -> Option<String> {
        let id = self.text(b"ID  ")?;
        (self.id.as_ref() == Some(&id)).then_some(id)
    }
    fn active_metadata(&self) -> Option<TabMetadata> {
        let read = |name: &[u8; 4], max| {
            let mut tab = property(false, b"acTa", self.index, self.id.as_deref())?;
            let mut key = Owned::create(b"type", &code(name).to_ne_bytes())?;
            let object = spec(b"prop", &mut tab, b"prop", &mut key)?;
            String::from_utf8(self.get_object(object, b"utf8")?.bytes(max)?).ok()
        };
        let id = read(b"ID  ", 64)?;
        if !valid_window_id(&id) {
            return None;
        }
        Some(TabMetadata {
            id,
            url: read(b"URL ", 2000)?,
            title: read(b"pnam", 800).unwrap_or_default(),
        })
    }
    fn all_bounds(&self) -> Option<Vec<Rect>> {
        let list = self.get(true, b"pbnd", b"list")?;
        let mut count = 0;
        if unsafe { AECountItems(&list.0, &mut count) } != 0 || !(1..=512).contains(&count) {
            return None;
        }
        let mut bounds = Vec::with_capacity(count as usize);
        for index in 1..=count {
            if !self.live() {
                return None;
            }
            let mut item = Owned::empty();
            if unsafe {
                AEGetNthDesc(
                    &list.0,
                    index,
                    code(b"qdrt"),
                    std::ptr::null_mut(),
                    &mut item.0,
                )
            } != 0
            {
                return None;
            }
            bounds.push(rectangle(&item.bytes(8)?)?);
        }
        Some(bounds)
    }
}
fn rectangle(bytes: &[u8]) -> Option<Rect> {
    let bytes = <&[u8; 8]>::try_from(bytes).ok()?;
    let n = |at| f64::from(i16::from_ne_bytes([bytes[at], bytes[at + 1]]));
    let (top, left, bottom, right) = (n(0), n(2), n(4), n(6));
    Rect::new(left, top, right - left, bottom - top)
}
#[derive(Debug, PartialEq, Eq)]
struct TabMetadata {
    id: String,
    url: String,
    title: String,
}
fn same_tab(before: &TabMetadata, after: &TabMetadata) -> bool {
    valid_window_id(&before.id) && before == after
}
fn valid_window_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit())
}
fn unique_window_index(expected: Rect, all: &[Rect]) -> Option<i32> {
    if all.is_empty() || all.len() > 512 {
        return None;
    }
    let mut matches = all
        .iter()
        .enumerate()
        .filter(|(_, bounds)| **bounds == expected);
    let (index, _) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    i32::try_from(index + 1).ok()
}
#[allow(clippy::too_many_arguments)] // Before/after evidence deliberately stays explicit.
fn bound_mode(
    expected: Rect,
    before: Rect,
    after: Rect,
    all: &[Rect],
    id: &str,
    after_id: &str,
    mode: &str,
    after_mode: &str,
) -> Mode {
    if before != expected
        || after != expected
        || all.iter().filter(|b| **b == expected).count() != 1
        || !valid_window_id(id)
        || id != after_id
        || mode != after_mode
    {
        return Mode::Unknown;
    }
    match mode {
        "normal" => Mode::Normal,
        "incognito" => Mode::Private,
        _ => Mode::Unknown,
    }
}
pub(super) fn sample(request: &FocusRequest, bounds: Rect, current: &dyn Fn() -> bool) -> Mode {
    sample_before(
        request,
        bounds,
        current,
        Instant::now() + Duration::from_secs(2),
    )
}
/// Same fixed read-only transaction with a caller-owned absolute deadline.
pub(super) fn sample_before(
    request: &FocusRequest,
    bounds: Rect,
    current: &dyn Fn() -> bool,
    deadline: Instant,
) -> Mode {
    fn checked(
        request: &FocusRequest,
        bounds: Rect,
        current: &dyn Fn() -> bool,
        deadline: Instant,
    ) -> Option<Mode> {
        if !super::super::app_policy::has_inspected_browser_dictionary(&request.bundle)
            || request.pid <= 0
            || request.cg_window_id == 0
            || request.generation == 0
            || !current()
            || Instant::now() >= deadline
        {
            return None;
        }
        let mut q = Query {
            address: Owned::create(b"kpid", &request.pid.to_ne_bytes())?,
            current,
            deadline,
            index: 1,
            id: None,
        };
        q.select_window(bounds)?;
        let id = q.identity()?;
        let before = q.bounds()?;
        let mode = q.text(b"mode")?;
        let all = q.all_bounds()?;
        let after_id = q.identity()?;
        let after = q.bounds()?;
        let after_mode = q.text(b"mode")?;
        if !q.live() {
            return None;
        }
        Some(bound_mode(
            bounds,
            before,
            after,
            &all,
            &id,
            &after_id,
            &mode,
            &after_mode,
        ))
    }
    checked(request, bounds, current, deadline).unwrap_or(Mode::Unknown)
}
/// Read only for an explicit Save, using the same exact-window normal-mode transaction.
pub(super) fn source(
    request: &FocusRequest,
    bounds: Rect,
    current: &dyn Fn() -> bool,
) -> Option<(String, String)> {
    if sample(request, bounds, current) != Mode::Normal {
        return None;
    }
    let mut q = Query {
        address: Owned::create(b"kpid", &request.pid.to_ne_bytes())?,
        current,
        deadline: Instant::now() + Duration::from_millis(350),
        index: 1,
        id: None,
    };
    q.select_window(bounds)?;
    let id = q.identity()?;
    let before = q.bounds()?;
    let mode = q.text(b"mode")?;
    if mode != "normal" {
        return None;
    }
    let metadata = q.active_metadata()?;
    let repeated = q.active_metadata()?;
    let all = q.all_bounds()?;
    let after_id = q.identity()?;
    let after = q.bounds()?;
    let after_mode = q.text(b"mode")?;
    (q.live()
        && same_tab(&metadata, &repeated)
        && bound_mode(
            bounds,
            before,
            after,
            &all,
            &id,
            &after_id,
            &mode,
            &after_mode,
        ) == Mode::Normal)
        .then_some((metadata.title, metadata.url))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nonfirst_window_selection_is_unique_and_never_defaults_to_window_one() {
        let first = Rect::new(0., 0., 100., 100.).unwrap();
        let second = Rect::new(-500., 200., 400., 300.).unwrap();
        assert_eq!(unique_window_index(second, &[first, second]), Some(2));
        assert_eq!(unique_window_index(second, &[first]), None);
        assert_eq!(unique_window_index(second, &[second, second]), None);
        assert_eq!(unique_window_index(second, &[]), None);
    }

    #[test]
    fn a_nonfirst_private_window_never_inherits_its_normal_sibling_mode() {
        let first = Rect::new(0., 0., 100., 100.).unwrap();
        let second = Rect::new(-500., 200., 400., 300.).unwrap();
        let all = [first, second];
        assert_eq!(unique_window_index(second, &all), Some(2));
        assert_eq!(
            bound_mode(
                second,
                second,
                second,
                &all,
                "43",
                "43",
                "incognito",
                "incognito"
            ),
            Mode::Private
        );
        assert_eq!(
            bound_mode(
                second,
                first,
                second,
                &all,
                "42",
                "43",
                "normal",
                "incognito"
            ),
            Mode::Unknown
        );
        assert_eq!(unique_window_index(second, &[second, first]), Some(1));
        assert_eq!(unique_window_index(second, &vec![first; 513]), None);
    }

    #[test]
    fn saved_metadata_refuses_changed_tabs_urls_or_titles() {
        let original = TabMetadata {
            id: "123".into(),
            url: "https://example.test/lesson".into(),
            title: "Lesson".into(),
        };
        assert!(same_tab(&original, &original));
        for changed in [
            TabMetadata {
                id: "124".into(),
                url: original.url.clone(),
                title: original.title.clone(),
            },
            TabMetadata {
                id: original.id.clone(),
                url: "https://example.test/other".into(),
                title: original.title.clone(),
            },
            TabMetadata {
                id: original.id.clone(),
                url: original.url.clone(),
                title: "Other".into(),
            },
        ] {
            assert!(!same_tab(&original, &changed));
        }
        for id in ["", "12x", " 123", "123\n", "123456789012345678901"] {
            let invalid = TabMetadata {
                id: id.into(),
                url: original.url.clone(),
                title: original.title.clone(),
            };
            assert!(!same_tab(&invalid, &invalid));
        }
    }

    #[test]
    fn expired_or_cancelled_display_checks_return_before_constructing_native_queries() {
        let request = FocusRequest {
            pid: 42,
            bundle: "com.google.Chrome".into(),
            launch: "123".into(),
            cg_window_id: 7,
            generation: 1,
        };
        let bounds = Rect::new(0., 0., 100., 100.).unwrap();
        assert_eq!(
            sample_before(
                &request,
                bounds,
                &|| true,
                Instant::now() - Duration::from_millis(1)
            ),
            Mode::Unknown
        );
        assert_eq!(
            sample_before(
                &request,
                bounds,
                &|| false,
                Instant::now() + Duration::from_millis(200)
            ),
            Mode::Unknown
        );
    }
    #[test]
    fn public_sdk_abi_and_send_flags_are_explicitly_no_prompt() {
        assert_eq!(std::mem::size_of::<Desc>(), 12);
        assert_eq!(std::mem::align_of::<Desc>(), 2);
        assert_eq!(SEND_MODE & 0x20000, 0x20000);
        assert_eq!(SEND_MODE & 0x30, 0x10);
    }
    #[test]
    fn bounds_identity_and_unique_geometry_all_bind_mode() {
        let r = Rect::new(-1440., -200., 1200., 800.).unwrap();
        assert_eq!(
            bound_mode(r, r, r, &[r], "42", "42", "normal", "normal"),
            Mode::Normal
        );
        assert_eq!(
            bound_mode(r, r, r, &[r], "42", "42", "incognito", "incognito"),
            Mode::Private
        );
        assert_eq!(
            bound_mode(r, r, r, &[r, r], "42", "42", "normal", "normal"),
            Mode::Unknown
        );
        assert_eq!(
            bound_mode(r, r, r, &[r], "42", "43", "normal", "normal"),
            Mode::Unknown
        );
        assert_eq!(
            bound_mode(r, r, r, &[r], "42", "42", "normal", "incognito"),
            Mode::Unknown
        );
    }
    #[test]
    fn public_qdrect_layout_keeps_negative_origins_and_rejects_malformed() {
        let bytes = [-200i16, -1440, 600, -240]
            .into_iter()
            .flat_map(i16::to_ne_bytes)
            .collect::<Vec<_>>();
        assert_eq!(rectangle(&bytes), Rect::new(-1440., -200., 1200., 800.));
        assert!(rectangle(&bytes[..7]).is_none());
        assert!(rectangle(&[0; 8]).is_none());
    }
}
