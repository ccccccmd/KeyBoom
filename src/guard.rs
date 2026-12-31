//! A single opt-in session follows foreground edit notifications. No keyboard
//! hook, text retrieval, clipboard access or per-event logging.
use crate::{
    engine::Pipe,
    fx::Theme,
    input::{Hit, Kind},
};
use std::{
    cell::RefCell,
    mem::size_of,
    sync::{
        atomic::{AtomicU32, Ordering},
        mpsc::{self, SyncSender},
        Arc, Weak,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{implement, Result, PWSTR},
    Win32::{
        Foundation::*,
        System::{Com::*, SystemInformation::GetTickCount, Threading::*},
        UI::{Accessibility::*, Input::KeyboardAndMouse::IsWindowEnabled, WindowsAndMessaging::*},
    },
};

pub const MONITOR: u32 = WM_APP + 22;
pub const STATUS: u32 = WM_APP + 20;
const EM_GETPASSWORDCHAR: u32 = 0xd2;
const MAX_AGE: Duration = Duration::from_millis(80);
const VT_BOOL: u16 = 11;
static NEXT_ID: AtomicU32 = AtomicU32::new(1);
// Only the isolated, self-launched fixture enables these aggregate counters.
static NOTICES: AtomicU32 = AtomicU32::new(0);
static ELIGIBLE: AtomicU32 = AtomicU32::new(0);
static PASSED: AtomicU32 = AtomicU32::new(0);
pub(crate) fn counts() -> [u32; 3] {
    [&NOTICES, &ELIGIBLE, &PASSED].map(|v| v.swap(0, Ordering::Relaxed))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Field {
    edit: usize,
    root: usize,
    pid: u32,
    tid: u32,
    kind: KindOfField,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum KindOfField {
    Edit,
    Rich,
    Hosted,
}
#[derive(Clone, Copy)]
pub enum Scope {
    All,
    Test([u32; 2]),
}
impl Scope {
    fn allows(self, pid: u32) -> bool {
        match self {
            Self::All => true,
            Self::Test(ids) => ids.contains(&pid),
        }
    }
    pub fn testing(self) -> bool {
        matches!(self, Self::Test(_))
    }
}

fn class_kind(class: &str) -> Option<KindOfField> {
    if class.eq_ignore_ascii_case("Edit") {
        Some(KindOfField::Edit)
    } else if supported(class) {
        Some(KindOfField::Rich)
    } else if [
        "Chrome_RenderWidgetHostHWND",
        "Chrome_WidgetWin_1",
        "Microsoft.UI.Content.DesktopChildSiteBridge",
        "Windows.UI.Input.InputSite.WindowClass",
        "Windows.UI.Core.CoreWindow",
        "MozillaWindowClass",
    ]
    .contains(&class)
    {
        Some(KindOfField::Hosted)
    } else {
        None
    }
}

fn exclusions() -> std::io::Result<Vec<String>> {
    use std::{fs, io::ErrorKind};
    let path = std::env::current_exe()?.with_file_name("KeyBoom-Exclude.txt");
    let mut rules = vec![
        "consent.exe",
        "logonui.exe",
        "credentialuibroker.exe",
        "keepass.exe",
        "keepassxc.exe",
        "bitwarden.exe",
        "1password.exe",
        "mstsc.exe",
        "windowsterminal.exe",
        "conhost.exe",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<Vec<_>>();
    match fs::read_to_string(path) {
        Ok(s) => {
            for line in s.trim_start_matches('\u{feff}').lines().map(str::trim) {
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if !line.to_ascii_lowercase().ends_with(".exe")
                    || line.contains(['/', '\\', '*', '?'])
                {
                    return Err(std::io::Error::new(
                        ErrorKind::InvalidData,
                        "Invalid exclusion",
                    ));
                }
                rules.push(line.to_owned())
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    Ok(rules)
}

fn allowed_process(pid: u32, rules: &[String]) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut path = [0u16; 1024];
        let mut n = path.len() as u32;
        let ok =
            QueryFullProcessImageNameW(p, PROCESS_NAME_FORMAT(0), PWSTR(path.as_mut_ptr()), &mut n)
                .is_ok();
        let _ = CloseHandle(p);
        if !ok || n == 0 {
            return false;
        }
        let name = path[..n as usize]
            .rsplit(|c| *c == 92)
            .next()
            .unwrap_or_default();
        let Ok(exe) = String::from_utf16(name) else {
            return false;
        };
        !rules.iter().any(|rule| rule.eq_ignore_ascii_case(&exe))
    }
}

fn supported(class: &str) -> bool {
    [
        "Edit",
        "RichEdit20W",
        "RICHEDIT50W",
        "RichEditD2DPT",
        "RichEditD2D",
    ]
    .iter()
    .any(|s| class.eq_ignore_ascii_case(s))
}
fn plain_style(style: i32) -> bool {
    style != 0 && style & (ES_PASSWORD | ES_READONLY | WS_DISABLED.0 as i32) == 0
}

impl Field {
    fn hwnd(self) -> HWND {
        HWND(self.edit as _)
    }
    pub fn current(scope: Scope) -> Option<Self> {
        unsafe {
            let root = GetForegroundWindow();
            let mut pid = 0;
            let tid = GetWindowThreadProcessId(root, Some(&mut pid));
            if tid == 0 || pid == 0 || pid == std::process::id() || !scope.allows(pid) {
                return None;
            }
            let mut info = GUITHREADINFO {
                cbSize: size_of::<GUITHREADINFO>() as u32,
                ..Default::default()
            };
            GetGUIThreadInfo(tid, &mut info).ok()?;
            let edit = info.hwndFocus;
            if edit.0.is_null() || GetAncestor(edit, GA_ROOT) != root {
                return None;
            }
            let mut class = [0u16; 64];
            let n = GetClassNameW(edit, &mut class);
            if n <= 0 {
                return None;
            }
            let kind = class_kind(&String::from_utf16_lossy(&class[..n as usize]))?;
            let mut edit_pid = 0;
            let edit_tid = GetWindowThreadProcessId(edit, Some(&mut edit_pid));
            if edit_pid != pid || edit_tid == 0 {
                return None;
            }
            let f = Self {
                edit: edit.0 as usize,
                root: root.0 as usize,
                pid,
                tid: edit_tid,
                kind,
            };
            f.focused().then_some(f)
        }
    }
    pub fn process(self) -> u32 {
        self.pid
    }

    // Native checks only, including a final check just before Present. No calls
    // to foreign window procedures on the renderer or the UI thread.
    pub(crate) fn focused(self) -> bool {
        unsafe {
            let h = self.hwnd();
            let mut pid = 0;
            let mut info = GUITHREADINFO {
                cbSize: size_of::<GUITHREADINFO>() as u32,
                ..Default::default()
            };
            GetForegroundWindow().0 as usize == self.root
                && GetWindowThreadProcessId(h, Some(&mut pid)) == self.tid
                && pid == self.pid
                && GetGUIThreadInfo(self.tid, &mut info).is_ok()
                && info.hwndFocus == h
                && info.hwndActive.0 as usize == self.root
                && info.flags.0 & !GUI_CARETBLINKING.0 == 0
                && IsWindowVisible(h).as_bool()
                && IsWindowEnabled(h).as_bool()
                && (self.kind == KindOfField::Hosted || plain_style(GetWindowLongW(h, GWL_STYLE)))
        }
    }
    fn no_mask(self) -> bool {
        if self.kind == KindOfField::Hosted {
            return true;
        }
        let mut mask = usize::MAX;
        unsafe {
            SendMessageTimeoutW(
                self.hwnd(),
                EM_GETPASSWORDCHAR,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT | SMTO_BLOCK,
                20,
                Some(&mut mask),
            )
            .0 != 0
                && mask == 0
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Origin {
    Focus,
    Native,
    Automation,
}
#[derive(Clone, Copy)]
struct Change {
    field: Option<Field>,
    epoch: u64,
    at: Instant,
    origin: Origin,
    theme: Theme,
}

#[implement(IUIAutomationEventHandler)]
struct TextSignal {
    sender: Weak<SyncSender<Change>>,
    template: Change,
}
impl IUIAutomationEventHandler_Impl for TextSignal_Impl {
    fn HandleAutomationEvent(
        &self,
        _: Option<&IUIAutomationElement>,
        id: UIA_EVENT_ID,
    ) -> Result<()> {
        if id == UIA_Text_TextChangedEventId {
            if let Some(tx) = self.sender.upgrade() {
                let _ = tx.try_send(Change {
                    at: Instant::now(),
                    origin: Origin::Automation,
                    ..self.template
                });
            }
        }
        Ok(())
    }
}
struct Selection {
    field: Field,
    epoch: u64,
    element: IUIAutomationElement,
    listener: Option<IUIAutomationEventHandler>,
}
struct Probe {
    ui: IUIAutomation2,
    properties: IUIAutomationCacheRequest,
    selection: Option<Selection>,
    sender: Weak<SyncSender<Change>>,
    excluded: Vec<String>,
}
fn explicit_false(v: &windows::core::VARIANT) -> bool {
    unsafe { v.as_raw().Anonymous.Anonymous.vt == VT_BOOL && bool::try_from(v).ok() == Some(false) }
}
impl Probe {
    fn new(sender: Weak<SyncSender<Change>>, excluded: Vec<String>) -> Result<Self> {
        unsafe {
            let ui: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            ui.SetConnectionTimeout(100)?;
            ui.SetTransactionTimeout(50)?;
            let properties = ui.CreateCacheRequest()?;
            for id in [
                UIA_ControlTypePropertyId,
                UIA_ProcessIdPropertyId,
                UIA_NativeWindowHandlePropertyId,
                UIA_IsPasswordPropertyId,
                UIA_HasKeyboardFocusPropertyId,
                UIA_IsEnabledPropertyId,
                UIA_IsOffscreenPropertyId,
            ] {
                properties.AddProperty(id)?;
            }
            Ok(Self {
                ui,
                properties,
                selection: None,
                sender,
                excluded,
            })
        }
    }
    fn detach(&mut self) {
        if let Some(Selection {
            element,
            listener: Some(l),
            ..
        }) = self.selection.take()
        {
            unsafe {
                let _ =
                    self.ui
                        .RemoveAutomationEventHandler(UIA_Text_TextChangedEventId, &element, &l);
            }
        }
    }
    fn verified(&mut self, change: Change) -> Result<bool> {
        let Some(field) = change.field else {
            self.detach();
            return Ok(false);
        };
        let same = self
            .selection
            .as_ref()
            .is_some_and(|s| s.epoch == change.epoch && s.field == field);
        if !same {
            self.detach();
        }
        if !field.focused() || !field.no_mask() {
            return Ok(false);
        }
        unsafe {
            if let Some(s) = &self.selection {
                // Cache identity only. Never reuse a previous password decision.
                if field.kind == KindOfField::Hosted {
                    let current = self.ui.GetFocusedElementBuildCache(&self.properties)?;
                    if !self.ui.CompareElements(&s.element, &current)?.as_bool()
                        || !current.CachedHasKeyboardFocus()?.as_bool()
                        || current.CachedIsOffscreen()?.as_bool()
                        || !current.CachedIsEnabled()?.as_bool()
                    {
                        return Ok(false);
                    }
                }
                let password = s
                    .element
                    .GetCurrentPropertyValueEx(UIA_IsPasswordPropertyId, true)?;
                return Ok(explicit_false(&password) && field.focused());
            }
            if !allowed_process(field.pid, &self.excluded) {
                return Ok(false);
            }
            let hosted = field.kind == KindOfField::Hosted;
            let element = if hosted {
                self.ui.GetFocusedElementBuildCache(&self.properties)?
            } else {
                self.ui
                    .ElementFromHandleBuildCache(field.hwnd(), &self.properties)?
            };
            let control = element.CachedControlType()?;
            if element.CachedProcessId()? as u32 != field.pid
                || !element.CachedHasKeyboardFocus()?.as_bool()
                || !element.CachedIsEnabled()?.as_bool()
                || element.CachedIsOffscreen()?.as_bool()
                || !explicit_false(
                    &element.GetCachedPropertyValueEx(UIA_IsPasswordPropertyId, true)?,
                )
            {
                return Ok(false);
            }
            if hosted {
                // A browser document may contain a password field. Subscribe
                // only to an identified editable child, never to the document.
                if control != UIA_EditControlTypeId
                    || !explicit_false(
                        &element.GetCurrentPropertyValueEx(UIA_ValueIsReadOnlyPropertyId, true)?,
                    )
                {
                    return Ok(false);
                }
            } else if element.CachedNativeWindowHandle()? != field.hwnd()
                || ![UIA_EditControlTypeId, UIA_DocumentControlTypeId].contains(&control)
            {
                return Ok(false);
            }
            let mut listener = None;
            if field.kind != KindOfField::Edit {
                let handler: IUIAutomationEventHandler = TextSignal {
                    sender: self.sender.clone(),
                    template: change,
                }
                .into();
                if self
                    .ui
                    .AddAutomationEventHandler(
                        UIA_Text_TextChangedEventId,
                        &element,
                        TreeScope_Element,
                        None,
                        &handler,
                    )
                    .is_ok()
                {
                    listener = Some(handler);
                } else if hosted {
                    return Ok(false);
                }
            }
            self.selection = Some(Selection {
                element,
                listener,
                field,
                epoch: change.epoch,
            });
            Ok(field.focused())
        }
    }
}
impl Drop for Probe {
    fn drop(&mut self) {
        self.detach();
    }
}
// The visual travels between a few anchors. Neither its position nor its colour
// encodes what the user typed. There is no key-to-position map in this path.
#[derive(Default)]
pub(crate) struct Rhythm {
    tail: Option<(Instant, [f32; 2])>,
    count: u32,
    last_burst: Option<Instant>,
}
impl Rhythm {
    pub(crate) fn next(&mut self, at: Instant) -> Hit {
        let gap = self.tail.map(|(t, _)| at.saturating_duration_since(t));
        if gap.is_none_or(|g| g > Duration::from_millis(960)) {
            self.count = 0;
        }
        let from = self.tail.and_then(|(t, p)| {
            (at.saturating_duration_since(t) <= Duration::from_millis(370)).then_some(p)
        });
        let i = self.count % 12;
        let x = if i < 6 { i } else { 11 - i };
        let xy = [
            0.24 + 0.104 * x as f32,
            0.55 + [
                -0.035, 0.018, 0.052, -0.012, -0.067, 0.015, 0.08, 0.036, -0.018, 0.044, 0.005,
                -0.072,
            ][i as usize],
        ];
        self.count = self.count.saturating_add(1);
        self.tail = Some((at, xy));
        let burst = self.count.is_multiple_of(30)
            && self
                .last_burst
                .is_none_or(|t| at.saturating_duration_since(t) >= Duration::from_secs(15));
        if burst {
            self.last_burst = Some(at);
        }
        Hit {
            xy,
            from,
            combo: self.count,
            burst,
            kind: if burst { Kind::Enter } else { Kind::Normal },
        }
    }
}

struct Route {
    scope: Scope,
    current: Option<Field>,
    pipe: Pipe,
    tx: Arc<SyncSender<Change>>,
    theme: Theme,
    control: HWND,
    id: u32,
    since: u32,
}
impl Route {
    fn reset(&mut self, next: Option<Field>, time: u32) {
        self.pipe.clear();
        self.since = time;
        self.current = next;
        if next.is_some() {
            unsafe {
                let _ = PostMessageW(self.control, MONITOR, WPARAM(self.id as usize), LPARAM(0));
            }
        }
        self.queue(Origin::Focus);
    }
    fn queue(&self, origin: Origin) {
        let _ = self.tx.try_send(Change {
            field: self.current,
            at: Instant::now(),
            epoch: self.pipe.epoch(),
            theme: self.theme,
            origin,
        });
    }
}
thread_local! {static ROUTE:RefCell<Option<Route>>=const{RefCell::new(None)};}

fn fresh(now: u32, time: u32, since: u32) -> bool {
    (now.wrapping_sub(time) as i32).max(0) <= 80 && (time.wrapping_sub(since) as i32) >= 0
}

unsafe extern "system" fn event(
    _: HWINEVENTHOOK,
    kind: u32,
    h: HWND,
    object: i32,
    child: i32,
    _: u32,
    time: u32,
) {
    ROUTE.with_borrow_mut(|slot| {
        let Some(r) = slot else { return };
        let target = r.current.is_some_and(|f| f.hwnd() == h);
        let field_object = object == OBJID_CLIENT.0 || object == OBJID_WINDOW.0;
        match kind {
            EVENT_SYSTEM_FOREGROUND | EVENT_OBJECT_FOCUS => {
                if kind == EVENT_OBJECT_FOCUS && GetAncestor(h, GA_ROOT) != GetForegroundWindow() {
                    return;
                }
                let next = Field::current(r.scope);
                if next.is_some() || r.current.is_some() {
                    r.reset(next, time);
                }
            }
            EVENT_SYSTEM_DESKTOPSWITCH => r.reset(None, time),
            EVENT_OBJECT_DESTROY | EVENT_OBJECT_HIDE
                if field_object
                    && (target || r.current.is_some_and(|f| f.root == h.0 as usize)) =>
            {
                r.reset(None, time)
            }
            EVENT_OBJECT_STATECHANGE if target && field_object => {
                r.reset(Field::current(r.scope), time)
            }
            EVENT_OBJECT_VALUECHANGE if child == 0 && field_object && !h.0.is_null() => {
                // An accessibility focus notification may arrive after an edit.
                // Only rediscover the foreground source, never a background field.
                if !target {
                    if GetAncestor(h, GA_ROOT) != GetForegroundWindow() {
                        return;
                    }
                    let Some(next) = Field::current(r.scope).filter(|f| f.hwnd() == h) else {
                        return;
                    };
                    r.reset(Some(next), time);
                }
                let Some(f) = r.current else { return };
                if f.kind == KindOfField::Hosted {
                    return;
                }
                if r.scope.testing() {
                    NOTICES.fetch_add(1, Ordering::Relaxed);
                }
                if !f.focused() {
                    r.reset(None, time);
                    return;
                }
                if !fresh(GetTickCount(), time, r.since) {
                    return;
                }
                if r.scope.testing() {
                    ELIGIBLE.fetch_add(1, Ordering::Relaxed);
                }
                r.queue(Origin::Native);
            }
            _ => {}
        }
    });
}

pub struct Session {
    id: u32,
    hooks: Vec<HWINEVENTHOOK>,
}
impl Drop for Session {
    fn drop(&mut self) {
        ROUTE.with_borrow_mut(|slot| {
            if let Some(r) = slot.take() {
                r.pipe.clear()
            }
        });
        for h in self.hooks.drain(..) {
            unsafe {
                let _ = UnhookWinEvent(h);
            }
        }
    }
}

impl Session {
    pub fn matches(&self, id: usize) -> bool {
        self.id as usize == id
    }
    pub fn refresh(&self, theme: Theme) {
        ROUTE.with_borrow_mut(|slot| {
            if let Some(r) = slot {
                r.theme = theme;
                r.reset(Field::current(r.scope), unsafe { GetTickCount() });
            }
        });
    }
    pub fn start(control: HWND, pipe: Pipe, theme: Theme, scope: Scope) -> Option<Self> {
        let excluded = exclusions().ok()?;
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let mut s = Self {
            id,
            hooks: Vec::new(),
        };
        for kind in [
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_DESKTOPSWITCH,
            EVENT_OBJECT_FOCUS,
            EVENT_OBJECT_DESTROY,
            EVENT_OBJECT_HIDE,
            EVENT_OBJECT_STATECHANGE,
            EVENT_OBJECT_VALUECHANGE,
        ] {
            let hook = unsafe {
                SetWinEventHook(kind, kind, None, Some(event), 0, 0, WINEVENT_OUTOFCONTEXT)
            };
            if hook.0.is_null() {
                return None;
            }
            s.hooks.push(hook);
        }
        let (sender, rx) = mpsc::sync_channel::<Change>(16);
        let tx = Arc::new(sender);
        let weak = Arc::downgrade(&tx);
        ROUTE.with_borrow_mut(|slot| {
            *slot = Some(Route {
                scope,
                current: None,
                pipe: pipe.clone(),
                tx,
                theme,
                control,
                id,
                since: 0,
            })
        });
        let hwnd = control.0 as usize;
        thread::Builder::new()
            .name("field-check".into())
            .spawn(move || unsafe {
                let initialized = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                let probe = if initialized {
                    Probe::new(weak, excluded).ok()
                } else {
                    None
                };
                let _ = PostMessageW(
                    HWND(hwnd as _),
                    STATUS,
                    WPARAM(id as usize),
                    LPARAM(probe.is_some() as isize),
                );
                if let Some(mut p) = probe {
                    let mut rhythm = Rhythm::default();
                    let mut epoch = 0;
                    let mut last: Option<(Origin, Instant)> = None;
                    while let Ok(c) = rx.recv() {
                        if c.epoch != pipe.epoch() {
                            continue;
                        }
                        if epoch != c.epoch {
                            epoch = c.epoch;
                            last = None;
                            rhythm = Rhythm::default();
                        }
                        if matches!(c.origin, Origin::Focus) {
                            if !p.verified(c).unwrap_or(false) {
                                p.detach();
                            }
                            continue;
                        }
                        let Some(field) = c.field else { continue };
                        if c.at.elapsed() > MAX_AGE
                            || !p.verified(c).unwrap_or(false)
                            || c.at.elapsed() > MAX_AGE
                        {
                            if c.epoch == pipe.epoch() {
                                pipe.clear();
                            }
                            p.detach();
                            continue;
                        }
                        if c.epoch != pipe.epoch() {
                            continue;
                        }
                        if last.is_some_and(|(origin, t)| {
                            origin != c.origin
                                && c.at.saturating_duration_since(t) < Duration::from_millis(40)
                        }) {
                            continue;
                        }
                        last = Some((c.origin, c.at));
                        let hit = rhythm.next(c.at);
                        if scope.testing() {
                            PASSED.fetch_add(1, Ordering::Relaxed);
                        }
                        pipe.guarded(hit, c.at, c.theme, c.epoch, field);
                    }
                }
                if initialized {
                    CoUninitialize();
                }
            })
            .ok()?;
        s.refresh(theme);
        Some(s)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn excluded_process_never_becomes_eligible() {
        let pid = std::process::id();
        let exe = std::env::current_exe().unwrap();
        let name = exe
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_ascii_uppercase();
        assert!(allowed_process(pid, &[]));
        assert!(!allowed_process(pid, &[name]));
        assert!(!allowed_process(0, &[]));
    }
    #[test]
    fn missing_password_property_is_not_a_negative() {
        use windows::core::VARIANT;
        assert!(explicit_false(&VARIANT::from(false)));
        assert!(!explicit_false(&VARIANT::from(true)));
        assert!(!explicit_false(&VARIANT::from(0i32)));
        assert!(!explicit_false(&VARIANT::default()));
    }
    #[test]
    fn focus_and_timestamp_gate() {
        assert!(!fresh(100, 90, 91));
        assert!(!fresh(190, 90, 80));
        assert!(fresh(8, u32::MAX - 5, u32::MAX - 10));
        assert!(Scope::Test([3, 4]).allows(4));
        assert!(!Scope::Test([3, 4]).allows(5));
        assert!(Scope::All.allows(5));
    }
    #[test]
    fn restricted_classes_and_styles() {
        assert!(supported("Edit") && supported("RichEditD2DPT"));
        assert!(!supported("Chrome_RenderWidgetHostHWND") && !supported("PasswordBox"));
        assert!(!plain_style(0));
        let edit = WS_CHILD.0 as i32;
        assert!(plain_style(edit));
        assert!(!plain_style(edit | ES_PASSWORD));
        assert!(!plain_style(edit | ES_READONLY));
    }
    #[test]
    fn everyday_cooldown() {
        let start = Instant::now();
        let mut rhythm = Rhythm::default();
        for i in 1..=120 {
            let h = rhythm.next(start + Duration::from_millis(200 * i));
            assert_eq!(h.burst, i == 30 || i == 120);
        }
        let after = rhythm.next(start + Duration::from_secs(26));
        assert_eq!((after.combo, after.from), (1, None))
    }
}
