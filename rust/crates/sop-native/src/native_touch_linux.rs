//! Conservative Linux equivalent of the initial primary-pointer query.
//! A hybrid desktop waits for its first real touch. No device file is opened.
#[derive(Default)]
struct Pointers {
    screen: bool,
    fine: bool,
}

impl Pointers {
    fn add(&mut self, active: &[u8], seat: Option<&[u8]>, screen: bool, fine: bool, ignored: bool) {
        if !ignored && seat.unwrap_or(b"seat0") == active {
            self.screen |= screen;
            self.fine |= fine;
        }
    }
    fn coarse(self) -> bool {
        self.screen && !self.fine
    }
}

#[cfg(target_os = "linux")]
pub(super) fn detect() -> bool {
    use libudev_sys as ud;
    use std::{ffi::CStr, os::unix::ffi::OsStrExt};
    let seat = std::env::var_os("XDG_SEAT")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "seat0".into());
    if std::env::var_os("SSH_CONNECTION").is_some() {
        return false;
    }
    let mut pointers = Pointers::default();
    // SAFETY: all handles are local to this query. The enumerator owns the
    // list and its names until unref. Property strings are borrowed only
    // inside the owning device's lifetime. Release in reverse order.
    unsafe {
        let ctx = ud::udev_new();
        if ctx.is_null() {
            return false;
        }
        let scan = ud::udev_enumerate_new(ctx);
        if scan.is_null() {
            ud::udev_unref(ctx);
            return false;
        }
        let mut complete = ud::udev_enumerate_add_match_subsystem(scan, c"input".as_ptr()) == 0
            && ud::udev_enumerate_scan_devices(scan) == 0;
        if complete {
            let mut entry = ud::udev_enumerate_get_list_entry(scan);
            for _ in 0..1024 {
                if entry.is_null() {
                    break;
                }
                let name = ud::udev_list_entry_get_name(entry);
                if name.is_null() {
                    break;
                }
                let device = ud::udev_device_new_from_syspath(ctx, name);
                if device.is_null() {
                    break;
                }
                let sys = ud::udev_device_get_sysname(device);
                if !sys.is_null() && CStr::from_ptr(sys).to_bytes().starts_with(b"event") {
                    let property = |key: &CStr| {
                        let value = ud::udev_device_get_property_value(device, key.as_ptr());
                        (!value.is_null()).then(|| CStr::from_ptr(value).to_bytes())
                    };
                    let on = |key: &CStr| property(key).is_some_and(|v| v == b"1");
                    pointers.add(
                        seat.as_bytes(),
                        property(c"ID_SEAT"),
                        on(c"ID_INPUT_TOUCHSCREEN"),
                        on(c"ID_INPUT_MOUSE")
                            || on(c"ID_INPUT_TOUCHPAD")
                            || on(c"ID_INPUT_POINTINGSTICK")
                            || on(c"ID_INPUT_TABLET"),
                        on(c"LIBINPUT_IGNORE_DEVICE"),
                    );
                }
                ud::udev_device_unref(device);
                entry = ud::udev_list_entry_get_next(entry);
            }
            complete = entry.is_null();
        }
        ud::udev_enumerate_unref(scan);
        ud::udev_unref(ctx);
        complete && pointers.coarse()
    }
}

#[test]
fn same_seat_touch_only_classification() {
    let mut p = Pointers::default();
    p.add(b"seat0", None, true, false, true);
    p.add(b"seat0", Some(b"seat1"), true, false, false);
    assert!(!p.screen);
    p.add(b"seat0", None, true, false, false);
    p.add(b"seat0", Some(b"seat1"), false, true, false);
    assert!(p.coarse());
    let mut hybrid = Pointers::default();
    hybrid.add(b"seat1", Some(b"seat1"), true, false, false);
    hybrid.add(b"seat1", Some(b"seat1"), false, true, false);
    assert!(!hybrid.coarse());
}
