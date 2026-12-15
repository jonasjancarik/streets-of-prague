//! Source showBanner has one current message and one unscaled expiry.
use sop_render::car_environment::frame::titles::Banner;

#[derive(Default)]
pub(crate) struct TicketNotice {
    pub(crate) text: String,
    pub(crate) left: f64,
    pub(crate) style: Banner,
}

impl TicketNotice {
    pub(crate) fn show(&mut self, text: &str) {
        self.text.clear();
        self.text.push_str(text);
        self.left = 2.6;
        self.style = Banner::Normal;
    }
    pub fn picture(&self) -> Option<sop_render::car_environment::frame::titles::Title> {
        sop_render::car_environment::frame::titles::Title::notice(&self.text, self.style, self.left)
    }
    pub fn advance(&mut self, real_dt: f64) {
        self.left = (self.left - real_dt).max(0.);
    }

    pub fn message(&self) -> Option<&str> {
        (self.left > 0.).then_some(&self.text)
    }
}
