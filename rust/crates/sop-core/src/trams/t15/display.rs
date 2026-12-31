//! The LCD pages have stable numeric codes for the diagnostic view
//! and GPU packet. Position one is the first row highlighted by F.
use super::{Panel, Supply};

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, serde::Serialize)]
#[serde(into = "u8")]
#[repr(u8)]
pub enum Page {
    #[default]
    Gauges,
    SandRow,
    CameraRow,
    DriveRow,
    SalonRow,
    Sand,
    Camera,
    Drive,
    Salon,
    Trip,
    Outside,
    Alarm,
}
impl From<Page> for u8 {
    fn from(p: Page) -> Self {
        p as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayKey {
    Functions,
    Up,
    Down,
    Enter,
    Trip,
}

impl Panel {
    pub fn gauges(&mut self) {
        self.page = Page::Gauges;
        self.camera_lcd = 0;
    }

    /// Page 9 of the handbook reserves dimming and blanking the
    /// overhead monitors for the camera page of the F menu.
    pub fn adjust_monitors(&mut self, brighter: bool, speed: f64) {
        if self.page != Page::Camera
            || speed != 0.
            || !matches!(self.supply, Supply::Standby | Supply::Traction)
        {
            return;
        }
        self.monitor_level = if brighter {
            self.monitor_level.saturating_add(1).min(4)
        } else {
            self.monitor_level.saturating_sub(1)
        };
    }

    pub fn display(&mut self, key: DisplayKey, speed: f64) {
        use DisplayKey as Key;
        use Page::*;
        if speed > 0. || !matches!(self.supply, Supply::Traction | Supply::Standby) {
            self.gauges();
            return;
        }
        self.help = false;
        self.volume_left = 0.;
        let down = key == Key::Down;
        if self.page == Alarm && matches!(key, Key::Up | Key::Down) {
            self.alarm.turn(down);
            return;
        }
        // In the read-only traction view the arrows keep their menu role.
        if self.page == Drive
            && self.supply == Supply::Standby
            && matches!(key, Key::Up | Key::Down)
        {
            self.drives.scroll(down);
            return;
        }
        // A camera selected from F uses the real centre feed. Its arrow
        // controls are local and leave both overhead monitor banks alone.
        if self.page == Camera && matches!(key, Key::Up | Key::Down) {
            let channel = self.camera_lcd.max(1);
            self.camera_lcd = if down {
                channel % 8 + 1
            } else {
                (channel + 6) % 8 + 1
            };
            return;
        }
        self.camera_lcd = 0;
        self.page = match key {
            Key::Functions => match self.page {
                Gauges | Trip | Outside | Alarm => SandRow,
                Sand => SandRow,
                Camera => CameraRow,
                Drive => DriveRow,
                Salon => SalonRow,
                _ => Gauges,
            },
            Key::Up | Key::Down => match self.page {
                SandRow | Sand => {
                    if down {
                        CameraRow
                    } else {
                        SalonRow
                    }
                }
                CameraRow | Camera => {
                    if down {
                        DriveRow
                    } else {
                        SandRow
                    }
                }
                DriveRow | Drive => {
                    if down {
                        SalonRow
                    } else {
                        CameraRow
                    }
                }
                SalonRow | Salon => {
                    if down {
                        SandRow
                    } else {
                        DriveRow
                    }
                }
                // Arrows on the home screen must not obscure the speedometer.
                _ => self.page,
            },
            Key::Enter => match self.page {
                SandRow => Sand,
                CameraRow => {
                    self.camera_lcd = 1;
                    Camera
                }
                DriveRow => Drive,
                SalonRow => Salon,
                Alarm => {
                    self.alarm.confirm();
                    Gauges
                }
                Trip => {
                    self.trip_m = 0.;
                    Gauges
                }
                _ => Gauges,
            },
            Key::Trip => match self.page {
                Trip => Outside,
                Outside => {
                    self.alarm.edit();
                    Alarm
                }
                Alarm => Gauges,
                _ => Trip,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Controller;
    use super::*;
    use DisplayKey::{Down, Enter, Functions, Up};

    #[test]
    fn only_the_camera_page_can_blank_cctv_and_it_preserves_the_lcd_and_pair() {
        let p = &mut Controller::default().panel;
        assert_eq!(p.monitor_level, 3);
        let pair = p.camera_pair(0., true);
        p.next_display(0.);
        p.adjust_monitors(false, 0.);
        assert_eq!(p.monitor_level, 3);
        p.display(Functions, 0.);
        p.display(Down, 0.);
        p.display(Enter, 0.);
        p.adjust_monitors(false, 3.);
        assert_eq!(p.monitor_level, 3);
        for expected in [2, 1, 0, 0] {
            p.adjust_monitors(false, 0.);
            assert_eq!(p.monitor_level, expected);
            assert_eq!(p.camera_lcd, 1);
        }
        p.display(Up, 0.);
        assert_eq!(p.camera_lcd, 8);
        p.display(Enter, 0.);
        p.next_auto();
        assert_eq!(p.monitor_level, 0);
        p.display(Functions, 0.);
        p.display(Down, 0.);
        p.display(Enter, 0.);
        for expected in [1, 2, 3, 4, 4] {
            p.adjust_monitors(true, 0.);
            assert_eq!(p.monitor_level, expected);
        }
        assert_eq!(p.camera_pair(0., true), [1, 3]);
        assert_eq!(pair, [4, 1]);
        assert_eq!(p.limit, 0);
    }

    #[test]
    fn four_rows_select_readouts_and_camera_without_changing_the_vehicle() {
        let mut c = Controller::default();
        let p = &mut c.panel;
        let preset = p.camera_pair(0., false);
        p.display(Functions, 0.);
        p.display(Enter, 0.);
        assert_eq!(p.page, Page::Sand);
        p.display(Functions, 0.);
        p.display(Down, 0.);
        p.display(Enter, 0.);
        assert_eq!(p.page, Page::Camera);
        assert_eq!(p.camera_lcd, 1);
        p.display(Up, 0.);
        assert_eq!(p.camera_lcd, 8);
        p.display(Down, 0.);
        assert_eq!(p.camera_lcd, 1);
        p.display(Functions, 0.);
        assert_eq!(p.camera_lcd, 0);
        p.display(Down, 0.);
        p.display(Enter, 0.);
        assert_eq!(p.page, Page::Drive);
        p.display(Down, 0.);
        p.display(Enter, 0.);
        assert_eq!(p.page, Page::Salon);
        p.display(Down, 0.);
        assert_eq!(p.page, Page::SandRow);
        assert_eq!(p.camera_pair(0., false), preset);
        assert_eq!(p.supply, Supply::Traction);
        assert!(p.equipment.salon_auto);
        c.step(0., 0.05, 0.25, false);
        assert_eq!(c.panel.page, Page::Gauges);
        c.panel.display(Functions, 0.01);
        assert_eq!(c.panel.page, Page::Gauges);
    }
}
