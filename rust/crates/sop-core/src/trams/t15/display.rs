//! The nine LCD pages have stable numeric codes for the diagnostic view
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
                Gauges | Trip => SandRow,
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
                Trip => {
                    self.trip_m = 0.;
                    Gauges
                }
                _ => Gauges,
            },
            Key::Trip => {
                if self.page == Trip {
                    Gauges
                } else {
                    Trip
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Controller;
    use super::*;
    use DisplayKey::{Down, Enter, Functions, Up};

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
