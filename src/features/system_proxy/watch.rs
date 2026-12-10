//! The system says when its proxy settings change.
//!
//! The settings of the network services live in the dynamic store of the
//! system (`SystemConfiguration`). Watching them there costs nothing while
//! nothing happens: no process is started and nothing is read until the system
//! says that something changed.

use std::ffi::{c_char, c_long, c_void};

use futures::channel::mpsc::{unbounded, UnboundedReceiver, UnboundedSender};

/// The keys of the dynamic store that hold the proxy settings: what every
/// network service has stored, and what the system makes of it.
///
/// These have to be there: without them the watch would never say anything.
const PATTERNS: [&str; 2] = [
    "Setup:/Network/Service/[^/]+/Proxies",
    "State:/Network/Global/Proxies",
];

/// The keys that hold the DNS servers of the network services.
///
/// A system that stores no DNS server has no such key; the watch is still
/// right for the proxy settings, and it says when a key appears later.
const DNS_PATTERN: &str = "Setup:/Network/Service/[^/]+/DNS";

/// The name the store is known by in the system.
const NAME: &str = "ClashHub";

/// The encoding of the texts handed to the system: UTF-8.
const UTF8: u32 = 0x0800_0100;

/// The source of the run loop, handed to the thread that runs it.
struct Source(*mut c_void);

// SAFETY: a run loop source is not tied to the thread that made it: it may be
// added to the run loop of any thread, and it is only touched there.
unsafe impl Send for Source {}

impl Source {
    /// The source itself.
    fn into_raw(self) -> *mut c_void {
        self.0
    }
}

/// What the system calls when a key it watches changed.
type CallBack = extern "C" fn(store: *mut c_void, changed: *const c_void, info: *mut c_void);

/// What the store keeps of the one who made it.
#[repr(C)]
struct StoreContext {
    version: c_long,
    info: *mut c_void,
    retain: Option<extern "C" fn(*const c_void) -> *const c_void>,
    release: Option<extern "C" fn(*const c_void)>,
    copy_description: Option<extern "C" fn(*const c_void) -> *const c_void>,
}

/// How an array of the system treats what it holds.
#[repr(C)]
struct ArrayCallBacks {
    version: c_long,
    retain: *const c_void,
    release: *const c_void,
    copy_description: *const c_void,
    equal: *const c_void,
}

#[link(name = "SystemConfiguration", kind = "framework")]
extern "C" {
    fn SCDynamicStoreCreate(
        allocator: *const c_void,
        name: *const c_void,
        callout: CallBack,
        context: *mut StoreContext,
    ) -> *mut c_void;
    fn SCDynamicStoreSetNotificationKeys(
        store: *mut c_void,
        keys: *const c_void,
        patterns: *const c_void,
    ) -> u8;
    fn SCDynamicStoreCreateRunLoopSource(
        allocator: *const c_void,
        store: *mut c_void,
        order: c_long,
    ) -> *mut c_void;
    fn SCDynamicStoreCopyKeyList(store: *mut c_void, pattern: *const c_void) -> *const c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFRunLoopDefaultMode: *const c_void;
    static kCFTypeArrayCallBacks: ArrayCallBacks;
    fn CFStringCreateWithCString(
        allocator: *const c_void,
        text: *const c_char,
        encoding: u32,
    ) -> *const c_void;
    fn CFArrayCreate(
        allocator: *const c_void,
        items: *const *const c_void,
        count: c_long,
        callbacks: *const ArrayCallBacks,
    ) -> *const c_void;
    fn CFArrayGetCount(array: *const c_void) -> c_long;
    fn CFRunLoopGetCurrent() -> *mut c_void;
    fn CFRunLoopAddSource(run_loop: *mut c_void, source: *mut c_void, mode: *const c_void);
    fn CFRunLoopRun();
}

/// A text of the system.
///
/// The string the system makes is never released: a handful of them lives as
/// long as the program does.
fn text(value: &str) -> Result<*const c_void, String> {
    let bytes = std::ffi::CString::new(value).map_err(|_| format!("文字里有 NUL：{value}"))?;
    // SAFETY: the text is a C string that outlives the call.
    let made = unsafe { CFStringCreateWithCString(std::ptr::null(), bytes.as_ptr(), UTF8) };
    if made.is_null() {
        return Err(format!("系统读不了这段文字：{value}"));
    }
    Ok(made)
}

/// How many keys of the store match the pattern.
fn count_of(store: *mut c_void, pattern: &str) -> Result<c_long, String> {
    let pattern = text(pattern)?;
    // SAFETY: the store is alive; the list it makes is only counted here.
    let list = unsafe { SCDynamicStoreCopyKeyList(store, pattern) };
    if list.is_null() {
        return Ok(0);
    }
    // SAFETY: the list is the array the call above made.
    Ok(unsafe { CFArrayGetCount(list) })
}

/// What the system calls when a key changed.
extern "C" fn changed(_store: *mut c_void, _keys: *const c_void, info: *mut c_void) {
    // SAFETY: `info` is the sender `watch` leaked; it lives as long as the
    // program does.
    let sender = unsafe { &*(info as *const UnboundedSender<()>) };
    let _ = sender.unbounded_send(());
}

/// Starts watching the proxy settings of the system.
///
/// The receiver gets a signal every time the settings changed. Nothing is
/// asked of the system until then: the watch costs one run loop that sleeps.
pub fn watch() -> Result<UnboundedReceiver<()>, String> {
    let (sender, receiver) = unbounded::<()>();
    let name = text(NAME)?;
    let patterns: Vec<*const c_void> = PATTERNS
        .iter()
        .copied()
        .chain([DNS_PATTERN])
        .map(text)
        .collect::<Result<_, _>>()?;
    // SAFETY: the array holds as many pointers as the list has, and they are
    // alive (they are never released).
    let array = unsafe {
        CFArrayCreate(
            std::ptr::null(),
            patterns.as_ptr(),
            patterns.len() as c_long,
            &kCFTypeArrayCallBacks,
        )
    };
    if array.is_null() {
        return Err("系统造不出要看的键的列表".to_string());
    }
    // The sender lives as long as the program does: the system keeps the
    // pointer and calls it whenever something changes.
    let info = Box::into_raw(Box::new(sender)) as *mut c_void;
    let mut context = StoreContext {
        version: 0,
        info,
        retain: None,
        release: None,
        copy_description: None,
    };
    // SAFETY: the context is only read while the call makes the store.
    let store = unsafe { SCDynamicStoreCreate(std::ptr::null(), name, changed, &mut context) };
    if store.is_null() {
        return Err("系统不让看它的网络设置".to_string());
    }
    // The keys have to be there: a pattern that matches nothing would never
    // say anything, and the guard would think all is well.
    for pattern in PATTERNS {
        if count_of(store, pattern)? == 0 {
            return Err(format!("系统里没有「{pattern}」这样的键"));
        }
    }
    // SAFETY: the store was just made and is alive.
    let accepted = unsafe { SCDynamicStoreSetNotificationKeys(store, std::ptr::null(), array) };
    if accepted == 0 {
        return Err("系统不接受要看的键".to_string());
    }
    // SAFETY: same.
    let made = unsafe { SCDynamicStoreCreateRunLoopSource(std::ptr::null(), store, 0) };
    if made.is_null() {
        return Err("系统造不出等待变化的那条线".to_string());
    }
    let source = Source(made);
    // The source is added to the run loop of a thread of its own, which then
    // sleeps until the system says that something changed. The source is never
    // released, so it stays alive as long as the program does.
    std::thread::spawn(move || {
        let source = source.into_raw();
        // SAFETY: the source is alive; the run loop of this thread keeps it.
        unsafe {
            CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopDefaultMode);
            CFRunLoopRun();
        }
    });
    Ok(receiver)
}

#[cfg(test)]
mod tests {
    /// The system can be watched: the store is there, the keys of the proxy
    /// settings are in it, and the system accepts to say when they change.
    ///
    /// `watch` says so itself when one of these is not true, so this says
    /// the patterns are right for this system.
    #[test]
    fn the_system_can_be_watched() {
        let _changes = super::watch().expect("the settings of the system can be watched");
    }
}
